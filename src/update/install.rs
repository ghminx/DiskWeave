use super::{digest, network, version, version_label, wide, Release, Version, CURRENT};
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Cursor, Read, Write};
use std::os::windows::{
    ffi::{OsStrExt, OsStringExt},
    fs::MetadataExt,
    io::{AsRawHandle, FromRawHandle, OwnedHandle},
};
use std::path::{Component, Path, PathBuf};
use std::process::{Child, Command};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::{
    Foundation::{ERROR_LOCK_VIOLATION, ERROR_SHARING_VIOLATION, WAIT_ABANDONED, WAIT_OBJECT_0},
    Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE},
    Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, FILE_ATTRIBUTE_REPARSE_POINT,
        VS_FIXEDFILEINFO,
    },
    System::Threading::{
        CreateMutexW, OpenProcess, QueryFullProcessImageNameW, ReleaseMutex, WaitForSingleObject,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    },
};

const PREFIX: &str = ".diskweave-update-";
const STAGE_PREFIX: &str = ".diskweave-update-v2-";
const HELPER: &str = "apply.exe";
const CANDIDATE: &str = "next.exe";
const BACKUP: &str = "previous.exe";
const RESULT: &str = "result.txt";
const RESULT_TEMP: &str = "result.tmp";
const STARTED: &str = "started";
const FINISHED: &str = "finished";
const READY: &str = "ready";
const PROCEED: &str = "proceed";
const REPLACING: &str = "replacing";
const TRANSACTION: &str = "transaction.json";
const TRANSACTION_TEMP: &str = "transaction.tmp";
const RESTORE: &str = "restore.exe";
const MAX_EXE: usize = 64 * 1024 * 1024;

fn sha256(bytes: &[u8]) -> io::Result<[u8; 32]> {
    let mut hash = [0u8; 32];
    let status = unsafe {
        BCryptHash(
            BCRYPT_SHA256_ALG_HANDLE,
            null(),
            0,
            bytes.as_ptr(),
            bytes.len() as u32,
            hash.as_mut_ptr(),
            hash.len() as u32,
        )
    };
    if status < 0 {
        return Err(io::Error::other(format!("SHA-256 계산 실패 ({status:#x})")));
    }
    Ok(hash)
}

fn pe_x64(bytes: &[u8]) -> bool {
    let Some(offset) = bytes.get(60..64).and_then(|bytes| bytes.try_into().ok()) else {
        return false;
    };
    let offset = u32::from_le_bytes(offset) as usize;
    bytes.starts_with(b"MZ") && bytes.get(offset..offset + 6) == Some(b"PE\0\0\x64\x86")
}

fn executable_from_zip(bytes: &[u8], release: &Release) -> io::Result<Vec<u8>> {
    if bytes.len() != release.size || sha256(bytes)? != release.digest {
        return Err(io::Error::other(
            "다운로드한 ZIP의 SHA-256이 배포 정보와 다릅니다",
        ));
    }
    let mut archive = zip::ZipArchive::new(Cursor::new(bytes))?;
    let entry = archive.by_name("DiskWeave.exe")?;
    if !entry.is_file() || entry.size() > MAX_EXE as u64 {
        return Err(io::Error::other(
            "배포 ZIP의 DiskWeave.exe가 올바르지 않습니다",
        ));
    }
    let mut executable = Vec::with_capacity(entry.size() as usize);
    entry
        .take(MAX_EXE as u64 + 1)
        .read_to_end(&mut executable)?;
    if executable.len() > MAX_EXE || !pe_x64(&executable) {
        return Err(io::Error::other(
            "Windows x64 실행 파일을 확인하지 못했습니다",
        ));
    }
    Ok(executable)
}

fn file_version(path: &Path) -> io::Result<Version> {
    let path = wide(path);
    let size = unsafe { GetFileVersionInfoSizeW(path.as_ptr(), null_mut()) };
    if size == 0 {
        return Err(io::Error::last_os_error());
    }
    let mut data = vec![0u8; size as usize];
    if unsafe { GetFileVersionInfoW(path.as_ptr(), 0, size, data.as_mut_ptr().cast()) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let query = |key: &str| -> io::Result<(*mut std::ffi::c_void, u32)> {
        let mut data_ptr = null_mut();
        let mut length = 0;
        if unsafe {
            VerQueryValueW(
                data.as_ptr().cast(),
                wide(key).as_ptr(),
                &mut data_ptr,
                &mut length,
            )
        } == 0
            || data_ptr.is_null()
        {
            return Err(io::Error::other("실행 파일의 버전 정보를 읽지 못했습니다"));
        }
        Ok((data_ptr, length))
    };
    let (name, length) = query(r"\StringFileInfo\040904b0\ProductName")?;
    let expected = wide("DiskWeave");
    if length as usize != expected.len()
        || unsafe { std::slice::from_raw_parts(name.cast::<u16>(), length as usize) } != expected
    {
        return Err(io::Error::other("DiskWeave 실행 파일이 아닙니다"));
    }
    let (info, bytes) = query("\\")?;
    if bytes as usize != size_of::<VS_FIXEDFILEINFO>() {
        return Err(io::Error::other(
            "실행 파일의 버전 형식이 올바르지 않습니다",
        ));
    }
    let info = unsafe { info.cast::<VS_FIXEDFILEINFO>().read_unaligned() };
    if info.dwSignature != 0xfeef04bd || info.dwFileVersionLS as u16 != 0 {
        return Err(io::Error::other(
            "실행 파일의 버전 형식이 올바르지 않습니다",
        ));
    }
    Ok([
        (info.dwFileVersionMS >> 16) as u16,
        info.dwFileVersionMS as u16,
        (info.dwFileVersionLS >> 16) as u16,
    ])
}

fn clean_stage(stage: &Path) {
    for file in [
        CANDIDATE,
        HELPER,
        BACKUP,
        RESULT,
        RESULT_TEMP,
        STARTED,
        READY,
        PROCEED,
        RESTORE,
        TRANSACTION_TEMP,
    ] {
        match fs::remove_file(stage.join(file)) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::NotFound => {}
            Err(_) => return,
        }
    }
    for file in [REPLACING, TRANSACTION, FINISHED] {
        let _ = fs::remove_file(stage.join(file));
    }
    let _ = fs::remove_dir(stage);
}

