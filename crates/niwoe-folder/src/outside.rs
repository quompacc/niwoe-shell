//! Previews that "Vorschau" (`niwoe-preview`) makes: pages of documents, 3D
//! bodies, drawings (SVG), pictures this crate has no decoder for, a picture
//! out of a film. It reads them in sandboxes of its own, has limits on time
//! and memory, and when it breaks nothing else does.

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

const OFFICE: &str = "application/vnd.openxmlformats-officedocument.";
const OPEN: &str = "application/vnd.oasis.opendocument.";

/// Whether the type is one of those.
pub fn makes(mime: &str) -> bool {
    mime.starts_with("video/") || is_page(mime) || is_picture(mime)
}

/// Types that are shown as a page of paper, white in the dark, too.
pub fn is_page(mime: &str) -> bool {
    let office = |mime: &str| {
        let own = mime.strip_prefix(OFFICE);
        let own = own
            .is_some_and(|m| m.starts_with("wordprocessingml.") || m.starts_with("spreadsheetml."));
        let open = mime.strip_prefix(OPEN);
        own || open.is_some_and(|m| {
            matches!(
                m,
                "text" | "text-template" | "spreadsheet" | "spreadsheet-template"
            )
        })
    };
    matches!(
        mime,
        "application/pdf"
            | "text/markdown"
            | "text/csv"
            | "text/tab-separated-values"
            | "application/vnd.ms-word.document.macroenabled.12"
            | "application/vnd.ms-excel.sheet.macroenabled.12"
            | "application/vnd.ms-word.document.macroEnabled.12"
            | "application/vnd.ms-excel.sheet.macroEnabled.12"
    ) || office(mime)
}

fn is_picture(mime: &str) -> bool {
    matches!(
        mime,
        "image/heic"
            | "image/heif"
            | "image/avif"
            | "image/gif"
            | "image/bmp"
            | "image/tiff"
            | "image/jxl"
            | "image/svg+xml"
            | "model/stl"
            | "model/obj"
            | "model/3mf"
    )
}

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
    made.flatten().map(|m| m.0)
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

    #[test]
    fn the_types_of_the_preview_are_known() {
        for mime in [
            "image/heic",
            "video/mp4",
            "application/pdf",
            "model/3mf",
            "application/vnd.openxmlformats-officedocument.wordprocessingml.document",
            "application/vnd.oasis.opendocument.spreadsheet",
        ] {
            assert!(makes(mime), "{mime}");
        }
        for mime in [
            "image/png",
            "text/plain",
            "application/vnd.openxmlformats-officedocument.presentationml.presentation",
            "application/zip",
        ] {
            assert!(!makes(mime), "{mime}");
        }
    }
}
