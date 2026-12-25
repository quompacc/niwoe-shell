//! Noting files the dialog handed out as recently used (`niwoe_mime::xbel`
//! reads and edits the list). Written to a new file and renamed over the
//! old.

use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

pub use niwoe_mime::xbel::{add, file, parse, seconds, SHOWN};

/// Note `paths` (URI and type) as used now by the program `app` (its app
/// id; empty for none), in the file at `file`.
pub fn note(file: &Path, paths: &[(String, String)], app: &str) -> std::io::Result<()> {
    let now = now_iso();
    // The app id is no command; the file is opened the usual way.
    let exec = "'xdg-open %u'";
    let app = if app.is_empty() {
        "xdg-desktop-portal-niwoe"
    } else {
        app
    };
    let mut text = match std::fs::read_to_string(file) {
        Ok(text) => Some(text),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
        // Unreadable is not empty: the list is left as it is.
        Err(e) => return Err(e),
    };
    for (href, mime) in paths {
        text = Some(add(text.as_deref(), href, mime, app, exec, &now));
    }
    let Some(text) = text else { return Ok(()) };
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let tmp = file.with_extension("xbel.niwoe-neu");
    // The list tells what the user worked on; only they may read it.
    let _ = std::fs::remove_file(&tmp);
    std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&tmp)?
        .write_all(text.as_bytes())?;
    std::fs::rename(&tmp, file)
}

/// Now in UTC as GTK writes it: `2026-12-21T14:44:50.861423Z`.
fn now_iso() -> String {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let t: libc::time_t = now.as_secs() as libc::time_t;
    // SAFETY: `tm` is plain data that gmtime_r fills.
    let mut tm: libc::tm = unsafe { std::mem::zeroed() };
    // SAFETY: both pointers are valid for the call.
    unsafe { libc::gmtime_r(&t, &mut tm) };
    format!(
        "{:04}-{:02}-{:02}T{:02}:{:02}:{:02}.{:06}Z",
        tm.tm_year + 1900,
        tm.tm_mon + 1,
        tm.tm_mday,
        tm.tm_hour,
        tm.tm_min,
        tm.tm_sec,
        now.subsec_micros()
    )
}

#[cfg(test)]
mod tests {
    #[test]
    fn stamps_are_utc() {
        assert!(super::now_iso().ends_with('Z'));
    }
}
