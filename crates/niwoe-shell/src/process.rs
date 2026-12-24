//! External-process helpers with a hard timeout.
//!
//! The shell is single-threaded: every synchronous `Command` call on the
//! event loop freezes the whole UI (clock, launcher, popups, OSD) while the
//! tool runs. nmcli, wpctl and mixer normally return in well under 100 ms,
//! but a wedged NetworkManager, D-Bus or PipeWire can hang indefinitely
//! (P2-1, AUDIT_2026-08-19). Every read/write path on the event loop
//! therefore goes through [`output_with_timeout`], which bounds the wait and
//! kills the child when the deadline expires.

use std::{
    io::{self, Read},
    os::fd::{AsRawFd, FromRawFd, OwnedFd},
    process::{Child, Command, Output, Stdio},
    sync::mpsc,
    thread,
    time::{Duration, Instant},
};

/// Most bytes kept from one stream; the rest is read and dropped so the
/// child never blocks on a full pipe.
pub(crate) const MAX_CAPTURED: usize = 1024 * 1024;

/// Run `cmd` and kill it once `timeout` elapses.
///
/// Returns `None` on spawn failure, wait error or timeout — callers treat
/// that exactly like "tool unavailable" (offline state, empty list, no-op
/// write), so a hung backend degrades gracefully instead of stalling the
/// shell. stdout/stderr are drained on reader threads so a chatty child
/// cannot fill the OS pipe buffers and deadlock the wait; each keeps at
/// most [`MAX_CAPTURED`] bytes.
pub(crate) fn output_with_timeout(cmd: &mut Command, timeout: Duration) -> Option<Output> {
    let program = cmd.get_program().to_string_lossy().into_owned();
    cmd.stdout(Stdio::piped());
    cmd.stderr(Stdio::piped());
    let mut child = cmd.spawn().ok()?;

    let stdout = child.stdout.take().map(drain_pipe);
    let stderr = child.stderr.take().map(drain_pipe);

    if !exits_before(&child, Instant::now() + timeout) {
        // Leave the reader threads owning their pipe ends; killing the
        // child closes the write ends and lets them finish.
        let _ = child.kill();
        let _ = child.wait();
        tracing::warn!("{program} exceeded its {timeout:?} deadline and was killed");
        return None;
    }
    let status = child.wait().ok()?;

    let stdout = stdout
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    let stderr = stderr
        .and_then(|handle| handle.join().ok())
        .unwrap_or_default();
    Some(Output {
        status,
        stdout,
        stderr,
    })
}

/// Run `helper` through `command` (pkexec), which asks for a password.
/// False when the change failed; closing the dialog is no failure.
pub(crate) fn privileged(helper: &str, command: &mut Command, timeout: Duration) -> bool {
    if !std::path::Path::new(helper).exists() {
        tracing::warn!("{helper} is missing");
        return false;
    }
    let output = output_with_timeout(command, timeout);
    let code = output.as_ref().and_then(|output| output.status.code());
    if settled(code) {
        return true;
    }
    let error = output.map(|output| String::from_utf8_lossy(&output.stderr).trim().to_owned());
    tracing::warn!(?code, ?error, "{helper} changed nothing");
    false
}

/// Done, or the person let it be: pkexec ends with 126 or 127 when the
/// password dialog was closed or refused, which that dialog told already.
fn settled(code: Option<i32>) -> bool {
    matches!(code, Some(0 | 126 | 127))
}

/// Block until the child exits or the deadline passes, without reaping
/// it, so a timed-out child can still be killed by its own handle.
fn exits_before(child: &Child, deadline: Instant) -> bool {
    match pidfd_open(child.id()) {
        Some(pidfd) => pidfd_readable_before(&pidfd, deadline),
        None => waitid_before(child.id(), deadline),
    }
}

fn pidfd_open(pid: u32) -> Option<OwnedFd> {
    // SAFETY: pidfd_open takes a pid and flags and returns a new fd or -1.
    let fd = unsafe { libc::syscall(libc::SYS_pidfd_open, pid as libc::pid_t, 0) };
    if fd < 0 {
        return None;
    }
    // SAFETY: the kernel just handed us this descriptor; nothing else owns it.
    Some(unsafe { OwnedFd::from_raw_fd(fd as i32) })
}

