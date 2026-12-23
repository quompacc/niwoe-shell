//! One run of flatpak on a terminal of its own: only there it tells how
//! far it is. One at a time; it can be cancelled, and what was loaded by
//! then is used by the next try.

use crate::updates::update;
use niwoe_catalog::flatpak::Progress;
use std::fs::File;
use std::io::Read;
use std::os::fd::{FromRawFd, OwnedFd};
use std::process::{Child, Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;

static CHILD: Mutex<Option<Child>> = Mutex::new(None);
static CANCELLED: AtomicBool = AtomicBool::new(false);

pub(super) fn cancel() {
    CANCELLED.store(true, Ordering::Release);
    if let Ok(mut child) = CHILD.lock() {
        if let Some(child) = child.as_mut() {
            // SAFETY: the child is not reaped while the lock holds it, so
            // the pid is still its own.
            unsafe { libc::kill(child.id() as libc::pid_t, libc::SIGINT) };
        }
    }
}

/// A pseudo terminal: our end and the program's.
fn terminal() -> std::io::Result<(File, OwnedFd)> {
    let size = libc::winsize {
        ws_row: 24,
        ws_col: 80,
        ws_xpixel: 0,
        ws_ypixel: 0,
    };
    let (mut ours, mut theirs) = (-1, -1);
    // SAFETY: openpty fills the two descriptors; no name, default modes.
    let ok = unsafe {
        libc::openpty(
            &mut ours,
            &mut theirs,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            &size as *const _ as *mut _,
        )
    };
    if ok != 0 {
        return Err(std::io::Error::last_os_error());
    }
    // SAFETY: both were just opened and nothing else owns them. Neither may
    // leak into the programs the shell starts meanwhile.
    unsafe {
        libc::fcntl(ours, libc::F_SETFD, libc::FD_CLOEXEC);
        libc::fcntl(theirs, libc::F_SETFD, libc::FD_CLOEXEC);
        Ok((File::from_raw_fd(ours), OwnedFd::from_raw_fd(theirs)))
    }
}

/// Runs flatpak with `args` to its end; the error is a code for
/// `updates::text::error_message`.
pub(super) fn flatpak(args: &[&str]) -> Result<(), &'static str> {
    CANCELLED.store(false, Ordering::Release);
    let (mut screen, theirs) = terminal().map_err(|e| {
        tracing::warn!("flathub: terminal: {e}");
        "internal"
    })?;
    let mut child = Command::new("flatpak")
        .args(args)
        .env("LC_ALL", "C.UTF-8")
        .env("TERM", "xterm-256color")
        .stdin(Stdio::null())
        .stdout(theirs)
        .stderr(Stdio::piped())
        .spawn()
        .map_err(|_| "no-flatpak")?;
    let errors = child.stderr.take().map(|mut e| {
        std::thread::spawn(move || {
            let mut text = Vec::new();
            let _ = e.by_ref().take(64 * 1024).read_to_end(&mut text);
            let _ = std::io::copy(&mut e, &mut std::io::sink());
            String::from_utf8_lossy(&text).into_owned()
        })
    });
    if let Ok(mut slot) = CHILD.lock() {
        *slot = Some(child);
    }
    let mut progress = Progress::default();
    let mut buffer = [0; 4096];
    // The read fails once the program closed its end.
    while let Ok(n @ 1..) = screen.read(&mut buffer) {
        if let Some(fraction) = progress.feed(&String::from_utf8_lossy(&buffer[..n])) {
            update(|v| {
                if let Some(running) = v.running.as_mut() {
                    running.fraction = fraction;
                }
            });
        }
    }
    let child = CHILD.lock().ok().and_then(|mut slot| slot.take());
    let done = child
        .and_then(|mut c| c.wait().ok())
        .is_some_and(|s| s.success());
    let errors = errors.and_then(|e| e.join().ok()).unwrap_or_default();
    if done {
        return Ok(());
    }
    tracing::info!("flatpak {args:?}: {}", errors.trim());
    update(|v| {
        for line in errors.lines().filter(|l| !l.trim().is_empty()).take(50) {
            v.push_log(niwoe_catalog::extra::clean(line, 300));
        }
    });
    if CANCELLED.load(Ordering::Acquire) {
        return Err("cancelled");
    }
    Err(code(&errors))
}

/// What went wrong, from flatpak's words.
fn code(errors: &str) -> &'static str {
    let text = errors.to_lowercase();
    let has = |words: &[&str]| words.iter().any(|w| text.contains(w));
    if has(&["no space", "not enough disk", "free space"]) {
        "disk-full"
    } else if has(&["gpg", "signature"]) {
        "signature"
    } else if has(&[
        "resolve host",
        "connect to",
        "timed out",
        "timeout",
        "network",
        "unreachable",
        "while fetching",
    ]) {
        "network"
    } else if has(&["nothing matches", "no remote refs", "not found in remote"]) {
        "not-found"
    } else {
        "flathub-failed"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn errors_get_their_code() {
        let net = "error: Unable to load summary from remote flathub: While fetching https://dl.flathub.org/repo/summary.idx: [6] Could not resolve host";
        assert_eq!(code(net), "network");
        assert_eq!(
            code("error: Not enough disk space to complete this operation"),
            "disk-full"
        );
        assert_eq!(
            code("GPG verification enabled, but no signatures found"),
            "signature"
        );
        assert_eq!(code("error: something"), "flathub-failed");
    }

    #[test]
    fn a_program_on_the_terminal_sees_one() {
        use std::os::fd::AsRawFd;
        let (mut screen, theirs) = terminal().unwrap();
        // SAFETY: only asks about a descriptor we hold.
        assert_eq!(unsafe { libc::isatty(theirs.as_raw_fd()) }, 1);
        let mut child = Command::new("echo")
            .arg("da")
            .stdout(theirs)
            .spawn()
            .unwrap();
        let mut text = [0; 16];
        let n = screen.read(&mut text).unwrap();
        assert!(text[..n].starts_with(b"da"));
        child.wait().unwrap();
    }
}
