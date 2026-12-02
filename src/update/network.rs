use std::{ffi::c_void, io, ptr, time::Instant};
use windows_sys::Win32::Networking::WinHttp::*;

struct Handle(*mut c_void);

impl Handle {
    fn open(raw: *mut c_void) -> io::Result<Self> {
        if raw.is_null() {
            Err(io::Error::last_os_error())
        } else {
            Ok(Self(raw))
        }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        unsafe { WinHttpCloseHandle(self.0) };
    }
}

fn check(ok: i32) -> io::Result<()> {
    if ok == 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}

pub(super) fn get(host: &str, path: &str, limit: usize) -> io::Result<Vec<u8>> {
    request(host, 443, path, limit)
}

pub(super) fn request(host: &str, port: u16, path: &str, limit: usize) -> io::Result<Vec<u8>> {
    let agent = super::wide("DiskWeave update checker");
    let host = super::wide(host);
    let path = super::wide(path);
    let session = Handle::open(unsafe {
        WinHttpOpen(
            agent.as_ptr(),
            WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY,
            ptr::null(),
            ptr::null(),
            0,
        )
    })?;
    check(unsafe { WinHttpSetTimeouts(session.0, 4000, 4000, 8000, 8000) })?;
    let server = Handle::open(unsafe { WinHttpConnect(session.0, host.as_ptr(), port, 0) })?;
    let request = Handle::open(unsafe {
        WinHttpOpenRequest(
            server.0,
            ptr::null(),
            path.as_ptr(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            WINHTTP_FLAG_SECURE,
        )
    })?;
    let started = Instant::now();
    check(unsafe { WinHttpSendRequest(request.0, ptr::null(), 0, ptr::null(), 0, 0, 0) })?;
    check(unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) })?;
    let mut status = 0u32;
    let mut size = size_of::<u32>() as u32;
    check(unsafe {
        WinHttpQueryHeaders(
            request.0,
            WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER,
            ptr::null(),
            (&mut status as *mut u32).cast(),
            &mut size,
            ptr::null_mut(),
        )
    })?;
    if status != 200 {
        return Err(io::Error::other(format!("GitHub HTTP {status}")));
    }
    let mut body = Vec::new();
    let mut buffer = [0u8; 32 * 1024];
    loop {
        if started.elapsed() > std::time::Duration::from_secs(60) {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "응답 시간 초과"));
        }
        let mut read = 0;
        check(unsafe {
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            )
        })?;
        let read = read as usize;
        if read == 0 {
            return Ok(body);
        }
        if body.len() + read > limit {
            return Err(io::Error::other("업데이트 응답 크기 한도 초과"));
        }
        body.extend_from_slice(&buffer[..read]);
    }
}
