//! The standard streams of the NIWOE programs.
//!
//! A program can outlive the terminal it was started from (`niwoe-lock -f`
//! from an ssh session, a shell restarted by hand). Writes to a closed
//! terminal then fail with `EIO` or `EPIPE`. Logging must not turn that
//! into a panic (`tracing_subscriber`'s default stdout writer reports a
//! failed write with `eprintln!`, which panics when stderr is gone too):
//! [`QuietStdout`] is the log writer of every program.
//! A detached program also leaves the terminal behind with
//! [`leave_terminal`].

use std::fs::File;
use std::io::{self, Write};
use std::os::fd::{IntoRawFd, RawFd};

/// A detached program's log is emptied at start once it is larger.
pub const MAX_LOG_LEN: u64 = 1024 * 1024;

/// Writes to stdout (where the logs always went) and ignores every error,
/// so a log line to a stream that went away is lost instead of ending the
/// program. Use it as the `tracing_subscriber` writer, with
/// `.with_writer(QuietStdout::default).log_internal_errors(false)`.
#[derive(Debug, Clone, Copy, Default)]
pub struct QuietStdout;

impl Write for QuietStdout {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stdout().write_all(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stdout().flush();
        Ok(())
    }
}

/// What a standard descriptor is connected to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stream {
    /// A terminal: it goes away with the window or the ssh session.
    Terminal,
    /// Not open at all.
    Closed,
    /// A pipe, socket or file: chosen by whoever started the program (the
    /// shell's log, swayidle's stderr); kept.
    Kept,
}

impl Stream {
    pub fn of(fd: RawFd) -> Self {
        // Safety: plain queries on a descriptor number.
        if unsafe { libc::fcntl(fd, libc::F_GETFD) } == -1 {
            Stream::Closed
        } else if unsafe { libc::isatty(fd) } == 1 {
            Stream::Terminal
        } else {
            Stream::Kept
        }
    }

    /// Whether a detached program points this descriptor elsewhere.
    pub fn replace(self) -> bool {
        self != Stream::Kept
    }
}

/// For a program that just left its session (`setsid`): stdin reads from
/// `/dev/null`; stdout and stderr, when they are a terminal or closed, go
/// to `log_name` in the private state directory (see [`crate::panic_log`]),
/// else to `/dev/null`. Pipes and files are kept, so a parent's log still
/// gets the lines. Errors are ignored: the program runs on either way.
pub fn leave_terminal(log_name: &str) {
    // Decided before anything is opened: an open fills the lowest free slot.
    let out = Stream::of(1).replace();
    let err = Stream::of(2).replace();
    if let Ok(null) = File::options().read(true).write(true).open("/dev/null") {
        let null = null.into_raw_fd();
        point(0, null);
        if out || err {
            let target = crate::panic_log::open_private(log_name)
                .map(|file| {
                    cap(&file, MAX_LOG_LEN);
                    file.into_raw_fd()
                })
                .unwrap_or(null);
            if out {
                point(1, target);
            }
            if err {
                point(2, target);
            }
            if target != null {
                release(target);
            }
        }
        release(null);
    }
}

/// Make `fd` refer to what `source` refers to, open across `exec`.
fn point(fd: RawFd, source: RawFd) {
    // Safety: plain syscalls on descriptor numbers.
    unsafe {
        if fd == source {
            let flags = libc::fcntl(fd, libc::F_GETFD);
            if flags >= 0 {
                libc::fcntl(fd, libc::F_SETFD, flags & !libc::FD_CLOEXEC);
            }
        } else {
            libc::dup2(source, fd);
        }
    }
}

/// Close a helper descriptor unless it has become a standard stream.
fn release(fd: RawFd) {
    if fd > 2 {
        // Safety: `fd` came from `into_raw_fd` and is closed only here.
        unsafe { libc::close(fd) };
    }
}

/// Empty `file` when it is longer than `max`; it is opened for appending,
/// so the next line starts it again.
fn cap(file: &File, max: u64) {
    if file.metadata().is_ok_and(|meta| meta.len() > max) {
        let _ = file.set_len(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};

    #[test]
    fn quiet_stdout_never_fails() {
        let mut quiet = QuietStdout;
        assert_eq!(quiet.write(b"").unwrap(), 0);
        assert!(quiet.flush().is_ok());
    }

    #[test]
    fn pipes_are_kept_closed_and_terminal_are_replaced() {
        let mut fds = [0; 2];
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let (read, write) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        assert_eq!(Stream::of(write.as_raw_fd()), Stream::Kept);
        assert!(!Stream::of(read.as_raw_fd()).replace());
        // A high number: a low one goes to the next file of another test.
        let closed = unsafe { libc::fcntl(write.as_raw_fd(), libc::F_DUPFD, 900) };
        assert!(closed >= 900);
        unsafe { libc::close(closed) };
        assert_eq!(Stream::of(closed), Stream::Closed);
        assert!(Stream::Closed.replace());

        let file = File::open("/dev/null").unwrap();
        assert_eq!(Stream::of(file.as_raw_fd()), Stream::Kept);

        // A pseudo-terminal master counts as a terminal, like a pty slave.
        let master = unsafe { libc::posix_openpt(libc::O_RDWR | libc::O_NOCTTY) };
        if master >= 0 {
            let master = unsafe { OwnedFd::from_raw_fd(master) };
            assert_eq!(Stream::of(master.as_raw_fd()), Stream::Terminal);
            assert!(Stream::Terminal.replace());
        }
    }

    #[test]
    fn a_long_log_is_emptied_a_short_one_kept() {
        let path = std::env::temp_dir().join(format!("niwoe-stdio-cap-{}", std::process::id()));
        std::fs::write(&path, b"0123456789").unwrap();
        let file = File::options().append(true).open(&path).unwrap();
        cap(&file, 10);
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 10);
        cap(&file, 9);
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        (&file).write_all(b"x").unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"x");
        std::fs::remove_file(&path).unwrap();
    }
}