pub(super) struct Prepared {
    stage: PathBuf,
    target: PathBuf,
    version: Version,
    hash: [u8; 32],
    helper: Option<(Child, Instant)>,
    handed_off: bool,
}

impl Drop for Prepared {
    fn drop(&mut self) {
        if !self.handed_off {
            if let Some((mut helper, _)) = self.helper.take() {
                let _ = stop_child(&mut helper);
            }
            clean_stage(&self.stage);
        }
    }
}

pub(super) fn prepare(release: &Release, transfer: &network::Transfer) -> io::Result<Prepared> {
    if crate::elevation::is_elevated()? {
        return Err(io::Error::other(
            "일반 권한으로 DiskWeave를 실행한 뒤 업데이트하세요",
        ));
    }
    let data = network::receive("github.com", 443, &release.download, release.size, transfer)
        .map_err(|error| {
            io::Error::new(
                error.kind(),
                format!("GitHub에서 파일을 받지 못했습니다. 인터넷 연결을 확인하세요. ({error})"),
            )
        })?;
    transfer.check()?;
    let prepared = prepare_at(release, &data, &fs::canonicalize(std::env::current_exe()?)?)?;
    transfer.check()?;
    Ok(prepared)
}

fn prepare_at(release: &Release, data: &[u8], target: &Path) -> io::Result<Prepared> {
    let bytes = executable_from_zip(data, release)?;
    let parent = target
        .parent()
        .ok_or_else(|| io::Error::other("설치 폴더 확인 실패"))?;
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_err(io::Error::other)?
        .as_nanos();
    let stage = parent.join(format!("{STAGE_PREFIX}{}-{nonce}", std::process::id()));
    let hash = sha256(&bytes)?;
    fs::create_dir(&stage)?;
    let prepared = Prepared {
        stage,
        target: target.to_path_buf(),
        version: release.version,
        hash,
        helper: None,
        handed_off: false,
    };
    write_transaction(
        &prepared.stage,
        &Transaction {
            name: target
                .file_name()
                .ok_or_else(|| io::Error::other("실행 파일 이름 확인 실패"))?
                .encode_wide()
                .collect(),
            owner: std::process::id(),
            previous: file_hash(target)?,
            candidate: hash,
        },
    )?;
    let candidate = prepared.stage.join(CANDIDATE);
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&candidate)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    drop(file);
    if file_version(&candidate)? != release.version {
        return Err(io::Error::other(
            "다운로드한 실행 파일의 버전이 릴리스와 다릅니다",
        ));
    }
    fs::copy(target, prepared.stage.join(HELPER))?;
    Ok(prepared)
}

impl Prepared {
    pub(super) fn advance(&mut self) -> io::Result<bool> {
        if let Some((helper, began)) = &mut self.helper {
            if let Some(status) = helper.try_wait()? {
                return Err(io::Error::other(read_status(&self.stage).unwrap_or_else(
                    || format!("업데이트를 시작하지 못했습니다 ({status})"),
                )));
            }
            if self.stage.join(READY).is_file() {
                write_marker(&self.stage, PROCEED)?;
                self.handed_off = true;
                return Ok(true);
            }
            if began.elapsed() >= Duration::from_secs(15) {
                return Err(io::Error::new(
                    io::ErrorKind::TimedOut,
                    "업데이트 준비 시간이 초과됐습니다",
                ));
            }
            return Ok(false);
        }
        let name = self
            .target
            .file_name()
            .ok_or_else(|| io::Error::other("실행 파일 이름 확인 실패"))?;
        let hash = self
            .hash
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        let child = Command::new(self.stage.join(HELPER))
            .arg("--apply-update")
            .arg(name)
            .arg(std::process::id().to_string())
            .arg(version_label(self.version))
            .arg(hash)
            .spawn()?;
        self.helper = Some((child, Instant::now()));
        Ok(false)
    }
}

fn stage_name(name: &OsStr) -> bool {
    stage_owner(name, STAGE_PREFIX).is_some() || stage_owner(name, PREFIX).is_some()
}

