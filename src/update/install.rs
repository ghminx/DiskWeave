use super::{digest, network, version, version_label, wide, Release, Version, CURRENT};
use std::ffi::{OsStr, OsString};
use std::fs::{self, OpenOptions};
use std::io::{self, Cursor, Read, Write};
use std::os::windows::{
    ffi::OsStringExt,
    fs::MetadataExt,
    io::{AsRawHandle, FromRawHandle, OwnedHandle},
};
use std::path::{Component, Path, PathBuf};
use std::process::Command;
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};
use windows_sys::Win32::{
    Foundation::{ERROR_ALREADY_EXISTS, ERROR_INVALID_PARAMETER, WAIT_OBJECT_0},
    Security::Cryptography::{BCryptHash, BCRYPT_SHA256_ALG_HANDLE},
    Storage::FileSystem::{
        GetFileVersionInfoSizeW, GetFileVersionInfoW, VerQueryValueW, FILE_ATTRIBUTE_REPARSE_POINT,
        VS_FIXEDFILEINFO,
    },
    System::Threading::{
        CreateMutexW, OpenProcess, QueryFullProcessImageNameW, WaitForSingleObject,
        PROCESS_QUERY_LIMITED_INFORMATION, PROCESS_SYNCHRONIZE,
    },
};

const PREFIX: &str = ".diskweave-update-";
const HELPER: &str = "apply.exe";
const CANDIDATE: &str = "next.exe";
const BACKUP: &str = "previous.exe";
const RESULT: &str = "result.txt";
const STARTED: &str = "started";
const FINISHED: &str = "finished";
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
    for file in [CANDIDATE, HELPER, BACKUP, RESULT, STARTED, FINISHED] {
        let _ = fs::remove_file(stage.join(file));
    }
    let _ = fs::remove_dir(stage);
}

pub(super) struct Prepared {
    stage: PathBuf,
    target: PathBuf,
    version: Version,
    hash: [u8; 32],
    handed_off: bool,
}

impl Drop for Prepared {
    fn drop(&mut self) {
        if !self.handed_off {
            clean_stage(&self.stage);
        }
    }
}

pub(super) fn prepare(release: &Release) -> io::Result<Prepared> {
    if crate::elevation::is_elevated()? {
        return Err(io::Error::other(
            "일반 권한으로 DiskWeave를 실행한 뒤 업데이트하세요",
        ));
    }
    let data = network::get("github.com", &release.download, release.size).map_err(|error| {
        io::Error::other(format!(
            "GitHub에서 파일을 받지 못했습니다. 인터넷 연결을 확인하세요. ({error})"
        ))
    })?;
    prepare_at(release, &data, &fs::canonicalize(std::env::current_exe()?)?)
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
    let stage = parent.join(format!("{PREFIX}{}-{nonce}", std::process::id()));
    let hash = sha256(&bytes)?;
    fs::create_dir(&stage)?;
    let prepared = Prepared {
        stage,
        target: target.to_path_buf(),
        version: release.version,
        hash,
        handed_off: false,
    };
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
    pub(super) fn start(mut self) -> io::Result<()> {
        let name = self
            .target
            .file_name()
            .ok_or_else(|| io::Error::other("실행 파일 이름 확인 실패"))?;
        let hash = self
            .hash
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        Command::new(self.stage.join(HELPER))
            .arg("--apply-update")
            .arg(name)
            .arg(std::process::id().to_string())
            .arg(version_label(self.version))
            .arg(hash)
            .spawn()?;
        self.handed_off = true;
        Ok(())
    }
}

fn stage_name(name: &OsStr) -> bool {
    name.to_str()
        .and_then(|name| name.strip_prefix(PREFIX))
        .and_then(|suffix| suffix.split_once('-'))
        .is_some_and(|(pid, nonce)| pid.parse::<u32>().is_ok() && nonce.parse::<u128>().is_ok())
}

fn local_stage(path: &Path) -> io::Result<()> {
    let meta = fs::symlink_metadata(path)?;
    if !meta.is_dir() || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
        return Err(io::Error::other("업데이트 작업 폴더 확인 실패"));
    }
    Ok(())
}

fn lock_target(target: &Path) -> io::Result<OwnedHandle> {
    let identity = blake3::hash(target.to_string_lossy().to_lowercase().as_bytes());
    let name = wide(format!("Local\\DiskWeave.Update.{identity}"));
    let raw = unsafe { CreateMutexW(null(), 1, name.as_ptr()) };
    let status = io::Error::last_os_error();
    if raw.is_null() {
        return Err(status);
    }
    let mutex = unsafe { OwnedHandle::from_raw_handle(raw) };
    if status.raw_os_error() == Some(ERROR_ALREADY_EXISTS as i32) {
        return Err(io::Error::other("다른 DiskWeave 창에서 업데이트 중입니다"));
    }
    Ok(mutex)
}

fn wait_for_parent(pid: u32, target: &Path) -> io::Result<()> {
    let raw = unsafe {
        OpenProcess(
            PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
            0,
            pid,
        )
    };
    if raw.is_null() {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) {
            return Ok(());
        }
        return Err(error);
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
    if unsafe { WaitForSingleObject(process.as_raw_handle(), 45_000) } != WAIT_OBJECT_0 {
        return Err(io::Error::other(
            "DiskWeave가 종료될 때까지 기다렸으나 시간이 초과됐습니다",
        ));
    }
    Ok(())
}

