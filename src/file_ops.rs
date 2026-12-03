use std::{
    ffi::{OsStr, OsString},
    fs::{self, File},
    io,
    os::windows::{
        ffi::OsStrExt,
        fs::{MetadataExt, OpenOptionsExt},
        io::AsRawHandle,
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::GENERIC_READ,
    Storage::FileSystem::*,
    System::{
        Ioctl::FSCTL_GET_REPARSE_POINT,
        SystemServices::{IO_REPARSE_TAG_MOUNT_POINT, IO_REPARSE_TAG_SYMLINK},
        IO::DeviceIoControl,
    },
};
#[derive(Clone, Debug)]
pub enum Action {
    NewFolder { parent: PathBuf, name: OsString },
    Rename { name: OsString },
    Copy { destination: PathBuf },
    Move { destination: PathBuf },
    Delete { permanent: bool },
}
impl Action {
    pub fn label(&self) -> &str {
        match self {
            Self::NewFolder { .. } => "새 폴더",
            Self::Rename { .. } => "이름 변경",
            Self::Copy { .. } => "복사",
            Self::Move { .. } => "이동",
            Self::Delete { permanent: false } => "휴지통으로 이동",
            Self::Delete { permanent: true } => "영구 삭제",
        }
    }
}
#[derive(Clone)]
pub struct Request {
    pub action: Action,
    pub paths: Vec<PathBuf>,
    pub protected: Vec<PathBuf>,
}
#[derive(Clone, Debug)]
pub struct Target {
    pub path: PathBuf,
    pub directory: bool,
    id: (u64, [u8; 16]),
    pub bytes: u64,
    modified: u64,
    reparse_tag: u32,
}
impl Target {
    pub(crate) fn is_link(&self) -> bool {
        self.reparse_tag != 0
    }

    pub fn identity(&self) -> crate::metadata::Identity {
        crate::metadata::Identity {
            volume: self.id.0,
            file: self.id.1,
        }
    }

    pub fn capture(path: &Path) -> io::Result<Self> {
        Self::capture_for(path, false)
    }
    fn capture_for(path: &Path, allow_link: bool) -> io::Result<Self> {
        let path = std::path::absolute(path)?;
        for part in path.ancestors().skip(usize::from(allow_link)) {
            if fs::symlink_metadata(part)?.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT != 0 {
                return Err(io::Error::other(
                    "Junction·Symbolic Link 경로는 변경할 수 없습니다",
                ));
            }
        }
        let file = File::options()
            .access_mode(FILE_READ_ATTRIBUTES)
            .share_mode(7)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&path)?;
        Self::from_file(path, &file, allow_link)
    }
    fn from_file(path: PathBuf, file: &File, allow_link: bool) -> io::Result<Self> {
        let metadata = file.metadata()?;
        let reparse_tag = if metadata.file_attributes() & FILE_ATTRIBUTE_REPARSE_POINT == 0 {
            0
        } else if allow_link {
            deletion_link_tag(file).map_err(|error| {
                io::Error::new(error.kind(), format!("{}: {error}", path.display()))
            })?
        } else {
            return Err(io::Error::other("재분석 지점은 변경할 수 없습니다"));
        };
        let mut info: FILE_ID_INFO = unsafe { std::mem::zeroed() };
        // 같은 열린 핸들의 종류·ID를 확인하며 파일 내용을 읽지 않는 준비 단계.
        if unsafe {
            GetFileInformationByHandleEx(
                file.as_raw_handle(),
                FileIdInfo,
                (&mut info as *mut FILE_ID_INFO).cast(),
                std::mem::size_of_val(&info) as u32,
            )
        } == 0
        {
            return Err(io::Error::last_os_error());
        }
        Ok(Self {
            path,
            directory: metadata.is_dir(),
            id: (info.VolumeSerialNumber, info.FileId.Identifier),
            bytes: metadata.len(),
            modified: metadata.last_write_time(),
            reparse_tag,
        })
    }
    fn unchanged(&self, now: &Self) -> bool {
        now.id == self.id
            && now.directory == self.directory
            && now.reparse_tag == self.reparse_tag
            && (self.directory || (now.bytes == self.bytes && now.modified == self.modified))
    }
    pub fn verify(&self) -> io::Result<()> {
        if !self.unchanged(&Self::capture_for(&self.path, self.is_link())?) {
            return Err(io::Error::other(
                "준비한 뒤 대상이 변경되었습니다. 다시 선택하세요",
            ));
        }
        Ok(())
    }
    fn lock_source(&self) -> io::Result<File> {
        let file = File::options()
            .access_mode(GENERIC_READ)
            .share_mode(1)
            .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
            .open(&self.path)?;
        if !self.unchanged(&Self::from_file(self.path.clone(), &file, false)?) {
            return Err(io::Error::other("복사 직전 원본이 변경되었습니다"));
        }
        Ok(file)
    }
}