fn stage_owner(name: &OsStr, prefix: &str) -> Option<u32> {
    let (pid, nonce) = name.to_str()?.strip_prefix(prefix)?.split_once('-')?;
    nonce.parse::<u128>().ok()?;
    pid.parse::<u32>().ok().filter(|pid| *pid != 0)
}

fn local_stage(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::other("업데이트 작업 폴더 확인 실패"));
    }
    Ok(())
}

struct InstallLock(OwnedHandle);

impl Drop for InstallLock {
    fn drop(&mut self) {
        unsafe { ReleaseMutex(self.0.as_raw_handle()) };
    }
}

fn lock_target(target: &Path) -> io::Result<InstallLock> {
    let identity = blake3::hash(target.to_string_lossy().to_lowercase().as_bytes());
    let name = wide(format!("Global\\DiskWeave.Update.{identity}"));
    let raw = unsafe { CreateMutexW(null(), 0, name.as_ptr()) };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    let mutex = unsafe { OwnedHandle::from_raw_handle(raw) };
    match unsafe { WaitForSingleObject(mutex.as_raw_handle(), 0) } {
        WAIT_OBJECT_0 | WAIT_ABANDONED => Ok(InstallLock(mutex)),
        _ => Err(io::Error::other(
            "다른 DiskWeave 창에서 업데이트 중이거나 잠금을 가져올 수 없습니다",
        )),
    }
}

fn parent_process(pid: u32, target: &Path) -> io::Result<OwnedHandle> {
    let raw = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if raw.is_null() {
        return Err(io::Error::last_os_error());
    }
    let process = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut buffer = vec![0u16; 32_768];
    let mut length = buffer.len() as u32;
    if unsafe {
        QueryFullProcessImageNameW(process.as_raw_handle(), 0, buffer.as_mut_ptr(), &mut length)
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let actual = PathBuf::from(OsString::from_wide(&buffer[..length as usize]));
    if fs::canonicalize(actual)? != target {
        return Err(io::Error::other(
            "종료를 기다리는 DiskWeave 프로세스가 일치하지 않습니다",
        ));
    }
    Ok(process)
}

fn wait_for_parent(process: &OwnedHandle, stage: &Path) -> io::Result<()> {
    if unsafe { WaitForSingleObject(process.as_raw_handle(), 25_000) } != WAIT_OBJECT_0 {
        return Err(io::Error::other(
            "DiskWeave가 종료될 때까지 기다렸으나 시간이 초과됐습니다",
        ));
    }
    if stage.join(PROCEED).is_file() {
        Ok(())
    } else {
        Err(io::Error::new(
            io::ErrorKind::Interrupted,
            "업데이트가 취소됐습니다",
        ))
    }
}

fn write_file(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
    file.write_all(bytes)?;
    file.sync_all()
}

fn write_marker(stage: &Path, name: &str) -> io::Result<()> {
    write_file(&stage.join(name), b"")
}

fn file_hash(path: &Path) -> io::Result<[u8; 32]> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || meta.len() > MAX_EXE as u64
    {
        return Err(io::Error::other("업데이트 실행 파일을 확인하지 못했습니다"));
    }
    let mut bytes = Vec::new();
    fs::File::open(path)?
        .take(MAX_EXE as u64 + 1)
        .read_to_end(&mut bytes)?;
    if bytes.len() > MAX_EXE {
        return Err(io::Error::other("업데이트 실행 파일 크기 한도 초과"));
    }
    sha256(&bytes)
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Transaction {
    name: Vec<u16>,
    owner: u32,
    previous: [u8; 32],
    candidate: [u8; 32],
}

fn write_transaction(stage: &Path, transaction: &Transaction) -> io::Result<()> {
    let bytes = serde_json::to_vec(transaction).map_err(io::Error::other)?;
    let temporary = stage.join(TRANSACTION_TEMP);
    write_file(&temporary, &bytes)?;
    fs::rename(temporary, stage.join(TRANSACTION))
}

fn transaction(stage: &Path) -> io::Result<Transaction> {
    local_stage(stage)?;
    let mut bytes = Vec::new();
    fs::File::open(stage.join(TRANSACTION))?
        .take(65537)
        .read_to_end(&mut bytes)?;
    if bytes.len() > 65536 {
        return Err(io::Error::other("업데이트 기록 크기 한도 초과"));
    }
    serde_json::from_slice(&bytes).map_err(io::Error::other)
}

fn read_status(stage: &Path) -> Option<String> {
    let path = stage.join(RESULT);
    let meta = fs::symlink_metadata(&path).ok()?;
    if !meta.is_file() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return None;
    }
    let mut bytes = Vec::new();
    fs::File::open(path)
        .ok()?
        .take(4096)
        .read_to_end(&mut bytes)
        .ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned()).filter(|s| !s.is_empty())
}

