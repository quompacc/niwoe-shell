//! `niwoe-lock --daemonize` (`-f`): return once the session is locked.
//!
//! swayidle runs the lock before sleep and on logind's Lock signal, and it
//! waits for the command to end (`-w`). So the started process forks: the
//! child goes on to lock (in its own session, under its guard), the parent
//! waits until the lock reports "locked" or "refused" over a pipe and exits
//! with 0 or [`crate::guard::REFUSED`]. A lock that ends without either, or
//! takes longer than [`WAIT`], gives exit code 1; the parent never blocks
//! for longer than that.
//!
//! The child leaves the caller's terminal behind: it ignores SIGHUP, reads
//! stdin from `/dev/null` and sends a terminal stdout/stderr to
//! `$XDG_STATE_HOME/niwoe/lock.log`, so closing the ssh session or window it
//! was started from cannot end the lock. Pipes and files (swayidle's output
//! into the shell's log) are kept.

use std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd};
use std::process::ExitCode;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::Duration;

/// The longest the started process waits for the lock.
const WAIT: Duration = Duration::from_secs(5);

/// Sent by the lock once niri has locked the session.
pub(crate) const LOCKED: u8 = b'L';
/// Sent by the lock when niri refused it (another lock is active).
pub(crate) const REFUSED: u8 = b'R';

/// The lock's end of the pipe; -1 without `--daemonize`.
static READY_FD: AtomicI32 = AtomicI32::new(-1);

/// Whether the arguments ask to return only once the session is locked.
pub(crate) fn wanted(mut args: impl Iterator<Item = String>) -> bool {
    args.any(|arg| arg == "-f" || arg == "--daemonize")
}

/// Fork. In the parent, wait for the lock and return its exit code; in the
/// child return `None` and go on locking. When the fork fails the lock
/// runs in this process, as without `--daemonize`.
pub(crate) fn detach() -> Option<ExitCode> {
    let mut fds = [0; 2];
    if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
        tracing::warn!("no pipe for --daemonize; locking in the foreground");
        return None;
    }
    // Safety: pipe2 just returned two descriptors that we own.
    let (read, write) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
    match unsafe { libc::fork() } {
        -1 => {
            tracing::warn!("fork for --daemonize failed; locking in the foreground");
            None
        }
        0 => {
            drop(read);
            unsafe {
                libc::setsid();
                // No terminal may end the lock: a session left locked
                // without a lock screen cannot be unlocked.
                libc::signal(libc::SIGHUP, libc::SIG_IGN);
            }
            // Started from a terminal that closes later (an ssh session),
            // its stdout/stderr would fail; pipes and files are kept.
            niwoe_sys::stdio::leave_terminal("lock.log");
            // Kept open for the life of the lock: the guard and every lock it
            // starts inherit it, and a restarted lock that writes again to
            // a parent that is gone only gets EPIPE (SIGPIPE is ignored).
            READY_FD.store(
                std::os::unix::io::IntoRawFd::into_raw_fd(write),
                Ordering::Relaxed,
            );
            None
        }
        _ => {
            drop(write);
            Some(ExitCode::from(exit_code(wait_for_byte(&read))))
        }
    }
}

/// Tell a waiting parent how the lock went. Does nothing without one.
pub(crate) fn tell(byte: u8) {
    let fd = READY_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let _ = unsafe { libc::write(fd, (&byte as *const u8).cast(), 1) };
    }
}

/// The first byte from the lock, or `None` when all lock processes ended
/// without one or [`WAIT`] passed.
fn wait_for_byte(read: &OwnedFd) -> Option<u8> {
    let mut pollfd = libc::pollfd {
        fd: read.as_raw_fd(),
        events: libc::POLLIN,
        revents: 0,
    };
    let deadline = std::time::Instant::now() + WAIT;
    loop {
        let left = deadline.saturating_duration_since(std::time::Instant::now());
        if left.is_zero() {
            tracing::warn!("the lock did not report within {} s", WAIT.as_secs());
            return None;
        }
        let ready = unsafe { libc::poll(&mut pollfd, 1, left.as_millis() as i32) };
        if ready < 0 && std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted {
            continue;
        }
        if ready <= 0 {
            continue;
        }
        let mut byte = 0u8;
        let n = unsafe { libc::read(read.as_raw_fd(), (&mut byte as *mut u8).cast(), 1) };
        return (n == 1).then_some(byte);
    }
}

fn exit_code(byte: Option<u8>) -> u8 {
    match byte {
        Some(LOCKED) => 0,
        Some(REFUSED) => crate::guard::REFUSED,
        _ => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_f_or_daemonize_detaches() {
        let args = |list: &[&str]| list.iter().map(|s| s.to_string()).collect::<Vec<_>>();
        assert!(wanted(args(&["-f"]).into_iter()));
        assert!(wanted(args(&["--daemonize"]).into_iter()));
        assert!(!wanted(args(&[]).into_iter()));
        assert!(!wanted(args(&["--foo"]).into_iter()));
    }

    #[test]
    fn locked_is_success_refused_is_two_anything_else_fails() {
        assert_eq!(exit_code(Some(LOCKED)), 0);
        assert_eq!(exit_code(Some(REFUSED)), crate::guard::REFUSED);
        assert_eq!(exit_code(None), 1);
        assert_eq!(exit_code(Some(b'x')), 1);
    }

    #[test]
    fn the_parent_sees_the_byte_or_the_end() {
        let mut fds = [0; 2];
        assert_eq!(unsafe { libc::pipe(fds.as_mut_ptr()) }, 0);
        let (read, write) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        let byte = LOCKED;
        assert_eq!(
            unsafe { libc::write(write.as_raw_fd(), (&byte as *const u8).cast(), 1) },
            1
        );
        assert_eq!(wait_for_byte(&read), Some(LOCKED));
        drop(write);
        assert_eq!(wait_for_byte(&read), None);
    }
}
