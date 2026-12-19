//! A self-pipe that lets a worker thread wake the main loop's `poll`.

use std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::sync::Arc;

pub(crate) struct Wake {
    read: OwnedFd,
    write: Arc<OwnedFd>,
}

/// The writing end, handed to a worker thread.
pub(crate) struct WakeSender(Arc<OwnedFd>);

impl Wake {
    pub(crate) fn new() -> std::io::Result<Self> {
        let mut fds = [0; 2];
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC | libc::O_NONBLOCK) } != 0 {
            return Err(std::io::Error::last_os_error());
        }
        // Safety: pipe2 just returned two fresh descriptors that we own.
        let (read, write) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        Ok(Self {
            read,
            write: Arc::new(write),
        })
    }

    pub(crate) fn fd(&self) -> RawFd {
        self.read.as_raw_fd()
    }

    pub(crate) fn sender(&self) -> WakeSender {
        WakeSender(Arc::clone(&self.write))
    }

    /// Empty the pipe after `poll` reported it readable.
    pub(crate) fn drain(&self) {
        let mut buf = [0u8; 16];
        while unsafe { libc::read(self.fd(), buf.as_mut_ptr().cast(), buf.len()) } > 0 {}
    }
}

impl WakeSender {
    pub(crate) fn notify(&self) {
        let byte = 1u8;
        // A full pipe already wakes the reader, so a failed write is fine.
        let _ = unsafe { libc::write(self.0.as_raw_fd(), (&byte as *const u8).cast(), 1) };
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn notify_makes_the_read_end_readable_until_drained() {
        let wake = Wake::new().unwrap();
        let readable = |wake: &Wake| {
            let mut pfd = libc::pollfd {
                fd: wake.fd(),
                events: libc::POLLIN,
                revents: 0,
            };
            unsafe { libc::poll(&mut pfd, 1, 0) == 1 }
        };
        assert!(!readable(&wake));
        let sender = wake.sender();
        std::thread::spawn(move || sender.notify()).join().unwrap();
        assert!(readable(&wake));
        wake.drain();
        assert!(!readable(&wake));
    }
}