fn retry_replace(from: &Path, to: &Path) -> io::Result<()> {
    for delay in [60, 120, 240, 480] {
        match fs::rename(from, to) {
            Ok(()) => return Ok(()),
            Err(error) if matches!(error.raw_os_error(), Some(code) if code == ERROR_SHARING_VIOLATION as i32 || code == ERROR_LOCK_VIOLATION as i32) =>
            {
                std::thread::sleep(Duration::from_millis(delay));
            }
            Err(error) => return Err(error),
        }
    }
    fs::rename(from, to)
}

fn verified_backup(target: &Path, stage: &Path, expected: [u8; 32]) -> io::Result<()> {
    let backup = stage.join(BACKUP);
    let source = fs::File::open(target)?;
    let mut file = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&backup)?;
    io::copy(&mut source.take(MAX_EXE as u64 + 1), &mut file)?;
    file.sync_all()?;
    drop(file);
    if file_hash(&backup)? != expected {
        return Err(io::Error::other(
            "이전 실행 파일 백업의 해시가 일치하지 않습니다",
        ));
    }
    Ok(())
}

fn restore_previous(target: &Path, stage: &Path, record: &Transaction) -> io::Result<()> {
    match file_hash(target) {
        Ok(found) if found == record.previous => return Ok(()),
        Ok(found) if found == record.candidate => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Ok(_) => {
            return Err(io::Error::other(
                "다른 실행 파일이 설치되어 복구를 중단했습니다",
            ))
        }
        Err(error) => return Err(error),
    }
    let backup = stage.join(BACKUP);
    if file_hash(&backup)? != record.previous {
        return Err(io::Error::other(
            "이전 실행 파일 백업을 검증하지 못했습니다",
        ));
    }
    let restore = stage.join(RESTORE);
    match fs::remove_file(&restore) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let bytes = fs::read(backup)?;
    if bytes.len() > MAX_EXE || sha256(&bytes)? != record.previous {
        return Err(io::Error::other("복구 직전 백업이 변경되었습니다"));
    }
    write_file(&restore, &bytes)?;
    retry_replace(&restore, target)
}

fn spawn_app(target: &Path, stage: &Path) -> io::Result<Child> {
    Command::new(target)
        .arg("--update-result")
        .arg(stage.file_name().expect("확인된 업데이트 작업 폴더"))
        .spawn()
}

fn record_and_restart(
    stage: &Path,
    message: &str,
    launch: impl FnOnce() -> io::Result<()>,
) -> io::Result<bool> {
    let recorded = publish_status(stage, message).is_ok();
    launch()?;
    Ok(recorded)
}

fn publish_status(stage: &Path, message: &str) -> io::Result<()> {
    let temporary = stage.join(RESULT_TEMP);
    write_file(&temporary, message.as_bytes())?;
    let result = fs::rename(&temporary, stage.join(RESULT));
    if result.is_err() {
        let _ = fs::remove_file(temporary);
    }
    result
}

fn stop_child(child: &mut Child) -> io::Result<()> {
    if child.try_wait()?.is_some() {
        return Ok(());
    }
    if let Err(error) = child.kill() {
        return if child.try_wait()?.is_some() {
            Ok(())
        } else {
            Err(error)
        };
    }
    let deadline = Instant::now() + Duration::from_secs(3);
    while child.try_wait()?.is_none() {
        if Instant::now() >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "새 실행 파일의 종료를 확인하지 못했습니다",
            ));
        }
        std::thread::sleep(Duration::from_millis(40));
    }
    Ok(())
}

fn await_start(child: &mut Child, stage: &Path) -> io::Result<()> {
    let entered = stage.join(STARTED);
    let deadline = Instant::now() + Duration::from_secs(15);
    let mut stable_until = None;
    loop {
        if let Some(exit) = child.try_wait()? {
            return Err(io::Error::other(format!(
                "DiskWeave를 다시 시작하지 못했습니다 ({exit})"
            )));
        }
        let now = Instant::now();
        if let Some(stable_until) = stable_until {
            if now >= stable_until {
                return Ok(());
            }
        } else if entered.is_file() {
            stable_until = Some(now + Duration::from_millis(600));
        } else if now >= deadline {
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "다시 시작한 DiskWeave 창을 확인하지 못했습니다",
            ));
        }
        std::thread::sleep(Duration::from_millis(60));
    }
}

fn rollback_after_restart_failure(
    child: &mut Child,
    stage: &Path,
    restore: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    let Err(error) = await_start(child, stage) else {
        return Ok(());
    };
    stop_child(child)
        .and_then(|()| restore())
        .map_err(|restore| io::Error::other(format!("{error}. 이전 파일 복구 실패: {restore}")))?;
    Err(error)
}