fn restart(target: &Path, stage: &Path) -> io::Result<()> {
    let entered = stage.join(STARTED);
    match fs::remove_file(&entered) {
        Ok(()) => {}
        Err(error) if error.kind() == io::ErrorKind::NotFound => {}
        Err(error) => return Err(error),
    }
    let mut child = Command::new(target)
        .arg("--update-result")
        .arg(stage.file_name().expect("확인된 업데이트 작업 폴더"))
        .spawn()?;
    let deadline = Instant::now() + Duration::from_secs(15);
    loop {
        if let Some(exit) = child.try_wait()? {
            return Err(io::Error::other(format!(
                "DiskWeave를 다시 시작하지 못했습니다 ({exit})"
            )));
        }
        if entered.is_file() {
            return Ok(());
        }
        if Instant::now() >= deadline {
            // 이전 실행 파일 복구 중 새 프로세스의 파일 잠금 방지
            if let Err(error) = child.kill() {
                if child.try_wait()?.is_none() {
                    return Err(error);
                }
            }
            child.wait()?;
            return Err(io::Error::new(
                io::ErrorKind::TimedOut,
                "다시 시작한 DiskWeave 창을 확인하지 못했습니다",
            ));
        }
        std::thread::sleep(Duration::from_millis(60));
    }
}

fn install_and_restart(
    target: &Path,
    stage: &Path,
    next: Version,
    hash: [u8; 32],
) -> io::Result<()> {
    let _lock = lock_target(target)?;
    let current = file_version(target)?;
    if current != version(CURRENT).expect("제품 버전") || next <= current {
        return Err(io::Error::other(
            "실행 파일이 다른 업데이트로 변경되었습니다",
        ));
    }
    let candidate = stage.join(CANDIDATE);
    let meta = fs::symlink_metadata(&candidate)?;
    if !meta.is_file()
        || meta.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0
        || meta.len() > MAX_EXE as u64
    {
        return Err(io::Error::other("교체할 실행 파일을 확인하지 못했습니다"));
    }
    if sha256(&fs::read(&candidate)?)? != hash || file_version(&candidate)? != next {
        return Err(io::Error::other("교체 전에 실행 파일이 변경되었습니다"));
    }
    let backup = stage.join(BACKUP);
    replace_and_launch(target, &candidate, &backup, || restart(target, stage))
}

fn replace_and_launch(
    target: &Path,
    candidate: &Path,
    backup: &Path,
    launch: impl FnOnce() -> io::Result<()>,
) -> io::Result<()> {
    fs::copy(target, backup)?;
    fs::rename(candidate, target)?;
    if let Err(error) = launch() {
        if let Err(restore) = fs::rename(backup, target) {
            return Err(io::Error::other(format!(
                "새 버전 시작 및 이전 파일 복구 실패: {restore}. 이전 파일: {}",
                backup.display()
            )));
        }
        return Err(error);
    }
    Ok(())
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
    let name = Path::new(name);
    if helper.file_name() != Some(OsStr::new(HELPER))
        || !matches!(
            name.components().collect::<Vec<_>>().as_slice(),
            [Component::Normal(_)]
        )
        || !name
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("exe"))
        || name.as_os_str().to_string_lossy().contains(':')
    {
        return Err(io::Error::other(
            "교체 대상 실행 파일 이름을 확인하지 못했습니다",
        ));
    }
    local_stage(stage)?;
    let target = stage
        .parent()
        .expect("확인된 업데이트 작업 폴더")
        .join(name);
    let target = fs::canonicalize(target)?;
    if target.parent() != Some(fs::canonicalize(stage.parent().unwrap())?.as_path()) {
        return Err(io::Error::other(
            "실행 파일 위치가 업데이트 작업 폴더와 일치하지 않습니다",
        ));
    }
    wait_for_parent(pid, &target)?;
    if let Err(error) = install_and_restart(&target, stage, next, hash) {
        if stage.join(BACKUP).exists() && file_version(&target).ok() != version(CURRENT) {
            return Err(error);
        }
        fs::write(stage.join(RESULT), error.to_string())?;
        restart(&target, stage)?;
    }
    fs::write(stage.join(FINISHED), b"")?;
    Ok(())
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
    let mut error = String::new();
    match fs::File::open(stage.join(RESULT)) {
        Ok(file) => {
            file.take(4096).read_to_string(&mut error)?;
        }
        Err(e) if e.kind() == io::ErrorKind::NotFound => {}
        Err(e) => return Err(e),
    }
    let message = if error.is_empty() {
        format!("DiskWeave {CURRENT} 업데이트 완료")
    } else {
        format!("업데이트를 적용하지 못했습니다. {error}")
    };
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

    #[test]
    fn replacement_restores_the_previous_file_if_restarting_fails() {
        let fixture = crate::duplicates::tests::Fixture::new();
        let target = fixture.0.join("DiskWeave.exe");
        let next = fixture.0.join("next.exe");
        let backup = fixture.0.join("previous.exe");
        fs::write(&target, b"old").unwrap();
        fs::write(&next, b"new").unwrap();
        let failure = replace_and_launch(&target, &next, &backup, || {
            assert_eq!(fs::read(&target).unwrap(), b"new");
            Err(io::Error::other("재시작 불가"))
        });
        assert_eq!(failure.unwrap_err().to_string(), "재시작 불가");
        assert_eq!(fs::read(&target).unwrap(), b"old");
        fs::write(&next, b"new").unwrap();
        replace_and_launch(&target, &next, &backup, || Ok(())).unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"new");
        assert_eq!(fs::read(&backup).unwrap(), b"old");
    }

    #[test]
    fn reads_the_running_diskweave_version_resource() {
        let exe = std::env::current_exe().unwrap();
        assert_eq!(Some(file_version(&exe).unwrap()), version(CURRENT));
    }
}
