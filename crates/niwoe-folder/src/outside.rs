//! Previews other programs make: photos of phones (HEIC, AVIF) with
//! heif-dec and a picture out of a film with ffmpeg. They read files of
//! strangers, so they run as processes of their own, for a while at most.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

/// After this a program is stopped.
const PATIENCE: Duration = Duration::from_secs(8);
const LOOK: Duration = Duration::from_millis(15);
/// Where in a film the picture is from (seconds); a short one gives its
/// first.
const INTO: [&str; 2] = ["3", "0"];

pub fn makes(mime: &str) -> bool {
    is_photo(mime) || mime.starts_with("video/")
}

fn is_photo(mime: &str) -> bool {
    matches!(mime, "image/heic" | "image/heif" | "image/avif")
}

/// A PNG of `path` fitting `px`, for `read`; gone afterwards.
pub fn picture<T>(
    path: &Path,
    mime: &str,
    px: u32,
    read: impl Fn(&Path) -> Option<T>,
) -> Option<T> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
    let dir = Some(dir).filter(|d| d.is_absolute())?;
    let path = std::path::absolute(path).ok()?;
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let target = dir.join(format!("niwoe-preview-{}-{n}.png", std::process::id()));
    let mut made = None;
    if is_photo(mime) {
        let mut command = Command::new("heif-dec");
        command.args(["--quiet", "--"]).arg(&path).arg(&target);
        if done(command) {
            made = read(&target);
        }
    } else {
        for at in INTO {
            // Only this file: a film may name others, also on the net.
            let mut source = std::ffi::OsString::from("file:");
            source.push(&path);
            let mut command = Command::new("ffmpeg");
            command
                .args(["-v", "error", "-nostdin", "-protocol_whitelist", "file"])
                .args(["-threads", "2", "-ss", at, "-i"])
                .arg(source)
                .args(["-frames:v", "1", "-an", "-sn", "-vf"])
                .arg(format!(
                    "scale={px}:{px}:force_original_aspect_ratio=decrease"
                ))
                .arg("-y")
                .arg(&target);
            if done(command) {
                made = read(&target);
            }
            if made.is_some() {
                break;
            }
        }
    }
    let _ = std::fs::remove_file(&target);
    made
}

/// Run it to its end, if that comes in time.
fn done(mut command: Command) -> bool {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut child) = command.spawn() else {
        return false;
    };
    let since = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return status.success(),
            Ok(None) if since.elapsed() < PATIENCE => std::thread::sleep(LOOK),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return false;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_that_never_ends_is_stopped() {
        let mut slow = Command::new("sh");
        slow.args(["-c", "exit 3"]);
        assert!(!done(slow));
        assert!(!done(Command::new("gibt-es-nicht")));
        assert!(makes("image/heic") && makes("video/mp4") && !makes("image/png"));
    }
}
