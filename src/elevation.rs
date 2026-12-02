use std::io;
use std::os::windows::{
    ffi::OsStrExt,
    io::{AsRawHandle, FromRawHandle, OwnedHandle},
};
use std::ptr::null_mut;
use windows_sys::Win32::{
    Foundation::ERROR_CANCELLED,
    Security::{GetTokenInformation, TokenElevation, TOKEN_ELEVATION, TOKEN_QUERY},
    System::{
        Com::{CoInitializeEx, CoUninitialize, COINIT_APARTMENTTHREADED, COINIT_DISABLE_OLE1DDE},
        Threading::{GetCurrentProcess, OpenProcessToken},
    },
    UI::{
        Shell::{ShellExecuteExW, SEE_MASK_FLAG_NO_UI, SEE_MASK_NOASYNC, SHELLEXECUTEINFOW},
        WindowsAndMessaging::SW_SHOWNORMAL,
    },
};

pub const GUI_ARGUMENT: &str = "--gui-elevated";

pub fn request_if_needed(
    enabled: bool,
    elevated: impl FnOnce() -> io::Result<bool>,
    launch: impl FnOnce() -> io::Result<()>,
) -> io::Result<bool> {
    if !enabled || elevated()? {
        return Ok(false);
    }
    match launch() {
        Ok(()) => Ok(true),
        Err(error) if error.raw_os_error() == Some(ERROR_CANCELLED as i32) => Ok(false),
        Err(error) => Err(error),
    }
}

pub fn is_elevated() -> io::Result<bool> {
    let mut token = null_mut();
    if unsafe { OpenProcessToken(GetCurrentProcess(), TOKEN_QUERY, &mut token) } == 0 {
        return Err(io::Error::last_os_error());
    }
    let token = unsafe { OwnedHandle::from_raw_handle(token) };
    let mut state = TOKEN_ELEVATION::default();
    let mut size = 0;
    if unsafe {
        GetTokenInformation(
            token.as_raw_handle(),
            TokenElevation,
            (&mut state as *mut TOKEN_ELEVATION).cast(),
            std::mem::size_of_val(&state) as u32,
            &mut size,
        )
    } == 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(state.TokenIsElevated != 0)
}

pub fn launch_gui() -> io::Result<()> {
    let exe: Vec<u16> = std::env::current_exe()?
        .as_os_str()
        .encode_wide()
        .chain([0])
        .collect();
    let args: Vec<u16> = GUI_ARGUMENT.encode_utf16().chain([0]).collect();
    let verb: Vec<u16> = "runas".encode_utf16().chain([0]).collect();
    let initialized = unsafe {
        CoInitializeEx(
            std::ptr::null(),
            (COINIT_APARTMENTTHREADED | COINIT_DISABLE_OLE1DDE) as u32,
        )
    };
    if initialized < 0 {
        return Err(io::Error::other(format!(
            "Windows 권한 요청 초기화 실패: {initialized:#x}"
        )));
    }
    let mut info = SHELLEXECUTEINFOW {
        cbSize: std::mem::size_of::<SHELLEXECUTEINFOW>() as u32,
        fMask: SEE_MASK_NOASYNC | SEE_MASK_FLAG_NO_UI,
        lpVerb: verb.as_ptr(),
        lpFile: exe.as_ptr(),
        lpParameters: args.as_ptr(),
        nShow: SW_SHOWNORMAL,
        ..Default::default()
    };
    let result = if unsafe { ShellExecuteExW(&mut info) } == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    };
    unsafe { CoUninitialize() };
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn startup_elevation_respects_preferences_and_windows_approval() {
        let no_launch = || panic!("관리자 권한을 요청할 필요 없음");
        assert!(!request_if_needed(false, || panic!("권한 확인 불필요"), no_launch).unwrap());
        assert!(!request_if_needed(true, || Ok(true), no_launch).unwrap());
        assert!(request_if_needed(true, || Ok(false), || Ok(())).unwrap());
        let cancelled = || Err(io::Error::from_raw_os_error(ERROR_CANCELLED as i32));
        assert!(!request_if_needed(true, || Ok(false), cancelled).unwrap());
        let failed = || Err(io::Error::from_raw_os_error(5));
        assert_eq!(
            request_if_needed(true, || Ok(false), failed)
                .unwrap_err()
                .raw_os_error(),
            Some(5)
        );
    }
}