fn apply_and_restart(target: &Path, stage: &Path, record: &Transaction) -> io::Result<()> {
    if file_hash(target)? != record.previous
        || file_hash(&stage.join(CANDIDATE))? != record.candidate
    {
        return Err(io::Error::other("교체 전에 실행 파일이 변경되었습니다"));
    }
    write_marker(stage, REPLACING)?;
    retry_replace(&stage.join(CANDIDATE), target)?;
    match spawn_app(target, stage) {
        Ok(mut child) => rollback_after_restart_failure(&mut child, stage, || {
            restore_previous(target, stage, record)
        }),
        Err(error) => {
            restore_previous(target, stage, record).map_err(|restore| {
                io::Error::other(format!("{error}. 이전 파일 복구 실패: {restore}"))
            })?;
            Err(error)
        }
    }
}
pub fn finish_update(args: &[OsString]) -> io::Result<()> {
    if crate::elevation::is_elevated()? {
        return Err(io::Error::other(
            "관리자 권한에서 업데이트 파일 교체를 시작할 수 없습니다",
        ));
    }
    let [name, pid, next, hash] = args else {
        return Err(io::Error::other("업데이트 실행 인자가 올바르지 않습니다"));
    };
    let pid = pid
        .to_str()
        .and_then(|text| text.parse::<u32>().ok())
        .filter(|pid| *pid > 0)
        .ok_or_else(|| io::Error::other("이전 프로세스 확인 실패"))?;
    let next = next
        .to_str()
        .and_then(version)
        .ok_or_else(|| io::Error::other("업데이트 버전 확인 실패"))?;
    let hash = hash
        .to_str()
        .and_then(digest)
        .ok_or_else(|| io::Error::other("업데이트 해시 확인 실패"))?;
    let helper = std::env::current_exe()?;
    let stage = helper
        .parent()
        .filter(|dir| dir.file_name().is_some_and(stage_name))
        .ok_or_else(|| io::Error::other("업데이트 작업 폴더 확인 실패"))?;
    if helper.file_name() != Some(OsStr::new(HELPER)) {
        return Err(io::Error::other(
            "업데이트 보조 실행 파일을 확인하지 못했습니다",
        ));
    }
    local_stage(stage)?;
    let result = (|| {
        let target = installation_target(stage, name)?;
        let _lock = lock_target(&target)?;
        let record = transaction(stage)?;
        if OsString::from_wide(&record.name) != *name
            || record.owner != pid
            || record.candidate != hash
        {
            return Err(io::Error::other("업데이트 실행 정보가 변경되었습니다"));
        }
        let current = version(CURRENT).expect("제품 버전");
        let candidate = stage.join(CANDIDATE);
        if next <= current
            || file_version(&target)? != current
            || file_version(&candidate)? != next
            || file_hash(&candidate)? != hash
            || file_hash(&target)? != record.previous
            || file_hash(&helper)? != record.previous
        {
            return Err(io::Error::other(
                "업데이트 전 실행 파일을 검증하지 못했습니다",
            ));
        }
        if pending_recovery(&target, Some(stage)).is_some() {
            return Err(io::Error::other("먼저 중단된 업데이트를 복구하세요"));
        }
        let parent = parent_process(pid, &target)?;
        verified_backup(&target, stage, record.previous)?;
        write_marker(stage, READY)?;
        wait_for_parent(&parent, stage)?;
        if let Err(error) = apply_and_restart(&target, stage, &record) {
            if file_hash(&target).ok() != Some(record.previous) {
                return Err(error);
            }
            if !record_and_restart(stage, &error.to_string(), || {
                spawn_app(&target, stage).map(|_| ())
            })? {
                show_update_error(&error.to_string());
            }
        }
        write_marker(stage, FINISHED)
    })();
    if let Err(error) = &result {
        let _ = publish_status(stage, &error.to_string());
        if stage.join(PROCEED).is_file() {
            show_update_error(&format!(
                "{error}\n\n중단된 업데이트의 복구 위치\n{}",
                helper.display()
            ));
        }
    }
    result
}

fn installation_target(stage: &Path, name: &OsStr) -> io::Result<PathBuf> {
    let name = Path::new(name);
    if !matches!(
        name.components().collect::<Vec<_>>().as_slice(),
        [Component::Normal(_)]
    ) || !name
        .extension()
        .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        || name.as_os_str().to_string_lossy().contains(':')
    {
        return Err(io::Error::other(
            "교체 대상 실행 파일 이름을 확인하지 못했습니다",
        ));
    }
    let target = fs::canonicalize(stage.parent().expect("확인된 작업 폴더"))?.join(name);
    match fs::symlink_metadata(&target) {
        Ok(meta)
            if meta.is_file() && meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 =>
        {
            fs::canonicalize(target)
        }
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(target),
        Err(error) => Err(error),
        Ok(_) => Err(io::Error::other(
            "교체 대상 실행 파일을 확인하지 못했습니다",
        )),
    }
}

fn update_stages(target: &Path) -> impl Iterator<Item = (PathBuf, Transaction)> + '_ {
    target
        .parent()
        .and_then(|parent| fs::read_dir(parent).ok())
        .into_iter()
        .flatten()
        .filter_map(|entry| {
            let entry = entry.ok()?;
            if !stage_name(&entry.file_name()) {
                return None;
            }
            let stage = entry.path();
            let record = transaction(&stage).ok()?;
            (target.file_name()? == OsString::from_wide(&record.name)).then_some((stage, record))
        })
}

fn pending_recovery(target: &Path, except: Option<&Path>) -> Option<PathBuf> {
    let mut hash = None;
    update_stages(target)
        .find(|(stage, record)| {
            Some(stage.as_path()) != except
                && stage.join(REPLACING).is_file()
                && !stage.join(FINISHED).exists()
                && stage.join(BACKUP).is_file()
                && match *hash.get_or_insert_with(|| file_hash(target).ok()) {
                    Some(value) => value == record.candidate,
                    None => !target.exists(),
                }
        })
        .map(|(stage, _)| stage.join(HELPER))
}