/// A pidfd turns readable when its process exits: poll(2) sleeps until
/// then or until the deadline.
fn pidfd_readable_before(pidfd: &OwnedFd, deadline: Instant) -> bool {
    loop {
        let Some(remaining) = deadline.checked_duration_since(Instant::now()) else {
            return false;
        };
        let millis = remaining.as_micros().div_ceil(1000).min(i32::MAX as u128) as i32;
        let mut pollfd = libc::pollfd {
            fd: pidfd.as_raw_fd(),
            events: libc::POLLIN,
            revents: 0,
        };
        // SAFETY: one valid pollfd for the duration of the call.
        match unsafe { libc::poll(&mut pollfd, 1, millis) } {
            n if n > 0 => return true,
            0 => continue,
            _ if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted => continue,
            _ => return false,
        }
    }
}

/// Kernels without pidfd: a helper thread waits with WNOWAIT, which
/// leaves the child unreaped, and the caller waits for it with a timeout.
fn waitid_before(pid: u32, deadline: Instant) -> bool {
    let (tx, rx) = mpsc::channel();
    thread::spawn(move || {
        loop {
            // SAFETY: an all-zero siginfo_t is a valid out-parameter.
            let mut info: libc::siginfo_t = unsafe { std::mem::zeroed() };
            // SAFETY: waitid only writes into `info`.
            let result = unsafe {
                libc::waitid(
                    libc::P_PID,
                    pid as libc::id_t,
                    &mut info,
                    libc::WEXITED | libc::WNOWAIT,
                )
            };
            if result == 0 || io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
                break;
            }
        }
        let _ = tx.send(());
    });
    let remaining = deadline.saturating_duration_since(Instant::now());
    rx.recv_timeout(remaining).is_ok()
}

/// Read a child pipe to EOF on a dedicated thread, keeping at most
/// [`MAX_CAPTURED`] bytes.
fn drain_pipe<R: Read + Send + 'static>(mut pipe: R) -> thread::JoinHandle<Vec<u8>> {
    thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = pipe
            .by_ref()
            .take(MAX_CAPTURED as u64)
            .read_to_end(&mut buf);
        let _ = io::copy(&mut pipe, &mut io::sink());
        buf
    })
}

#[cfg(test)]
#[cfg(unix)]
mod tests {
    use super::{output_with_timeout, settled};
    use std::{process::Command, time::Duration};

    #[test]
    fn a_closed_password_dialog_is_no_failure() {
        assert!([Some(0), Some(126), Some(127)].into_iter().all(settled));
        assert!(!settled(Some(1)) && !settled(None));
    }

    #[test]
    fn fast_command_returns_stdout() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "echo niwoe-ok"]);
        let output = output_with_timeout(&mut cmd, Duration::from_secs(5)).expect("ran");
        assert!(output.status.success());
        assert_eq!(String::from_utf8_lossy(&output.stdout).trim(), "niwoe-ok");
    }

    #[test]
    fn hung_command_is_killed_and_reported_as_none() {
        let start = std::time::Instant::now();
        let mut cmd = Command::new("sleep");
        cmd.arg("30");
        let output = output_with_timeout(&mut cmd, Duration::from_millis(150));
        assert!(output.is_none());
        // Generous upper bound: the point is that we do not wait for `sleep 30`.
        assert!(start.elapsed() < Duration::from_secs(10));
    }

    #[test]
    fn captured_output_is_capped() {
        let mut cmd = Command::new("sh");
        cmd.args(["-c", "head -c 3000000 /dev/zero"]);
        let output = output_with_timeout(&mut cmd, Duration::from_secs(10)).expect("ran");
        assert!(output.status.success());
        assert_eq!(output.stdout.len(), super::MAX_CAPTURED);
    }

    #[test]
    fn finished_command_returns_without_waiting_for_the_deadline() {
        let start = std::time::Instant::now();
        let mut cmd = Command::new("true");
        assert!(output_with_timeout(&mut cmd, Duration::from_secs(30)).is_some());
        assert!(start.elapsed() < Duration::from_secs(5));
    }

    #[test]
    fn waitid_fallback_honours_the_deadline_and_sees_the_exit() {
        let mut sleeper = Command::new("sleep").arg("30").spawn().expect("sleep");
        let deadline = std::time::Instant::now() + Duration::from_millis(100);
        assert!(!super::waitid_before(sleeper.id(), deadline));
        sleeper.kill().expect("kill");
        sleeper.wait().expect("reap");

        let mut quick = Command::new("true").spawn().expect("true");
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        assert!(super::waitid_before(quick.id(), deadline));
        assert!(quick.wait().expect("reap").success());
    }

    #[test]
    fn missing_binary_is_none() {
        let mut cmd = Command::new("definitely-not-a-real-binary-xyz");
        assert!(output_with_timeout(&mut cmd, Duration::from_secs(1)).is_none());
    }
}
