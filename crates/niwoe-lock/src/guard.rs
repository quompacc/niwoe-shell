//! The guard: a small parent process that keeps a lock screen up.
//!
//! The lock itself runs in a forked child. If that child dies after it had
//! locked the session (a crash, a kill, a lost output that tripped a bug),
//! niri keeps the session locked but nothing could unlock it any more. The
//! guard then starts a new child, which takes over the lock, until a child
//! exits with success: the right password was entered.
//!
//! The guard holds no Wayland connection and sleeps in `waitpid`; it does
//! nothing while the lock runs.

use std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd};
use std::process::ExitCode;
use std::sync::atomic::{AtomicI32, Ordering};
use std::time::{Duration, Instant};

/// Exit code of a child whose lock the compositor refused (another lock is
/// active): nothing to guard.
pub(crate) const REFUSED: u8 = 2;

/// A child that died sooner than this after its start is restarted with a
/// growing pause, so a lock that cannot start does not spin.
const QUICK_FAILURE: Duration = Duration::from_secs(5);
const MAX_PAUSE: Duration = Duration::from_secs(5);

/// The child's end of the "locked" pipe; -1 in the guard.
static LOCKED_FD: AtomicI32 = AtomicI32::new(-1);

/// Called by the child once the compositor confirmed the lock.
pub(crate) fn report_locked() {
    let fd = LOCKED_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let byte = 1u8;
        let _ = unsafe { libc::write(fd, (&byte as *const u8).cast(), 1) };
    }
}

/// What the guard does after a child ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Next {
    Exit(u8),
    Restart,
}

/// `status` is the child's exit code, or `None` when a signal killed it.
/// `ever_locked`: some child of this guard had locked the session.
pub(crate) fn after_child(status: Option<i32>, ever_locked: bool) -> Next {
    match status {
        Some(0) => Next::Exit(0),
        Some(code) if code == REFUSED as i32 => Next::Exit(REFUSED),
        _ if ever_locked => Next::Restart,
        Some(code) => Next::Exit(code.clamp(1, 255) as u8),
        None => Next::Exit(1),
    }
}

/// Run `lock` in children until one unlocks. Returns the guard's exit code;
/// in a child it never returns but exits with `lock`'s code.
pub(crate) fn run(lock: fn() -> ExitCode) -> ExitCode {
    let mut ever_locked = false;
    let mut pause = Duration::ZERO;
    loop {
        let mut fds = [0; 2];
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
            tracing::error!("guard: no pipe, running the lock unguarded");
            return lock();
        }
        // Safety: pipe2 just returned two descriptors that we own.
        let (read, write) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        let started = Instant::now();
        match unsafe { libc::fork() } {
            -1 => {
                tracing::error!("guard: fork failed, running the lock unguarded");
                return lock();
            }
            0 => {
                drop(read);
                LOCKED_FD.store(write.as_raw_fd(), Ordering::Relaxed);
                let code = lock();
                // The child must not return into the guard's loop.
                std::process::exit(if code == ExitCode::SUCCESS {
                    0
                } else {
                    exit_code_of(code)
                });
            }
            child => {
                drop(write);
                let status = wait(child);
                let mut byte = 0u8;
                if unsafe { libc::read(read.as_raw_fd(), (&mut byte as *mut u8).cast(), 1) } == 1 {
                    ever_locked = true;
                }
                match after_child(status, ever_locked) {
                    Next::Exit(code) => return ExitCode::from(code),
                    Next::Restart => {
                        tracing::warn!(?status, "lock ended while locked; starting it again");
                        pause = if started.elapsed() < QUICK_FAILURE {
                            (pause * 2).clamp(Duration::from_millis(200), MAX_PAUSE)
                        } else {
                            Duration::ZERO
                        };
                        std::thread::sleep(pause);
                    }
                }
            }
        }
    }
}

/// Wait for `child`; its exit code, or `None` when a signal ended it.
fn wait(child: libc::pid_t) -> Option<i32> {
    let mut status = 0;
    loop {
        let r = unsafe { libc::waitpid(child, &mut status, 0) };
        if r == child {
            break;
        }
        if r == -1 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return None;
        }
    }
    libc::WIFEXITED(status).then(|| libc::WEXITSTATUS(status))
}

/// `ExitCode` hides its value; the lock only uses these three.
fn exit_code_of(code: ExitCode) -> i32 {
    if code == ExitCode::from(REFUSED) {
        REFUSED as i32
    } else {
        1
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unlock_ends_the_guard() {
        assert_eq!(after_child(Some(0), true), Next::Exit(0));
    }

    #[test]
    fn a_crash_after_locking_restarts_the_lock() {
        assert_eq!(after_child(None, true), Next::Restart);
        assert_eq!(after_child(Some(1), true), Next::Restart);
        assert_eq!(after_child(Some(101), true), Next::Restart);
    }

    #[test]
    fn a_failure_before_any_lock_is_passed_on() {
        assert_eq!(after_child(Some(1), false), Next::Exit(1));
        assert_eq!(after_child(None, false), Next::Exit(1));
    }

    #[test]
    fn a_refused_lock_is_not_retried() {
        assert_eq!(after_child(Some(REFUSED as i32), true), Next::Exit(REFUSED));
    }
}