fn deletion_link_tag(file: &File) -> io::Result<u32> {
    let mut data = [0u8; MAXIMUM_REPARSE_DATA_BUFFER_SIZE as usize];
    let mut len = 0;
    if unsafe {
        DeviceIoControl(
            file.as_raw_handle(),
            FSCTL_GET_REPARSE_POINT,
            std::ptr::null(),
            0,
            data.as_mut_ptr().cast(),
            data.len() as u32,
            &mut len,
            std::ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    let data = &data[..len as usize];
    let tag = data.first_chunk::<4>().copied().map(u32::from_le_bytes);
    match tag {
        Some(IO_REPARSE_TAG_SYMLINK) => Ok(IO_REPARSE_TAG_SYMLINK),
        Some(IO_REPARSE_TAG_MOUNT_POINT) if is_directory_junction(data) => {
            Ok(IO_REPARSE_TAG_MOUNT_POINT)
        }
        _ => Err(io::Error::other(
            "지원하지 않는 재분석 지점은 삭제할 수 없습니다",
        )),
    }
}

fn is_directory_junction(data: &[u8]) -> bool {
    // 같은 태그를 쓰는 볼륨 마운트 지점과 일반 폴더 정션 구분.
    let Some(&[offset_lo, offset_hi, size_lo, size_hi]) = data.get(8..12) else {
        return false;
    };
    let offset = 16 + u16::from_le_bytes([offset_lo, offset_hi]) as usize;
    let size = u16::from_le_bytes([size_lo, size_hi]) as usize;
    let Some(name) = data.get(offset..offset + size) else {
        return false;
    };
    matches!(
        name.get(..14),
        Some([b'\\', 0, b'?', 0, b'?', 0, b'\\', 0, drive, 0, b':', 0, b'\\', 0])
            if drive.is_ascii_alphabetic()
    )
}
#[derive(Clone, Debug, Default)]
pub struct Progress {
    pub current: PathBuf,
    pub completed: u64,
    pub total: u64,
    pub bytes_done: u64,
    pub bytes_total: u64,
}
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Collision {
    #[default]
    Skip,
    KeepBoth,
    Replace,
}
#[derive(Clone, Debug)]
pub struct PlannedItem {
    pub source: Option<Target>,
    pub path: PathBuf,
    pub destination: PathBuf,
    pub existing: Option<Target>,
    pub collision: Collision,
    pub issue: Option<String>,
    tree: Vec<Target>,
}
#[derive(Clone, Debug)]
pub struct Plan {
    pub action: Action,
    pub items: Vec<PlannedItem>,
    parent: Option<Target>,
}
impl Plan {
    pub fn resolve(&mut self, index: usize, decision: Collision) -> io::Result<()> {
        let item = self
            .items
            .get_mut(index)
            .ok_or_else(|| invalid("선택한 작업 항목이 없습니다"))?;
        if decision == Collision::Replace
            && (item.existing.as_ref().is_none_or(|e| e.directory)
                || item.source.as_ref().is_none_or(|s| s.directory))
        {
            return Err(invalid("파일끼리 충돌할 때만 바꿀 수 있습니다"));
        }
        item.collision = decision;
        Ok(())
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Outcome {
    Completed,
    Skipped,
    Failed(String),
    Cancelled,
    NotProcessed,
}
#[derive(Clone, Debug)]
pub struct ItemResult {
    pub source: Option<PathBuf>,
    pub destination: PathBuf,
    pub outcome: Outcome,
    pub note: Option<String>,
}
impl ItemResult {
    pub fn succeeded(&self) -> bool {
        self.outcome == Outcome::Completed
    }
}
#[derive(Clone, Debug, Default)]
pub struct Report {
    pub action: Option<Action>,
    pub items: Vec<ItemResult>,
    pub affected: Vec<PathBuf>,
    pub cancelled: bool,
}
/// 긴 경로 접두사만 통일하며 원본 경로의 비유니코드 구성요소를 보존.
pub(crate) fn comparable_path(path: &Path) -> io::Result<PathBuf> {
    use std::path::{Component, Prefix};
    let absolute = std::path::absolute(path)?;
    let mut normalized = PathBuf::new();
    for part in absolute.components() {
        match part {
            Component::Prefix(prefix) => match prefix.kind() {
                Prefix::VerbatimDisk(drive) => normalized.push(format!("{}:", drive as char)),
                Prefix::VerbatimUNC(server, share) => {
                    let mut unc = OsString::from("\\\\");
                    unc.push(server);
                    unc.push("\\");
                    unc.push(share);
                    normalized.push(unc);
                }
                _ => normalized.push(part.as_os_str()),
            },
            _ => normalized.push(part.as_os_str()),
        }
    }
    Ok(normalized)
}
pub(crate) fn contains_path(parent: &Path, child: &Path) -> io::Result<bool> {
    crate::locations::contains_path(&comparable_path(parent)?, &comparable_path(child)?)
}
fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidInput, message)
}
pub fn validate_name(name: &OsStr) -> io::Result<()> {
    let raw: Vec<_> = name.encode_wide().collect();
    if raw.is_empty()
        || raw.len() > 255
        || raw
            .iter()
            .any(|n| *n < 32 || [34, 42, 47, 58, 60, 62, 63, 92, 124].contains(n))
        || [32, 46].contains(raw.last().unwrap())
    {
        return Err(invalid(
            "이름에 사용할 수 없는 문자·길이·끝 공백이 있습니다",
        ));
    }
    let name = name.to_string_lossy();
    let base = name.split('.').next().unwrap().to_ascii_uppercase();
    if ["CON", "PRN", "AUX", "NUL", "CONIN$", "CONOUT$"].contains(&base.as_str())
        || ((base.starts_with("COM") || base.starts_with("LPT"))
            && base.chars().count() == 4
            && matches!(base.chars().last(), Some('1'..='9' | '¹' | '²' | '³')))
    {
        return Err(invalid("Windows 예약 이름은 사용할 수 없습니다"));
    }
    Ok(())
}
fn wide(path: &Path) -> Vec<u16> {
    path.as_os_str().encode_wide().chain(Some(0)).collect()
}
fn existing(path: &Path) -> io::Result<Option<Target>> {
    match fs::symlink_metadata(path) {
        Ok(_) => Target::capture(path).map(Some),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e),
    }
}
fn collect(
    source: &Target,
    allow_links: bool,
    cancel: &impl Fn() -> bool,
) -> io::Result<Vec<Target>> {
    let mut entries = vec![source.clone()];
    let mut pending = vec![source.clone()];
    while let Some(parent) = pending.pop() {
        crate::output::check(cancel)?;
        if parent.directory && !parent.is_link() {
            for child in fs::read_dir(&parent.path)? {
                crate::output::check(cancel)?;
                let child = Target::capture_for(&child?.path(), allow_links)?;
                if child.directory && !child.is_link() {
                    pending.push(child.clone());
                }
                entries.push(child);
            }
        }
    }
    entries.sort_by(|a, b| a.path.cmp(&b.path));
    Ok(entries)
}
fn check_tree(item: &PlannedItem, allow_links: bool, cancel: &impl Fn() -> bool) -> io::Result<()> {
    let source = item
        .source
        .as_ref()
        .ok_or_else(|| invalid("원본 항목이 없습니다"))?;
    let now = collect(source, allow_links, cancel)?;
    if now.len() != item.tree.len()
        || now
            .iter()
            .zip(&item.tree)
            .any(|(a, b)| a.path != b.path || !b.unchanged(a))
    {
        return Err(io::Error::other("준비한 뒤 폴더 내용이 변경되었습니다"));
    }
    Ok(())
}
fn selected_roots(paths: &[PathBuf]) -> io::Result<Vec<PathBuf>> {
    let mut paths: Vec<_> = paths
        .iter()
        .map(std::path::absolute)
        .collect::<io::Result<_>>()?;
    paths.sort_by_key(|p| p.components().count());
    let mut roots: Vec<PathBuf> = vec![];
    for path in paths {
        let mut covered = false;
        for root in &roots {
            covered |= contains_path(root, &path)?;
        }
        if !covered {
            roots.push(path);
        }
    }
    Ok(roots)
}
fn protect(source: &Target, roots: &[PathBuf]) -> io::Result<()> {
    if source.path.parent().is_none() {
        return Err(invalid("드라이브 자체는 변경할 수 없습니다"));
    }
    for root in roots {
        if contains_path(&source.path, &std::path::absolute(root)?)? {
            return Err(invalid("분석 위치의 루트·상위 폴더는 변경할 수 없습니다"));
        }
    }
    Ok(())
}
#[cfg(test)]
pub fn prepare(
    request: Request,
    cancel: &impl Fn() -> bool,
    progress: &mut impl FnMut(Progress),
) -> io::Result<Plan> {
    prepare_expected(request, None, cancel, progress)
}

pub fn prepare_expected(
    request: Request,
    expected: Option<(crate::metadata::Identity, bool)>,
    cancel: &impl Fn() -> bool,
    progress: &mut impl FnMut(Progress),
) -> io::Result<Plan> {
    crate::output::check(cancel)?;
    if expected.is_some()
        && (request.paths.len() != 1 || !matches!(request.action, Action::Delete { .. }))
    {
        return Err(invalid("검색에서 선택한 항목 하나만 삭제할 수 있습니다"));
    }
    if matches!(request.action, Action::Delete { .. }) {
        if request.paths.is_empty() {
            return Err(invalid("삭제할 항목을 선택하세요"));
        }
        let mut items = vec![];
        for path in selected_roots(&request.paths)? {
            crate::output::check(cancel)?;
            progress(Progress {
                current: path.clone(),
                ..Default::default()
            });
            let mut item = PlannedItem {
                path: path.clone(),
                source: None,
                destination: path.clone(),
                existing: None,
                collision: Collision::Skip,
                issue: None,
                tree: vec![],
            };
            let source = Target::capture_for(&path, true);
            if let Some((id, directory)) = expected {
                let target = source
                    .as_ref()
                    .map_err(|e| invalid(&format!("검색 결과를 다시 확인하세요. {e}")))?;
                if target.identity() != id || target.directory != directory {
                    return Err(invalid(
                        "검색한 항목이 다른 파일 또는 폴더로 바뀌었습니다. 다시 검색해 주세요",
                    ));
                }
            }
            let result: io::Result<()> = (|| {
                let source = source?;
                protect(&source, &request.protected)?;
                item.tree = collect(&source, true, cancel)?;
                item.source = Some(source);
                Ok(())
            })();
            if let Err(error) = result {
                if error.kind() == io::ErrorKind::Interrupted {
                    return Err(error);
                }
                item.issue = Some(error.to_string());
            }
            items.push(item);
        }
        return Ok(Plan {
            action: request.action,
            items,
            parent: None,
        });
    }
    if let Action::Copy { destination } | Action::Move { destination } = &request.action {
        if request.paths.is_empty() {
            return Err(invalid("복사할 항목을 선택하세요"));
        }
        let parent = Target::capture(destination)?;
        if !parent.directory {
            return Err(invalid("목적지는 폴더여야 합니다"));
        }
        let roots = selected_roots(&request.paths)?;
        let mut items = Vec::new();
        for path in roots {
            crate::output::check(cancel)?;
            let name = path
                .file_name()
                .ok_or_else(|| invalid("드라이브 전체를 파일 작업 대상으로 사용할 수 없습니다"))?;
            let destination = parent.path.join(name);
            let mut item = PlannedItem {
                source: None,
                path: path.clone(),
                destination,
                existing: None,
                collision: Collision::Skip,
                issue: None,
                tree: vec![],
            };
            let result: io::Result<()> = (|| {
                let source = Target::capture(&path)?;
                if matches!(request.action, Action::Move { .. }) {
                    protect(&source, &request.protected)?;
                }
                if contains_path(&source.path, &parent.path)? {
                    return Err(invalid("자기 자신 또는 하위 폴더로 복사할 수 없습니다"));
                }
                item.existing = existing(&item.destination)?;
                if item.existing.as_ref().is_some_and(|e| e.id == source.id) {
                    return Err(invalid("원본과 목적지가 같은 파일입니다"));
                }
                item.tree = collect(&source, false, cancel)?;
                item.source = Some(source);
                Ok(())
            })();
            if let Err(e) = result {
                if e.kind() == io::ErrorKind::Interrupted {
                    return Err(e);
                }
                item.issue = Some(e.to_string());
            }
            progress(Progress {
                current: path,
                completed: items.len() as u64,
                total: 0,
                ..Default::default()
            });
            items.push(item);
        }
        return Ok(Plan {
            action: request.action,
            items,
            parent: Some(parent),
        });
    }
    let (parent, source, name) = match &request.action {
        Action::NewFolder { parent, name } => {
            if !request.paths.is_empty() {
                return Err(invalid("새 폴더는 현재 폴더를 지정하세요"));
            }
            (Target::capture(parent)?, None, name)
        }
        Action::Rename { name } => {
            if request.paths.len() != 1 {
                return Err(invalid("이름을 바꿀 항목 하나를 선택하세요"));
            }
            let source = Target::capture(&request.paths[0])?;
            for root in &request.protected {
                let root = std::path::absolute(root)?;
                if contains_path(&source.path, &root)? {
                    return Err(invalid("분석 위치의 루트·상위 폴더는 변경할 수 없습니다"));
                }
            }
            let parent = source
                .path
                .parent()
                .ok_or_else(|| invalid("드라이브 자체는 변경할 수 없습니다"))?;
            (Target::capture(parent)?, Some(source), name)
        }
        Action::Copy { .. } | Action::Move { .. } | Action::Delete { .. } => unreachable!(),
    };
    validate_name(name)?;
    if !parent.directory {
        return Err(invalid("목적지는 폴더여야 합니다"));
    }
    let destination = parent.path.join(name);
    if let Some(other) = existing(&destination)? {
        let case_only = if let Some(source) = &source {
            source.id == other.id
                && source.path != destination
                && contains_path(&source.path, &destination)?
        } else {
            false
        };
        if !case_only {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                "같은 이름이 이미 있습니다",
            ));
        }
    }
    let tree = source
        .as_ref()
        .map(|s| collect(s, false, cancel))
        .transpose()?
        .unwrap_or_default();
    progress(Progress {
        current: destination.clone(),
        total: 1,
        ..Default::default()
    });
    Ok(Plan {
        action: request.action,
        items: vec![PlannedItem {
            path: source
                .as_ref()
                .map_or_else(|| parent.path.clone(), |s| s.path.clone()),
            source,
            destination,
            existing: None,
            collision: Collision::Skip,
            issue: None,
            tree,
        }],
        parent: Some(parent),
    })
}
fn rename(from: &Path, to: &Path) -> io::Result<()> {
    let from = wide(from);
    let to = wide(to);
    if unsafe { MoveFileExW(from.as_ptr(), to.as_ptr(), 0) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
static NEXT_TEMP: AtomicU64 = AtomicU64::new(0);
fn temp_name(parent: &Path) -> PathBuf {
    parent.join(format!(
        ".diskweave-{}-{}.partial",
        std::process::id(),
        NEXT_TEMP.fetch_add(1, Ordering::Relaxed)
    ))
}
struct CopyProgress<'a> {
    cancel: &'a dyn Fn() -> bool,
    progress: &'a mut dyn FnMut(Progress),
    value: Progress,
    panicked: bool,
}
unsafe extern "system" fn copying(
    total: i64,
    done: i64,
    _stream_total: i64,
    _stream_done: i64,
    _stream: u32,
    _reason: u32,
    _from: windows_sys::Win32::Foundation::HANDLE,
    _to: windows_sys::Win32::Foundation::HANDLE,
    data: *const std::ffi::c_void,
) -> u32 {
    // CopyFileExW의 동기 호출 동안만 살아 있는 콜백 상태. FFI 밖으로 panic 전파 차단.
    let state = unsafe { &mut *(data as *mut CopyProgress<'_>) };
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        state.value.bytes_total = total.max(0) as u64;
        state.value.bytes_done = done.max(0) as u64;
        (state.progress)(state.value.clone());
        if (state.cancel)() {
            PROGRESS_CANCEL
        } else {
            PROGRESS_CONTINUE
        }
    })) {
        Ok(value) => value,
        Err(_) => {
            state.panicked = true;
            PROGRESS_CANCEL
        }
    }
}
fn copy_file(
    source: &Target,
    to: &Path,
    cancel: &impl Fn() -> bool,
    progress: &mut impl FnMut(Progress),
    value: Progress,
) -> io::Result<()> {
    crate::output::check(cancel)?;
    let _source = source.lock_source()?;
    let from = wide(&source.path);
    let to = wide(to);
    let mut state = CopyProgress {
        cancel,
        progress,
        value,
        panicked: false,
    };
    let result = unsafe {
        CopyFileExW(
            from.as_ptr(),
            to.as_ptr(),
            Some(copying),
            (&mut state as *mut CopyProgress<'_>).cast(),
            std::ptr::null_mut(),
            COPY_FILE_FAIL_IF_EXISTS | COPY_FILE_COPY_SYMLINK,
        )
    };
    if result == 0 {
        crate::output::check(cancel)?;
        if state.panicked {
            return Err(io::Error::other("진행 콜백 처리 실패"));
        }
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
fn keep_both(path: &Path, directory: bool) -> io::Result<PathBuf> {
    for n in 2..=10000 {
        let mut name = if directory {
            path.file_name().unwrap().to_owned()
        } else {
            path.file_stem().unwrap().to_owned()
        };
        name.push(format!(" ({n})"));
        if !directory {
            if let Some(ext) = path.extension() {
                name.push(".");
                name.push(ext);
            }
        }
        let candidate = path.with_file_name(name);
        if existing(&candidate)?.is_none() {
            return Ok(candidate);
        }
    }
    Err(io::Error::other("사용할 수 있는 새 이름을 찾지 못했습니다"))
}

fn windows_replace(destination: &Path, staged: &Path, backup: &Path) -> io::Result<()> {
    let destination = wide(destination);
    let staged = wide(staged);
    let backup = wide(backup);
    if unsafe {
        ReplaceFileW(
            destination.as_ptr(),
            staged.as_ptr(),
            backup.as_ptr(),
            0,
            std::ptr::null(),
            std::ptr::null(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

fn replace_with_backup(
    existing: &Target,
    staged: &Path,
    replace: impl FnOnce(&Path, &Path, &Path) -> io::Result<()>,
) -> io::Result<()> {
    let destination = &existing.path;
    let parent = destination
        .parent()
        .ok_or_else(|| invalid("대상 상위 폴더 없음"))?;
    let name = destination
        .file_name()
        .ok_or_else(|| invalid("대상 파일 이름 없음"))?;
    let recovery_folder = temp_name(parent).with_extension("backup");
    fs::create_dir(&recovery_folder)?;
    let recovery_folder = Target::capture(&recovery_folder)?;
    let backup = Target {
        path: recovery_folder.path.join(name),
        ..existing.clone()
    };

    let result = (|| {
        existing.verify()?;
        match replace(destination, staged, &backup.path) {
            Ok(()) => remove_bound(&backup).map_err(|error| {
                io::Error::new(
                    error.kind(),
                    format!("대상 교체 완료 · 기존 파일 백업 정리 실패: {error}"),
                )
            }),
            Err(error) => {
                if existing.verify().is_err() {
                    // 부분 실패로 옮겨진 기존 파일만 복구하며, 새로 생긴 대상은 덮어쓰지 않음.
                    if let Err(restore) = backup
                        .verify()
                        .and_then(|_| rename(&backup.path, destination))
                    {
                        return Err(io::Error::new(
                            error.kind(),
                            format!("{error} · 기존 파일 복구 실패: {restore}"),
                        ));
                    }
                }
                Err(error)
            }
        }
    })();

    // 백업에 파일이 남았으면 폴더를 보존하고 위치를 안내.
    match (result, remove_bound(&recovery_folder)) {
        (Ok(()), Ok(())) => Ok(()),
        (Err(error), Ok(())) => Err(error),
        (result, Err(cleanup)) => {
            let detail = result
                .err()
                .map_or_else(|| "대상 교체 완료".to_owned(), |error| error.to_string());
            Err(io::Error::new(
                cleanup.kind(),
                format!(
                    "{detail} · 백업 폴더를 확인하세요: {} ({cleanup})",
                    recovery_folder.path.display()
                ),
            ))
        }
    }
}

fn copy_item(
    item: &PlannedItem,
    parent: &Target,
    cancel: &impl Fn() -> bool,
    progress: &mut impl FnMut(Progress),
    value: Progress,
    destination: &Path,
) -> io::Result<()> {
    check_tree(item, false, cancel)?;
    let source = item.source.as_ref().unwrap();
    let staged = temp_name(&parent.path);
    let mut owned = None;
    let result: io::Result<()> = (|| {
        if source.directory {
            fs::create_dir(&staged)?;
            owned = Some(Target::capture(&staged)?);
            let mut entries: Vec<_> = item.tree.iter().filter(|t| t.path != source.path).collect();
            entries.sort_by_key(|t| t.path.components().count());
            for target in entries {
                crate::output::check(cancel)?;
                let to = staged.join(
                    target
                        .path
                        .strip_prefix(&source.path)
                        .map_err(|_| invalid("원본 폴더 범위 오류"))?,
                );
                if target.directory {
                    target.verify()?;
                    fs::create_dir(&to)?;
                } else {
                    copy_file(
                        target,
                        &to,
                        cancel,
                        progress,
                        Progress {
                            current: target.path.clone(),
                            ..value.clone()
                        },
                    )?;
                }
            }
        } else {
            copy_file(source, &staged, cancel, progress, value)?;
            owned = Some(Target::capture(&staged)?);
        }
        crate::output::check(cancel)?;
        parent.verify()?;
        if item.collision == Collision::Replace {
            replace_with_backup(item.existing.as_ref().unwrap(), &staged, windows_replace)?;
        } else {
            rename(&staged, destination)?;
        }
        Ok(())
    })();
    if let Err(error) = &result {
        if let Some(owned) = owned {
            if owned.verify().is_ok() {
                let cleanup = if owned.directory {
                    fs::remove_dir_all(&staged)
                } else {
                    fs::remove_file(&staged)
                };
                if let Err(cleanup) = cleanup {
                    return Err(io::Error::new(
                        error.kind(),
                        format!(
                            "{}; 임시 출력 정리 실패 {}: {cleanup}",
                            error,
                            staged.display()
                        ),
                    ));
                }
            } else if staged.try_exists()? {
                return Err(io::Error::new(
                    error.kind(),
                    format!(
                        "{error}; 임시 출력의 식별자가 바뀌어 보존함: {}",
                        staged.display()
                    ),
                ));
            }
        } else if staged.try_exists()? {
            return Err(io::Error::new(
                error.kind(),
                format!(
                    "{error}; 확인하지 못한 임시 출력을 보존함: {}",
                    staged.display()
                ),
            ));
        }
    }
    result
}
fn remove_bound(target: &Target) -> io::Result<()> {
    let file = File::options()
        .access_mode(DELETE | FILE_READ_ATTRIBUTES)
        .share_mode(3)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OPEN_REPARSE_POINT)
        .open(&target.path)?;
    if !target.unchanged(&Target::from_file(
        target.path.clone(),
        &file,
        target.is_link(),
    )?) {
        return Err(io::Error::other("원본 제거 직전 대상이 변경되었습니다"));
    }
    let info = FILE_DISPOSITION_INFO { DeleteFile: true };
    // 링크를 따라가지 않고 식별자를 확인한 핸들만 삭제 표시.
    if unsafe {
        SetFileInformationByHandle(
            file.as_raw_handle(),
            FileDispositionInfo,
            (&info as *const FILE_DISPOSITION_INFO).cast(),
            std::mem::size_of_val(&info) as u32,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}
fn remove_tree(
    item: &PlannedItem,
    allow_links: bool,
    cancel: &impl Fn() -> bool,
    mut removed: impl FnMut(),
) -> io::Result<()> {
    check_tree(item, allow_links, cancel)?;
    let mut entries: Vec<_> = item.tree.iter().collect();
    entries.sort_by_key(|target| std::cmp::Reverse(target.path.components().count()));
    for target in entries {
        crate::output::check(cancel)?;
        remove_bound(target)?;
        removed();
    }
    Ok(())
}
fn move_item(
    item: &PlannedItem,
    parent: &Target,
    cancel: &impl Fn() -> bool,
    progress: &mut impl FnMut(Progress),
    value: Progress,
    destination: &Path,
) -> io::Result<()> {
    check_tree(item, false, cancel)?;
    crate::output::check(cancel)?;
    // 디렉터리의 교차 볼륨 이름 교체는 ERROR_NOT_SAME_DEVICE 외 오류도 반환 가능하므로 ID로 사전 분기.
    if item.collision != Collision::Replace && item.source.as_ref().unwrap().id.0 == parent.id.0 {
        match rename(&item.source.as_ref().unwrap().path, destination) {
            Ok(()) => return Ok(()),
            Err(error) if error.raw_os_error() == Some(17) => {}
            Err(error) => return Err(error),
        }
    }
    copy_item(item, parent, cancel, progress, value, destination)?;
    remove_tree(item, false, cancel, || {}).map_err(|error| {
        io::Error::new(
            error.kind(),
            format!("목적지 복사 완료 · 원본 일부 또는 전체 유지: {error}"),
        )
    })
}
pub fn execute(
    plan: Plan,
    cancel: &impl Fn() -> bool,
    progress: &mut impl FnMut(Progress),
) -> Report {
    execute_with_recycler(plan, cancel, progress, &mut crate::recycle::send)
}
pub fn execute_with_recycler(
    plan: Plan,
    cancel: &impl Fn() -> bool,
    progress: &mut impl FnMut(Progress),
    recycle: &mut impl FnMut(&Target) -> io::Result<PathBuf>,
) -> Report {
    let mut report = Report {
        action: Some(plan.action.clone()),
        ..Default::default()
    };
    let deleting = matches!(plan.action, Action::Delete { .. });
    let permanent = matches!(plan.action, Action::Delete { permanent: true });
    let total = if permanent {
        plan.items.iter().map(|item| item.tree.len() as u64).sum()
    } else {
        plan.items.len() as u64
    };
    let mut removed = 0;
    for item in plan.items {
        if report.cancelled {
            report.items.push(ItemResult {
                source: item.source.as_ref().map(|s| s.path.clone()),
                destination: item.destination,
                outcome: Outcome::NotProcessed,
                note: None,
            });
            continue;
        }
        let source = item.source.as_ref().map(|s| s.path.clone());
        let mut destination = item.destination.clone();
        let value = Progress {
            current: item.path.clone(),
            completed: if permanent {
                removed
            } else {
                report.items.len() as u64
            },
            total,
            ..Default::default()
        };
        if deleting {
            progress(value.clone());
        }
        let result = (|| {
            crate::output::check(cancel)?;
            if let Some(issue) = &item.issue {
                return Err(io::Error::other(issue.clone()));
            }
            if let Some(parent) = &plan.parent {
                parent.verify()?;
            }
            if let Some(source) = &item.source {
                source.verify()?;
            }
            if let Some(existing) = &item.existing {
                match item.collision {
                    Collision::Skip => return Ok(Outcome::Skipped),
                    Collision::KeepBoth => {
                        destination =
                            keep_both(&destination, item.source.as_ref().unwrap().directory)?
                    }
                    Collision::Replace => {
                        existing.verify()?;
                    }
                }
            }
            match &plan.action {
                Action::Delete { permanent: false } => {
                    check_tree(&item, true, cancel)?;
                    destination = recycle(item.source.as_ref().unwrap())?;
                }
                Action::Delete { permanent: true } => {
                    let mut last_update = Instant::now();
                    remove_tree(&item, true, cancel, || {
                        removed += 1;
                        if last_update.elapsed() >= Duration::from_millis(75) {
                            progress(Progress {
                                completed: removed,
                                ..value.clone()
                            });
                            last_update = Instant::now();
                        }
                    })?;
                }
                Action::NewFolder { .. } => fs::create_dir(&destination)?,
                Action::Rename { .. } => {
                    check_tree(&item, false, cancel)?;
                    rename(&item.source.as_ref().unwrap().path, &destination)?;
                }
                Action::Move { .. } => move_item(
                    &item,
                    plan.parent.as_ref().unwrap(),
                    cancel,
                    progress,
                    value.clone(),
                    &destination,
                )?,
                Action::Copy { .. } => copy_item(
                    &item,
                    plan.parent.as_ref().unwrap(),
                    cancel,
                    progress,
                    value.clone(),
                    &destination,
                )?,
            }
            Ok(Outcome::Completed)
        })();
        let mut note = None;
        let outcome = match result {
            Ok(outcome) => outcome,
            Err(e) if e.kind() == io::ErrorKind::Interrupted => {
                report.cancelled = true;
                note = Some(e.to_string());
                Outcome::Cancelled
            }
            Err(e) => Outcome::Failed(e.to_string()),
        };
        if outcome != Outcome::Skipped {
            if let Some(parent) = &plan.parent {
                report.affected.push(if outcome == Outcome::Completed {
                    destination.clone()
                } else {
                    // 실패 시 임시 출력이 남았을 가능성이 있어 상위 경로까지 갱신.
                    parent.path.clone()
                });
            }
            if !matches!(plan.action, Action::Copy { .. }) {
                if let Some(path) = &source {
                    report.affected.push(path.clone());
                }
            }
        }
        report.items.push(ItemResult {
            source,
            destination,
            outcome,
            note,
        });
        progress(Progress {
            completed: if permanent {
                removed
            } else {
                report.items.len() as u64
            },
            ..value
        });
    }
    report
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        fs,
        path::PathBuf,
        time::{SystemTime, UNIX_EPOCH},
    };
    struct Fixture(PathBuf);
    impl Fixture {
        fn new() -> Self {
            let path = std::env::temp_dir().join(format!(
                "diskweave-operations-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos()
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
    }
    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }
    #[test]
    fn recycle_from_search_refuses_a_replacement_at_the_same_path() {
        let f = Fixture::new();
        let path = f.0.join("report.txt");
        fs::write(&path, b"original").unwrap();
        let found = Target::capture(&path).unwrap();
        fs::rename(&path, f.0.join("original.txt")).unwrap();
        fs::write(&path, b"replacement").unwrap();
        let request = Request {
            action: Action::Delete { permanent: false },
            paths: vec![path.clone()],
            protected: vec![f.0.clone()],
        };
        let plan = prepare_expected(
            request,
            Some((found.identity(), false)),
            &|| false,
            &mut |_| {},
        );
        assert!(plan.is_err());
        assert_eq!(fs::read(path).unwrap(), b"replacement");
    }

    #[test]
    fn failed_replacement_restores_the_existing_file_or_preserves_the_backup() {
        use windows_sys::Win32::Foundation::{
            ERROR_UNABLE_TO_MOVE_REPLACEMENT, ERROR_UNABLE_TO_MOVE_REPLACEMENT_2,
        };

        for (code, moved, occupied) in [
            (ERROR_UNABLE_TO_MOVE_REPLACEMENT, false, false),
            (ERROR_UNABLE_TO_MOVE_REPLACEMENT_2, true, false),
            (ERROR_UNABLE_TO_MOVE_REPLACEMENT_2, true, true),
        ] {
            let f = Fixture::new();
            let path = f.0.join("document.txt");
            let staged = f.0.join("copy.partial");
            fs::write(&path, b"original").unwrap();
            fs::write(&staged, b"copy").unwrap();
            let original = Target::capture(&path).unwrap();
            let mut backup_path = PathBuf::new();
            let error = replace_with_backup(&original, &staged, |destination, _, backup| {
                backup_path = backup.to_owned();
                if moved {
                    fs::rename(destination, backup).unwrap();
                }
                if occupied {
                    fs::write(destination, b"another file").unwrap();
                }
                Err(io::Error::from_raw_os_error(code as i32))
            })
            .unwrap_err();
            assert_eq!(fs::read(&staged).unwrap(), b"copy");
            if occupied {
                assert_eq!(fs::read(&path).unwrap(), b"another file");
                assert_eq!(fs::read(&backup_path).unwrap(), b"original");
                assert!(error
                    .to_string()
                    .contains(&backup_path.parent().unwrap().display().to_string()));
            } else {
                assert_eq!(error.raw_os_error(), Some(code as i32));
                assert_eq!(fs::read(&path).unwrap(), b"original");
                original.verify().unwrap();
                assert!(!backup_path.parent().unwrap().exists());
            }
        }
    }

    #[test]
    fn replacing_a_file_with_alternate_streams_preserves_source_and_replacement_content() {
        let f = Fixture::new();
        fs::create_dir(f.0.join("to")).unwrap();
        fs::write(f.0.join("source"), b"before").unwrap();
        fs::write(f.0.join("source:note"), b"ADS").unwrap();
        let request = Request {
            action: Action::Copy {
                destination: f.0.join("to"),
            },
            paths: vec![f.0.join("source")],
            protected: vec![f.0.clone()],
        };
        assert!(execute(
            prepare(request.clone(), &|| false, &mut |_| {}).unwrap(),
            &|| false,
            &mut |_| {}
        )
        .items[0]
            .succeeded());
        fs::write(f.0.join("source"), b"after").unwrap();
        let mut plan = prepare(request, &|| false, &mut |_| {}).unwrap();
        plan.resolve(0, Collision::Replace).unwrap();
        let report = execute(plan, &|| false, &mut |_| {});
        assert!(report.items[0].succeeded(), "{:?}", report.items);
        assert_eq!(fs::read(f.0.join("to/source")).unwrap(), b"after");
        assert_eq!(fs::read(f.0.join("to/source:note")).unwrap(), b"ADS");
        assert_eq!(fs::read(f.0.join("source:note")).unwrap(), b"ADS");
        assert_eq!(fs::read_dir(f.0.join("to")).unwrap().count(), 1);
    }
    #[test]
    fn extended_windows_paths_cannot_bypass_root_protection_or_self_copy_checks() {
        let f = Fixture::new();
        fs::create_dir_all(f.0.join("protected/sub")).unwrap();
        fs::create_dir(f.0.join("to")).unwrap();
        let extended = fs::canonicalize(f.0.join("protected")).unwrap();
        let plan = prepare(
            Request {
                action: Action::Delete { permanent: false },
                paths: vec![extended.clone()],
                protected: vec![f.0.join("protected")],
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        assert!(plan.items[0].issue.is_some());
        let plan = prepare(
            Request {
                action: Action::Copy {
                    destination: fs::canonicalize(f.0.join("protected/sub")).unwrap(),
                },
                paths: vec![f.0.join("protected")],
                protected: vec![],
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        assert!(plan.items[0].issue.is_some());
    }
    #[test]
    fn replacement_revalidates_destination_and_partial_failures_preserve_other_sources() {
        let f = Fixture::new();
        fs::create_dir(f.0.join("to")).unwrap();
        fs::write(f.0.join("a"), b"A").unwrap();
        fs::write(f.0.join("b"), b"B").unwrap();
        fs::write(f.0.join("to/a"), b"old").unwrap();
        let request = Request {
            action: Action::Copy {
                destination: f.0.join("to"),
            },
            paths: vec![f.0.join("a"), f.0.join("b")],
            protected: vec![f.0.clone()],
        };
        let mut plan = prepare(request, &|| false, &mut |_| {}).unwrap();
        plan.resolve(0, Collision::Replace).unwrap();
        fs::rename(f.0.join("to/a"), f.0.join("to/old-a")).unwrap();
        fs::write(f.0.join("to/a"), b"new target").unwrap();
        let report = execute(plan, &|| false, &mut |_| {});
        assert!(matches!(report.items[0].outcome, Outcome::Failed(_)));
        assert!(report.items[1].succeeded());
        assert_eq!(fs::read(f.0.join("to/a")).unwrap(), b"new target");
        assert_eq!(fs::read(f.0.join("to/b")).unwrap(), b"B");
        assert_eq!(fs::read(f.0.join("a")).unwrap(), b"A");
        assert_eq!(fs::read(f.0.join("b")).unwrap(), b"B");
        fs::create_dir(f.0.join("folder")).unwrap();
        fs::write(f.0.join("folder/keep"), b"tree").unwrap();
        fs::create_dir(f.0.join("to/folder")).unwrap();
        let mut plan = prepare(
            Request {
                action: Action::Copy {
                    destination: f.0.join("to"),
                },
                paths: vec![f.0.join("folder")],
                protected: vec![f.0.clone()],
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        assert!(plan.resolve(0, Collision::Replace).is_err());
        plan.resolve(0, Collision::KeepBoth).unwrap();
        assert!(execute(plan, &|| false, &mut |_| {}).items[0].succeeded());
        assert_eq!(fs::read(f.0.join("to/folder (2)/keep")).unwrap(), b"tree");
        assert_eq!(fs::read_dir(f.0.join("to/folder")).unwrap().count(), 0);
    }
    #[test]
    fn case_only_rename_preserves_content_and_does_not_replace_other_files() {
        let f = Fixture::new();
        let original = f.0.join("Report.txt");
        fs::write(&original, b"content").unwrap();
        let request = Request {
            action: Action::Rename {
                name: "report.TXT".into(),
            },
            paths: vec![original],
            protected: vec![f.0.clone()],
        };
        let plan = prepare(request, &|| false, &mut |_| {}).unwrap();
        assert!(execute(plan, &|| false, &mut |_| {}).items[0].succeeded());
        let names: Vec<_> = fs::read_dir(&f.0)
            .unwrap()
            .map(|e| e.unwrap().file_name())
            .collect();
        assert_eq!(names, vec![OsString::from("report.TXT")]);
        assert_eq!(fs::read(f.0.join("report.TXT")).unwrap(), b"content");
    }
    #[test]
    fn recycle_failures_never_fall_back_to_deletion_and_cancel_keeps_remaining_items() {
        use std::cell::Cell;
        let f = Fixture::new();
        fs::create_dir(f.0.join("fake-bin")).unwrap();
        for name in ["a", "b", "c"] {
            fs::write(f.0.join(name), b"keep").unwrap();
        }
        let request = Request {
            action: Action::Delete { permanent: false },
            paths: ["a", "b", "c"].iter().map(|n| f.0.join(n)).collect(),
            protected: vec![f.0.clone()],
        };
        let plan = prepare(request.clone(), &|| false, &mut |_| {}).unwrap();
        let report = execute_with_recycler(plan, &|| false, &mut |_| {}, &mut |_| {
            Err(io::Error::new(io::ErrorKind::Unsupported, "휴지통 미지원"))
        });
        assert_eq!(report.items.len(), 3);
        assert!(report
            .items
            .iter()
            .all(|r| matches!(r.outcome, Outcome::Failed(_))));
        for name in ["a", "b", "c"] {
            assert_eq!(fs::read(f.0.join(name)).unwrap(), b"keep");
        }
        let stop = Cell::new(false);
        let plan = prepare(request, &|| false, &mut |_| {}).unwrap();
        let report = execute_with_recycler(plan, &|| stop.get(), &mut |_| {}, &mut |target| {
            let to = f.0.join("fake-bin").join(target.path.file_name().unwrap());
            fs::rename(&target.path, &to)?;
            stop.set(true);
            Ok(to)
        });
        assert!(report.cancelled);
        assert_eq!(report.items.len(), 3);
        assert_eq!(report.items[0].outcome, Outcome::Completed);
        assert_eq!(report.items[2].outcome, Outcome::NotProcessed);
        assert!(f.0.join("b").exists() && f.0.join("c").exists());
    }

    #[test]
    fn permanent_deletion_counts_children_and_leaves_unselected_files() {
        let f = Fixture::new();
        let folder = f.0.join("selected");
        fs::create_dir_all(folder.join("nested")).unwrap();
        fs::write(folder.join("a"), b"a").unwrap();
        fs::write(folder.join("nested/b"), b"b").unwrap();
        fs::write(f.0.join("keep"), b"keep").unwrap();
        fs::hard_link(folder.join("a"), f.0.join("other-link")).unwrap();
        let plan = prepare(
            Request {
                action: Action::Delete { permanent: true },
                paths: vec![folder.clone(), folder.join("nested/b")],
                protected: vec![f.0.clone()],
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        let mut counts = Vec::new();
        let report = execute_with_recycler(
            plan,
            &|| false,
            &mut |progress| counts.push((progress.completed, progress.total)),
            &mut |_| panic!("영구 삭제는 휴지통을 호출하지 않음"),
        );
        assert_eq!(report.items.len(), 1);
        assert!(report.items[0].succeeded(), "{:?}", report.items);
        assert_eq!(counts.first(), Some(&(0, 4)));
        assert_eq!(counts.last(), Some(&(4, 4)));
        assert_eq!(report.affected.as_slice(), std::slice::from_ref(&folder));
        assert!(!folder.exists());
        assert_eq!(fs::read(f.0.join("keep")).unwrap(), b"keep");
        assert_eq!(fs::read(f.0.join("other-link")).unwrap(), b"a");
    }

    #[test]
    fn permanent_deletion_blocks_protected_roots_and_checks_changes_and_cancel() {
        let f = Fixture::new();
        let folder = f.0.join("selected");
        let first = folder.join("a");
        let second = folder.join("b");
        fs::create_dir(&folder).unwrap();
        fs::write(&first, b"A").unwrap();
        fs::write(&second, b"B").unwrap();
        let request = |path| Request {
            action: Action::Delete { permanent: true },
            paths: vec![path],
            protected: vec![f.0.clone()],
        };
        let plan = prepare(request(f.0.clone()), &|| false, &mut |_| {}).unwrap();
        let report = execute(plan, &|| false, &mut |_| {});
        assert!(matches!(report.items[0].outcome, Outcome::Failed(_)));
        assert!(first.exists());

        let plan = prepare(request(folder.clone()), &|| false, &mut |_| {}).unwrap();
        let added = folder.join("added");
        fs::write(&added, b"new").unwrap();
        let report = execute(plan, &|| false, &mut |_| {});
        assert!(matches!(report.items[0].outcome, Outcome::Failed(_)));
        assert!(first.exists() && second.exists() && added.exists());

        fs::remove_file(&added).unwrap();
        let plan = prepare(request(folder), &|| false, &mut |_| {}).unwrap();
        let report = execute(plan, &|| !first.exists(), &mut |_| {});
        assert!(report.cancelled);
        assert_eq!(report.items[0].outcome, Outcome::Cancelled);
        assert!(!first.exists() && second.exists());
    }
    #[test]
    fn moving_uses_confirmed_destinations_and_protects_registered_roots() {
        let f = Fixture::new();
        fs::create_dir_all(f.0.join("from/sub")).unwrap();
        fs::create_dir(f.0.join("to")).unwrap();
        fs::write(f.0.join("from/sub/keep"), b"original bytes").unwrap();
        let request = Request {
            action: Action::Move {
                destination: f.0.join("to"),
            },
            paths: vec![f.0.join("from")],
            protected: vec![f.0.clone()],
        };
        let plan = prepare(request, &|| false, &mut |_| {}).unwrap();
        let report = execute(plan, &|| false, &mut |_| {});
        assert!(report.items[0].succeeded());
        assert!(!f.0.join("from").exists());
        assert_eq!(
            fs::read(f.0.join("to/from/sub/keep")).unwrap(),
            b"original bytes"
        );
        let plan = prepare(
            Request {
                action: Action::Move {
                    destination: f.0.clone(),
                },
                paths: vec![f.0.join("to/from")],
                protected: vec![f.0.join("to/from")],
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        assert!(plan.items[0].issue.is_some());
        assert!(matches!(
            execute(plan, &|| false, &mut |_| {}).items[0].outcome,
            Outcome::Failed(_)
        ));
    }
    #[test]
    fn junction_substitute_path_excludes_volume_mounts() {
        let mount_buffer = |path: &str| {
            let name: Vec<_> = path.encode_utf16().flat_map(u16::to_le_bytes).collect();
            let mut data = vec![0; 16];
            data[10..12].copy_from_slice(&(name.len() as u16).to_le_bytes());
            data.extend(name);
            data
        };
        assert!(is_directory_junction(&mount_buffer(r"\??\C:\test")));
        assert!(!is_directory_junction(&mount_buffer(
            r"\??\Volume{11111111-1111-1111-1111-111111111111}\"
        )));
    }

    #[test]
    fn copy_coalesces_selection_and_deletion_preserves_a_junction_target() {
        let f = Fixture::new();
        fs::create_dir_all(f.0.join("source/sub")).unwrap();
        fs::create_dir(f.0.join("to")).unwrap();
        fs::write(f.0.join("source/sub/a"), b"12345").unwrap();
        let request = Request {
            action: Action::Copy {
                destination: f.0.join("to"),
            },
            paths: vec![f.0.join("source/sub/a"), f.0.join("source")],
            protected: vec![f.0.clone()],
        };
        let plan = prepare(request.clone(), &|| false, &mut |_| {}).unwrap();
        assert_eq!(plan.items.len(), 1);
        assert!(execute(plan, &|| false, &mut |_| {}).items[0].succeeded());
        assert_eq!(fs::read(f.0.join("to/source/sub/a")).unwrap(), b"12345");
        let link = f.0.join("source/link");
        use std::os::windows::process::CommandExt;
        let status = std::process::Command::new("cmd.exe")
            .raw_arg(format!(
                "/C mklink /J \"{}\" \"{}\"",
                link.display(),
                f.0.join("to").display()
            ))
            .output()
            .unwrap();
        assert!(status.status.success(), "{:?}", status);
        let plan = prepare(request, &|| false, &mut |_| {}).unwrap();
        assert!(plan.items[0].issue.is_some());
        assert!(matches!(
            execute(plan, &|| false, &mut |_| {}).items[0].outcome,
            Outcome::Failed(_)
        ));
        assert_eq!(fs::read(f.0.join("source/sub/a")).unwrap(), b"12345");
        let through_link = prepare(
            Request {
                action: Action::Delete { permanent: true },
                paths: vec![link.join("source/sub/a")],
                protected: vec![f.0.clone()],
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        assert!(through_link.items[0].issue.is_some());
        let deletion = prepare(
            Request {
                action: Action::Delete { permanent: true },
                paths: vec![f.0.join("source")],
                protected: vec![f.0.clone()],
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        let report = execute(deletion, &|| false, &mut |_| {});
        assert_eq!(report.items[0].outcome, Outcome::Completed);
        assert!(!f.0.join("source").exists());
        assert_eq!(fs::read(f.0.join("to/source/sub/a")).unwrap(), b"12345");
        for name in ["..", "CON.txt", "name.", "a/b", "x:y", "LPT¹"] {
            assert!(validate_name(OsStr::new(name)).is_err());
        }
        assert!(prepare(
            Request {
                action: Action::Rename {
                    name: "other".into()
                },
                paths: vec![f.0.clone()],
                protected: vec![f.0.clone()]
            },
            &|| false,
            &mut |_| {}
        )
        .is_err());
    }

    #[test]
    #[ignore = "파일 심볼릭 링크 생성에 Windows 개발자 모드 또는 권한 필요"]
    fn permanent_delete_unlinks_file_and_directory_symlinks_without_following_them() {
        use std::os::windows::fs::{symlink_dir, symlink_file};

        let f = Fixture::new();
        let source = f.0.join("source");
        let outside = f.0.join("outside");
        fs::create_dir(&source).unwrap();
        fs::create_dir(&outside).unwrap();
        let retained = outside.join("keep.txt");
        fs::write(&retained, b"keep").unwrap();
        symlink_file(&retained, source.join("file-link")).unwrap();
        symlink_file(outside.join("missing"), source.join("dangling")).unwrap();
        symlink_dir(&outside, source.join("directory-link")).unwrap();
        let direct = f.0.join("direct");
        symlink_file(&retained, &direct).unwrap();
        let plan = prepare(
            Request {
                action: Action::Delete { permanent: true },
                paths: vec![source.clone(), direct.clone()],
                protected: vec![f.0.clone()],
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        assert_eq!(plan.items[0].tree.len(), 4);
        let report = execute(plan, &|| false, &mut |_| {});
        assert!(report.items.iter().all(ItemResult::succeeded), "{report:?}");
        assert!(!source.exists());
        assert!(fs::symlink_metadata(direct).is_err());
        assert_eq!(fs::read(retained).unwrap(), b"keep");
    }

    #[test]
    #[ignore = "실제 Windows 휴지통과 파일 심볼릭 링크 권한 필요"]
    fn recycle_preserves_symlink_and_the_external_target() {
        use std::os::windows::fs::symlink_file;

        let f = Fixture::new();
        let retained = f.0.join("keep.txt");
        fs::write(&retained, b"keep").unwrap();
        let source = f.0.join("source");
        fs::create_dir(&source).unwrap();
        symlink_file(&retained, source.join("link")).unwrap();
        let direct = f.0.join("direct");
        symlink_file(&retained, &direct).unwrap();
        let dangling = f.0.join("dangling");
        symlink_file(f.0.join("missing"), &dangling).unwrap();
        for path in [source, direct, dangling] {
            let plan = prepare(
                Request {
                    action: Action::Delete { permanent: false },
                    paths: vec![path.clone()],
                    protected: vec![f.0.clone()],
                },
                &|| false,
                &mut |_| {},
            )
            .unwrap();
            let report = execute(plan, &|| false, &mut |_| {});
            let result = &report.items[0];
            assert!(result.succeeded(), "{report:?}");
            let recycled = &result.destination;
            let metadata = fs::symlink_metadata(recycled).unwrap();
            let checked_link = if metadata.is_dir() {
                recycled.join("link")
            } else {
                recycled.clone()
            };
            assert!(fs::symlink_metadata(&checked_link)
                .unwrap()
                .file_type()
                .is_symlink());
            assert!(fs::symlink_metadata(path).is_err());
            assert_eq!(fs::read(&retained).unwrap(), b"keep");
            // 이번 실험으로 휴지통에 옮긴 항목만 정리.
            if metadata.is_dir() {
                fs::remove_dir_all(recycled).unwrap();
            } else {
                fs::remove_file(recycled).unwrap();
            }
        }
    }
    #[test]
    fn cancelled_replacement_keeps_original_and_changed_sources_fail_individually() {
        use std::sync::atomic::AtomicBool;
        let f = Fixture::new();
        fs::create_dir(f.0.join("to")).unwrap();
        let source = f.0.join("large.bin");
        let file = File::create(&source).unwrap();
        file.set_len(16 * 1024 * 1024).unwrap();
        drop(file);
        fs::write(f.0.join("to/large.bin"), b"keep this").unwrap();
        let request = Request {
            action: Action::Copy {
                destination: f.0.join("to"),
            },
            paths: vec![source.clone()],
            protected: vec![f.0.clone()],
        };
        let mut plan = prepare(request.clone(), &|| false, &mut |_| {}).unwrap();
        plan.resolve(0, Collision::Replace).unwrap();
        let stop = AtomicBool::new(false);
        let report = execute(plan, &|| stop.load(Ordering::Relaxed), &mut |p| {
            if p.bytes_done > 0 {
                stop.store(true, Ordering::Relaxed);
            }
        });
        assert!(report.cancelled);
        assert_eq!(fs::read(f.0.join("to/large.bin")).unwrap(), b"keep this");
        assert!(source.exists());
        assert!(!fs::read_dir(f.0.join("to")).unwrap().any(|e| e
            .unwrap()
            .file_name()
            .to_string_lossy()
            .ends_with(".partial")));
        let plan = prepare(request, &|| false, &mut |_| {}).unwrap();
        fs::rename(&source, f.0.join("moved-original")).unwrap();
        fs::write(&source, b"different object").unwrap();
        let report = execute(plan, &|| false, &mut |_| {});
        assert!(matches!(report.items[0].outcome, Outcome::Failed(_)));
        assert_eq!(fs::read(f.0.join("to/large.bin")).unwrap(), b"keep this");
    }
    #[test]
    fn copying_preserves_colliding_files_until_replacement_is_confirmed() {
        let f = Fixture::new();
        fs::create_dir(f.0.join("to")).unwrap();
        fs::write(f.0.join("data.bin"), b"new contents").unwrap();
        fs::write(f.0.join("to/data.bin"), b"old contents").unwrap();
        let request = Request {
            action: Action::Copy {
                destination: f.0.join("to"),
            },
            paths: vec![f.0.join("data.bin")],
            protected: vec![f.0.clone()],
        };
        let plan = prepare(request.clone(), &|| false, &mut |_| {}).unwrap();
        let report = execute(plan, &|| false, &mut |_| {});
        assert_eq!(report.items[0].outcome, Outcome::Skipped);
        assert_eq!(fs::read(f.0.join("to/data.bin")).unwrap(), b"old contents");
        let mut plan = prepare(request.clone(), &|| false, &mut |_| {}).unwrap();
        plan.resolve(0, Collision::KeepBoth).unwrap();
        assert!(execute(plan, &|| false, &mut |_| {}).items[0].succeeded());
        assert_eq!(
            fs::read(f.0.join("to/data (2).bin")).unwrap(),
            b"new contents"
        );
        let mut plan = prepare(request, &|| false, &mut |_| {}).unwrap();
        plan.resolve(0, Collision::Replace).unwrap();
        assert!(execute(plan, &|| false, &mut |_| {}).items[0].succeeded());
        assert_eq!(fs::read(f.0.join("to/data.bin")).unwrap(), b"new contents");
        assert_eq!(fs::read(f.0.join("data.bin")).unwrap(), b"new contents");
    }
    #[test]
    fn new_folder_and_single_rename_keep_the_existing_contents() {
        let f = Fixture::new();
        let plan = prepare(
            Request {
                action: Action::NewFolder {
                    parent: f.0.clone(),
                    name: "정리본".into(),
                },
                paths: vec![],
                protected: vec![f.0.clone()],
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        let report = execute(plan, &|| false, &mut |_| {});
        assert!(report.items[0].succeeded());
        let folder = f.0.join("정리본");
        fs::write(folder.join("keep.bin"), b"original contents").unwrap();
        let plan = prepare(
            Request {
                action: Action::Rename {
                    name: "완료본".into(),
                },
                paths: vec![folder.clone()],
                protected: vec![f.0.clone()],
            },
            &|| false,
            &mut |_| {},
        )
        .unwrap();
        let report = execute(plan, &|| false, &mut |_| {});
        assert!(report.items[0].succeeded());
        assert!(!folder.exists());
        assert_eq!(
            fs::read(f.0.join("완료본/keep.bin")).unwrap(),
            b"original contents"
        );
    }
}