fn owner_alive(pid: u32) -> bool {
    let raw = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if raw.is_null() {
        return io::Error::last_os_error().raw_os_error()
            != Some(windows_sys::Win32::Foundation::ERROR_INVALID_PARAMETER as i32);
    }
    let process = unsafe { OwnedHandle::from_raw_handle(raw) };
    unsafe { WaitForSingleObject(process.as_raw_handle(), 0) != WAIT_OBJECT_0 }
}

pub fn inspect_installation() -> Option<String> {
    if crate::elevation::is_elevated().ok()? {
        return None;
    }
    let target = fs::canonicalize(std::env::current_exe().ok()?).ok()?;
    let _lock = lock_target(&target).ok()?;
    clean_abandoned_stages(&target);
    pending_recovery(&target, None)
        .map(|helper| format!("완료되지 않은 업데이트가 있습니다. 앱을 닫은 뒤 이전 버전을 복구하려면 이 파일을 실행하세요.\n{}", helper.display()))
}

fn clean_abandoned_stages(target: &Path) {
    let mut current = None;
    for (stage, record) in update_stages(target) {
        if !owner_alive(record.owner)
            && (stage.join(FINISHED).is_file()
                || !stage.join(REPLACING).exists()
                || *current.get_or_insert_with(|| file_hash(target).ok()) == Some(record.previous))
        {
            clean_stage(&stage);
        }
    }
    // 상태 파일을 게시하기 전 중단된 새 형식의 빈 작업 폴더 정리.
    let Some(entries) = target.parent().and_then(|parent| fs::read_dir(parent).ok()) else {
        return;
    };
    for entry in entries.flatten() {
        let Some(pid) = stage_owner(&entry.file_name(), STAGE_PREFIX) else {
            continue;
        };
        let stage = entry.path();
        if local_stage(&stage).is_ok()
            && !owner_alive(pid)
            && [TRANSACTION, REPLACING, READY, BACKUP, HELPER]
                .into_iter()
                .all(|name| matches!(fs::symlink_metadata(stage.join(name)), Err(e) if e.kind() == io::ErrorKind::NotFound))
        {
            clean_stage(&stage);
        }
    }
}

fn show_update_error(message: &str) {
    use windows_sys::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONERROR, MB_OK};
    let message = wide(message);
    let title = wide("DiskWeave 업데이트");
    unsafe {
        MessageBoxW(
            null_mut(),
            message.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        )
    };
}

pub fn recover_if_helper() -> Option<io::Result<()>> {
    let helper = std::env::current_exe().ok()?;
    let stage = helper.parent()?;
    if helper.file_name() != Some(OsStr::new(HELPER)) || !stage.file_name().is_some_and(stage_name)
    {
        return None;
    }
    let result = (|| {
        if crate::elevation::is_elevated()? {
            return Err(io::Error::other("일반 권한으로 복구 파일을 실행하세요"));
        }
        let record = transaction(stage)?;
        let target = installation_target(stage, &OsString::from_wide(&record.name))?;
        let _lock = lock_target(&target)?;
        if !stage.join(REPLACING).is_file()
            || stage.join(FINISHED).exists()
            || file_hash(&helper)? != record.previous
        {
            return Err(io::Error::other(
                "복구할 수 있는 미완료 업데이트를 찾지 못했습니다",
            ));
        }
        restore_previous(&target, stage, &record)?;
        let _ = publish_status(
            stage,
            "중단된 업데이트를 복구해 이전 버전으로 돌아왔습니다.",
        );
        spawn_app(&target, stage)?;
        write_marker(stage, FINISHED)
    })();
    if let Err(error) = &result {
        show_update_error(&error.to_string());
    }
    Some(result)
}

pub struct InstallResult {
    stage: PathBuf,
    message: String,
}

impl InstallResult {
    pub fn acknowledge(self) -> io::Result<String> {
        fs::write(self.stage.join(STARTED), b"")?;
        let stage = self.stage;
        std::thread::spawn(move || {
            let finished = stage.join(FINISHED);
            for _ in 0..200 {
                if finished.is_file() {
                    for _ in 0..20 {
                        clean_stage(&stage);
                        if !stage.exists() {
                            break;
                        }
                        std::thread::sleep(Duration::from_millis(100));
                    }
                    break;
                }
                std::thread::sleep(Duration::from_millis(100));
            }
        });
        Ok(self.message)
    }
}

