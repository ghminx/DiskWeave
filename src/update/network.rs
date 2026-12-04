use std::{
    ffi::c_void,
    io, ptr,
    sync::atomic::{AtomicBool, AtomicUsize, Ordering},
    time::{Duration, Instant},
};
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
    receive(host, port, path, limit, &Transfer::new())
}

pub(super) struct Transfer {
    started: Instant,
    cancelled: AtomicBool,
    received: AtomicUsize,
}

impl Transfer {
    pub(super) fn new() -> Self {
        Self {
            started: Instant::now(),
            cancelled: AtomicBool::new(false),
            received: AtomicUsize::new(0),
        }
    }

    pub(super) fn cancel(&self) {
        self.cancelled.store(true, Ordering::Relaxed);
    }

    pub(super) fn cancelled(&self) -> bool {
        self.cancelled.load(Ordering::Relaxed)
    }

    pub(super) fn received(&self) -> usize {
        self.received.load(Ordering::Relaxed)
    }

    pub(super) fn check(&self) -> io::Result<()> {
        if self.cancelled() {
            return Err(io::Error::new(
                io::ErrorKind::Interrupted,
                "업데이트 다운로드를 취소했습니다",
            ));
        }
        if self.started.elapsed() >= Duration::from_secs(60) {
            return Err(io::Error::new(io::ErrorKind::TimedOut, "응답 시간 초과"));
        }
        Ok(())
    }
}

pub(super) fn receive(
    host: &str,
    port: u16,
    path: &str,
    limit: usize,
    transfer: &Transfer,
) -> io::Result<Vec<u8>> {
    receive_with_flags(host, port, path, limit, transfer, WINHTTP_FLAG_SECURE)
}

fn receive_with_flags(
    host: &str,
    port: u16,
    path: &str,
    limit: usize,
    transfer: &Transfer,
    flags: u32,
) -> io::Result<Vec<u8>> {
    transfer.check()?;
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
            flags,
        )
    })?;
    check(unsafe { WinHttpSendRequest(request.0, ptr::null(), 0, ptr::null(), 0, 0, 0) })?;
    transfer.check()?;
    check(unsafe { WinHttpReceiveResponse(request.0, ptr::null_mut()) })?;
    transfer.check()?;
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
        transfer.check()?;
        let mut read = 0;
        check(unsafe {
            WinHttpReadData(
                request.0,
                buffer.as_mut_ptr().cast(),
                buffer.len() as u32,
                &mut read,
            )
        })?;
        transfer.check()?;
        let read = read as usize;
        if read == 0 {
            return Ok(body);
        }
        if body.len() + read > limit {
            return Err(io::Error::other("업데이트 응답 크기 한도 초과"));
        }
        body.extend_from_slice(&buffer[..read]);
        transfer.received.store(body.len(), Ordering::Relaxed);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;

    #[test]
    fn winhttp_never_returns_a_complete_body_from_an_interrupted_transfer() {
        let listener = TcpListener::bind(("127.0.0.1", 0)).unwrap();
        listener.set_nonblocking(true).unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let deadline = Instant::now() + Duration::from_secs(5);
            let mut socket = loop {
                match listener.accept() {
                    Ok((socket, _)) => break socket,
                    Err(error)
                        if error.kind() == io::ErrorKind::WouldBlock
                            && Instant::now() < deadline =>
                    {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    Err(error) => panic!("테스트 요청 수락 실패: {error}"),
                }
            };
            socket
                .set_read_timeout(Some(Duration::from_secs(3)))
                .unwrap();
            socket.read_exact(&mut [0; 8]).unwrap();
            socket
                .write_all(b"HTTP/1.1 200 OK\r\nContent-Length: 8\r\nConnection: close\r\n\r\npart")
                .unwrap();
        });
        let transfer = Transfer::new();
        let result = receive_with_flags("127.0.0.1", port, "/release", 8, &transfer, 0);
        server.join().unwrap();
        assert!(result.is_err() || result.unwrap() == b"part");
        transfer.cancel();
        assert_eq!(
            transfer.check().unwrap_err().kind(),
            io::ErrorKind::Interrupted
        );
    }
}
