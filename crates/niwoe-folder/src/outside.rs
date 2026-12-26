//! Previews that "Vorschau" (`niwoe-preview`) makes: pages of documents, 3D
//! bodies, pictures this crate has no decoder for, a picture out of a film.
//! It reads them in sandboxes of its own and ends after a while.

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{Duration, Instant};

use crate::thumb::{self, Thumb};

/// After this the program is stopped.
const PATIENCE: Duration = Duration::from_secs(12);
const LOOK: Duration = Duration::from_millis(15);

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
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let target = dir.join(format!("niwoe-preview-{}-{n}.png", std::process::id()));
    let mut command = Command::new("niwoe-preview");
    command.arg("--picture").arg(px.to_string());
    command.args([&target, &path]);
    let made = done(command).then(|| thumb::open(&target)).flatten();
    let _ = std::fs::remove_file(&target);
    made.map(|m| m.0)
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