pub fn read_install_result(name: &OsStr) -> io::Result<InstallResult> {
    if !stage_name(name) || crate::elevation::is_elevated()? {
        return Err(io::Error::other("업데이트 결과 폴더 확인 실패"));
    }
    let exe = std::env::current_exe()?;
    let stage = exe
        .parent()
        .ok_or_else(|| io::Error::other("실행 파일 폴더 확인 실패"))?
        .join(name);
    local_stage(&stage)?;
    let message = read_status(&stage).map_or_else(
        || format!("DiskWeave {CURRENT} 실행 확인"),
        |message| format!("업데이트를 적용하지 못했습니다. {message}"),
    );
    Ok(InstallResult { stage, message })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn package_verification_requires_the_published_hash_and_windows_entry() {
        let mut executable = vec![0u8; 70];
        executable[..2].copy_from_slice(b"MZ");
        executable[60] = 64;
        executable[64..].copy_from_slice(b"PE\0\0\x64\x86");
        let make_zip = |name: &str| {
            let mut zip = zip::ZipWriter::new(Cursor::new(Vec::new()));
            zip.start_file(name, zip::write::SimpleFileOptions::default())
                .unwrap();
            zip.write_all(&executable).unwrap();
            zip.finish().unwrap().into_inner()
        };
        let data = make_zip("DiskWeave.exe");
        let mut release = Release {
            version: [0, 1, 17],
            size: data.len(),
            digest: sha256(&data).unwrap(),
            download: String::new(),
        };
        assert_eq!(executable_from_zip(&data, &release).unwrap(), executable);
        release.digest[0] ^= 1;
        assert!(executable_from_zip(&data, &release).is_err());
        let wrong_path = make_zip("other/DiskWeave.exe");
        release.size = wrong_path.len();
        release.digest = sha256(&wrong_path).unwrap();
        assert!(executable_from_zip(&wrong_path, &release).is_err());
    }

    fn transaction_fixture() -> (
        crate::duplicates::tests::Fixture,
        PathBuf,
        PathBuf,
        Transaction,
    ) {
        let fixture = crate::duplicates::tests::Fixture::new();
        let target = fixture.0.join("DiskWeave.exe");
        let stage = fixture.0.join(".diskweave-update-4294967295-1");
        fs::create_dir(&stage).unwrap();
        fs::write(&target, b"previous").unwrap();
        fs::write(stage.join(CANDIDATE), b"candidate").unwrap();
        let record = Transaction {
            name: "DiskWeave.exe".encode_utf16().collect(),
            owner: u32::MAX,
            previous: file_hash(&target).unwrap(),
            candidate: sha256(b"candidate").unwrap(),
        };
        write_transaction(&stage, &record).unwrap();
        (fixture, target, stage, record)
    }

    #[test]
    fn backup_failure_keeps_original_and_does_not_arm_installation() {
        let (_fixture, target, stage, record) = transaction_fixture();
        fs::create_dir(stage.join(BACKUP)).unwrap();
        assert!(verified_backup(&target, &stage, record.previous).is_err());
        assert_eq!(file_hash(&target).unwrap(), record.previous);
        assert!(!stage.join(REPLACING).exists());
    }

    #[test]
    fn incomplete_download_cannot_create_a_staged_installation() {
        let fixture = crate::duplicates::tests::Fixture::new();
        let target = fixture.0.join("DiskWeave.exe");
        fs::write(&target, b"previous").unwrap();
        let data = b"complete";
        let release = Release {
            version: [2, 0, 0],
            digest: sha256(data).unwrap(),
            size: data.len(),
            download: String::new(),
        };
        assert!(prepare_at(&release, &data[..3], &target).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"previous");
        assert_eq!(fs::read_dir(&fixture.0).unwrap().count(), 1);
    }

    #[test]
    fn abandoned_preparation_is_cleaned_and_active_or_legacy_folders_are_preserved() {
        let (fixture, target, staged, _) = transaction_fixture();
        let partial = fixture.0.join(".diskweave-update-v2-4294967295-2");
        let active = fixture
            .0
            .join(format!(".diskweave-update-v2-{}-2", std::process::id()));
        let legacy = fixture.0.join(".diskweave-update-4294967295-2");
        for dir in [&partial, &active, &legacy] {
            fs::create_dir(dir).unwrap();
            fs::write(dir.join(TRANSACTION_TEMP), b"partial").unwrap();
        }
        clean_abandoned_stages(&target);
        assert!(!partial.exists());
        assert!(!staged.exists());
        assert!(active.exists());
        assert!(legacy.exists());
    }

    #[test]
    fn startup_failure_restores_previous_and_retains_backup_until_completion() {
        let (_fixture, target, stage, record) = transaction_fixture();
        verified_backup(&target, &stage, record.previous).unwrap();
        assert!(apply_and_restart(&target, &stage, &record).is_err());
        assert_eq!(file_hash(&target).unwrap(), record.previous);
        assert_eq!(file_hash(&stage.join(BACKUP)).unwrap(), record.previous);
        clean_abandoned_stages(&target);
        assert!(!stage.exists());
    }

    #[test]
    fn failed_diagnostic_does_not_block_restart() {
        let (_fixture, _, stage, _) = transaction_fixture();
        fs::create_dir(stage.join(RESULT)).unwrap();
        let mut launched = false;
        assert!(!record_and_restart(&stage, "error", || {
            launched = true;
            Ok(())
        })
        .unwrap());
        assert!(launched);
        assert_eq!(read_status(&stage), None);
    }

    #[test]
    fn another_updater_cannot_take_active_installation_lock() {
        let (_fixture, target, _, _) = transaction_fixture();
        let hold = lock_target(&target).unwrap();
        std::thread::scope(|scope| {
            scope
                .spawn(|| assert!(lock_target(&target).is_err()))
                .join()
                .unwrap();
        });
        drop(hold);
        assert!(lock_target(&target).is_ok());
    }

    #[test]
    fn recovery_preserves_backup_when_another_executable_replaced_the_target() {
        let (_fixture, target, stage, record) = transaction_fixture();
        verified_backup(&target, &stage, record.previous).unwrap();
        fs::write(&target, b"unrelated").unwrap();
        assert!(restore_previous(&target, &stage, &record).is_err());
        assert_eq!(fs::read(&target).unwrap(), b"unrelated");
        assert_eq!(file_hash(&stage.join(BACKUP)).unwrap(), record.previous);
    }

    #[test]
    fn unwritable_restore_is_retryable_and_leaves_recovery_files() {
        let (_fixture, target, stage, record) = transaction_fixture();
        verified_backup(&target, &stage, record.previous).unwrap();
        write_marker(&stage, REPLACING).unwrap();
        retry_replace(&stage.join(CANDIDATE), &target).unwrap();

        // 복구용 사본을 쓰지 못하는 경우에도 원본 백업 유지.
        fs::create_dir(stage.join(RESTORE)).unwrap();
        assert!(restore_previous(&target, &stage, &record).is_err());
        assert_eq!(file_hash(&target).unwrap(), record.candidate);
        assert_eq!(file_hash(&stage.join(BACKUP)).unwrap(), record.previous);
        fs::remove_dir(stage.join(RESTORE)).unwrap();

        restore_previous(&target, &stage, &record).unwrap();
        assert_eq!(file_hash(&target).unwrap(), record.previous);
    }

    #[test]
    fn windows_lock_keeps_recovery_available_until_the_handle_is_closed() {
        use std::os::windows::fs::OpenOptionsExt;

        let (_fixture, target, stage, record) = transaction_fixture();
        verified_backup(&target, &stage, record.previous).unwrap();
        write_marker(&stage, REPLACING).unwrap();
        retry_replace(&stage.join(CANDIDATE), &target).unwrap();
        let lock = OpenOptions::new()
            .read(true)
            .share_mode(0)
            .open(&target)
            .unwrap();
        let error = restore_previous(&target, &stage, &record).unwrap_err();
        assert_eq!(error.raw_os_error(), Some(ERROR_SHARING_VIOLATION as i32));
        assert_eq!(file_hash(&stage.join(BACKUP)).unwrap(), record.previous);
        drop(lock);
        assert_eq!(file_hash(&target).unwrap(), record.candidate);
        restore_previous(&target, &stage, &record).unwrap();
        assert_eq!(file_hash(&target).unwrap(), record.previous);
    }

    #[test]
    fn interruption_after_replacement_can_be_recovered() {
        let (_fixture, target, stage, record) = transaction_fixture();
        let mut child = Command::new(std::env::current_exe().unwrap())
            .args([
                "--exact",
                "update::install::tests::interruption_fixture_child",
                "--ignored",
            ])
            .env("DISKWEAVE_TEST_UPDATE_STAGE", &stage)
            .spawn()
            .unwrap();
        let deadline = Instant::now() + Duration::from_secs(10);
        while !stage.join(STARTED).exists() {
            assert!(child.try_wait().unwrap().is_none());
            if Instant::now() >= deadline {
                stop_child(&mut child).unwrap();
                panic!("시험용 교체 시간 초과");
            }
            std::thread::sleep(Duration::from_millis(15));
        }
        stop_child(&mut child).unwrap();
        assert_eq!(file_hash(&target).unwrap(), record.candidate);
        assert_eq!(file_hash(&stage.join(BACKUP)).unwrap(), record.previous);
        clean_abandoned_stages(&target);
        assert_eq!(pending_recovery(&target, None), Some(stage.join(HELPER)));

        let persisted = transaction(&stage).unwrap();
        restore_previous(&target, &stage, &persisted).unwrap();
        assert_eq!(file_hash(&target).unwrap(), record.previous);
    }

    #[test]
    #[ignore = "교체 직후 프로세스 종료 검증에서만 사용하는 자식"]
    fn interruption_fixture_child() {
        let Some(stage) = std::env::var_os("DISKWEAVE_TEST_UPDATE_STAGE").map(PathBuf::from) else {
            return;
        };
        let record = transaction(&stage).unwrap();
        let target = stage.parent().unwrap().join("DiskWeave.exe");
        assert_eq!(record.owner, u32::MAX);
        verified_backup(&target, &stage, record.previous).unwrap();
        write_marker(&stage, REPLACING).unwrap();
        retry_replace(&stage.join(CANDIDATE), &target).unwrap();
        write_marker(&stage, STARTED).unwrap();
        std::thread::sleep(Duration::from_secs(12));
    }

    #[test]
    fn reads_the_running_diskweave_version_resource() {
        let exe = std::env::current_exe().unwrap();
        assert_eq!(Some(file_version(&exe).unwrap()), version(CURRENT));
    }
}
