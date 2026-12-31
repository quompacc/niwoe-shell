//! A drawing (SVG) made by another process of this program (`still.rs`): it
//! has limits on time and memory, and when it breaks nothing else does.

use std::collections::BTreeSet;
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, PoisonError};
use std::time::{Duration, Instant};

use crate::thumb::{self, Thumb};

/// After this the program is stopped.
const PATIENCE: Duration = Duration::from_secs(12);
const LOOK: Duration = Duration::from_millis(15);

/// Device, number and time of a file.
type Known = (u64, u64, i64, i64);
/// Files it could make nothing of: not tried again until they change.
static FAILED: Mutex<BTreeSet<Known>> = Mutex::new(BTreeSet::new());
const REMEMBERED: usize = 4096;

/// A picture of `path` fitting `px`.
pub fn picture(path: &Path, px: u32) -> Option<Thumb> {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let dir = std::env::var_os("XDG_RUNTIME_DIR").map(PathBuf::from)?;
    let dir = Some(dir).filter(|d| d.is_absolute())?;
    let path = std::path::absolute(path).ok()?;
    let file = std::fs::metadata(&path).ok()?;
    let this = (file.dev(), file.ino(), file.mtime(), file.mtime_nsec());
    let failed = || FAILED.lock().unwrap_or_else(PoisonError::into_inner);
    if failed().contains(&this) {
        return None;
    }
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let target = dir.join(format!("niwoe-preview-{}-{n}.png", std::process::id()));
    let mut command = Command::new("niwoe-preview");
    command.arg("--picture").arg(px.to_string());
    command.args([&target, &path]);
    let done = done(command);
    let made = matches!(done, Some(true)).then(|| thumb::open(&target));
    let _ = std::fs::remove_file(&target);
    if done == Some(false) {
        let mut failed = failed();
        if failed.len() >= REMEMBERED {
            failed.clear();
        }
        failed.insert(this);
    }
    made.flatten()
}

/// Run it to its end, if that comes in time. `None`: it did not start.
fn done(mut command: Command) -> Option<bool> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    let Ok(mut child) = command.spawn() else {
        return None;
    };
    let since = Instant::now();
    loop {
        match child.try_wait() {
            Ok(Some(status)) => return Some(status.success()),
            Ok(None) if since.elapsed() < PATIENCE => std::thread::sleep(LOOK),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return Some(false);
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
        assert_eq!(done(slow), Some(false));
        assert_eq!(done(Command::new("gibt-es-nicht")), None);
    }
}
