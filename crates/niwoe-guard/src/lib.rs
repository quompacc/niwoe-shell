//! A guard: a small parent process that runs a program's real work in a
//! forked child and decides, when the child ends, whether to start it again.
//!
//! The shell uses it so that a crash does not leave the session without a
//! bar, the lock screen so that a crash does not leave a locked session that
//! nothing can unlock. The guard holds no Wayland connection and sleeps in
//! `waitpid`; it does nothing while the child runs. What counts as a reason
//! to restart is the caller's rule ([`Ended`] → [`Next`]).
//!
//! The child calls [`report`] once it is up (connected, locked); a child that
//! never got that far usually failed for a reason a restart does not fix.

use std::os::unix::io::{AsRawFd, FromRawFd, OwnedFd};
use std::process::ExitCode;
use std::sync::atomic::{AtomicI32, AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// A child that ends sooner than this after its start counts as a quick
/// failure; quick failures are restarted after a growing pause.
pub const QUICK: Duration = Duration::from_secs(5);
const MAX_PAUSE: Duration = Duration::from_secs(5);

/// The child's end of the "up" pipe; -1 in the guard.
static UP_FD: AtomicI32 = AtomicI32::new(-1);
/// Children started so far; a child sees itself counted.
static STARTS: AtomicU32 = AtomicU32::new(0);

/// How a child ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Ended {
    /// Its exit code, when it exited.
    pub code: Option<i32>,
    /// The signal that ended it, when one did.
    pub signal: Option<i32>,
    /// It called [`report`].
    pub reported: bool,
    /// This or an earlier child of the guard called [`report`].
    pub ever_reported: bool,
    /// Children in a row, this one included, that ended within [`QUICK`].
    pub quick_failures: u32,
}

/// What the guard does next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Next {
    Exit(u8),
    Restart,
    /// Start it again after this pause (for a child that keeps failing).
    RestartAfter(Duration),
}

impl Ended {
    /// The child's own exit code, or 1 when a signal ended it.
    pub fn exit_code(&self) -> u8 {
        match self.code {
            Some(code) => code.clamp(0, 255) as u8,
            None => 1,
        }
    }

    /// Ended by a signal that asks a program to stop (not a crash).
    pub fn stopped_on_request(&self) -> bool {
        matches!(
            self.signal,
            Some(libc::SIGTERM) | Some(libc::SIGINT) | Some(libc::SIGHUP)
        )
    }
}

/// Whether this child replaces one that ended: once-per-session work (such
/// as starting autostart programs) is left out then.
pub fn restarted() -> bool {
    STARTS.load(Ordering::Relaxed) > 1
}

/// Called by the child once it is up.
pub fn report() {
    let fd = UP_FD.load(Ordering::Relaxed);
    if fd >= 0 {
        let byte = 1u8;
        let _ = unsafe { libc::write(fd, (&byte as *const u8).cast(), 1) };
    }
}

/// Run `work` in children until `decide` says to stop. Returns the guard's
/// exit code; in a child it never returns. Without a pipe or a fork `work`
/// runs unguarded in this process. Call it before any thread is started.
pub fn run(what: &str, work: fn() -> u8, decide: fn(&Ended) -> Next) -> ExitCode {
    let mut ever_reported = false;
    let mut quick_failures = 0;
    let mut pause = Duration::ZERO;
    loop {
        let mut fds = [0; 2];
        if unsafe { libc::pipe2(fds.as_mut_ptr(), libc::O_CLOEXEC) } != 0 {
            tracing::error!("{what} guard: no pipe, running unguarded");
            return ExitCode::from(work());
        }
        // Safety: pipe2 just returned two descriptors that we own.
        let (read, write) = unsafe { (OwnedFd::from_raw_fd(fds[0]), OwnedFd::from_raw_fd(fds[1])) };
        let started = Instant::now();
        STARTS.fetch_add(1, Ordering::Relaxed);
        match unsafe { libc::fork() } {
            -1 => {
                tracing::error!("{what} guard: fork failed, running unguarded");
                return ExitCode::from(work());
            }
            0 => {
                drop(read);
                UP_FD.store(write.as_raw_fd(), Ordering::Relaxed);
                let code = work();
                // The child must not return into the guard's loop.
                std::process::exit(i32::from(code));
            }
            child => {
                drop(write);
                let (code, signal) = wait(child);
                let mut byte = 0u8;
                let reported =
                    unsafe { libc::read(read.as_raw_fd(), (&mut byte as *mut u8).cast(), 1) } == 1;
                ever_reported |= reported;
                let quick = started.elapsed() < QUICK;
                quick_failures = if quick { quick_failures + 1 } else { 0 };
                let ended = Ended {
                    code,
                    signal,
                    reported,
                    ever_reported,
                    quick_failures,
                };
                match decide(&ended) {
                    Next::Exit(code) => return ExitCode::from(code),
                    Next::Restart => {
                        tracing::warn!(?code, ?signal, "{what} ended; starting it again");
                        pause = if quick {
                            (pause * 2).clamp(Duration::from_millis(200), MAX_PAUSE)
                        } else {
                            Duration::ZERO
                        };
                        std::thread::sleep(pause);
                    }
                    Next::RestartAfter(wait) => {
                        tracing::warn!(?code, ?signal, ?wait, "{what} ended; starting it again");
                        pause = wait;
                        std::thread::sleep(wait);
                    }
                }
            }
        }
    }
}

/// Wait for `child`: its exit code or the signal that ended it.
fn wait(child: libc::pid_t) -> (Option<i32>, Option<i32>) {
    let mut status = 0;
    loop {
        let r = unsafe { libc::waitpid(child, &mut status, 0) };
        if r == child {
            break;
        }
        if r == -1 && std::io::Error::last_os_error().kind() != std::io::ErrorKind::Interrupted {
            return (None, None);
        }
    }
    if libc::WIFEXITED(status) {
        (Some(libc::WEXITSTATUS(status)), None)
    } else if libc::WIFSIGNALED(status) {
        (None, Some(libc::WTERMSIG(status)))
    } else {
        (None, None)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn exit_code_passes_the_childs_code_on() {
        let ended = Ended {
            code: Some(2),
            ..Ended::default()
        };
        assert_eq!(ended.exit_code(), 2);
        let killed = Ended {
            signal: Some(libc::SIGSEGV),
            ..Ended::default()
        };
        assert_eq!(killed.exit_code(), 1);
    }

    #[test]
    fn term_int_and_hup_are_requests_kill_and_segv_are_not() {
        let by = |signal| Ended {
            signal: Some(signal),
            ..Ended::default()
        };
        assert!(by(libc::SIGTERM).stopped_on_request());
        assert!(by(libc::SIGHUP).stopped_on_request());
        assert!(!by(libc::SIGKILL).stopped_on_request());
        assert!(!by(libc::SIGSEGV).stopped_on_request());
    }
}
