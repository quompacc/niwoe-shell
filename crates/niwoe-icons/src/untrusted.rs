//! Guards for icon names and files that may come from untrusted D-Bus clients
//! (tray `IconName` / `IconThemePath`): no path escapes, no devices or FIFOs,
//! bounded file size and bounded decoded dimensions.

use std::{
    fs::{File, OpenOptions},
    io::Read,
    os::unix::fs::OpenOptionsExt,
    path::Path,
};

/// Largest icon file (PNG or SVG) we read from disk.
pub(crate) const MAX_ICON_FILE_BYTES: u64 = 2 * 1024 * 1024;
/// Largest decoded PNG edge in pixels.
pub(crate) const MAX_ICON_DIMENSION: u32 = 1024;

/// A theme icon name must be a plain name: no NUL and no `..` component.
/// Names with `/` are tolerated only as long as no component is `..`.
pub(crate) fn is_safe_icon_name(name: &str) -> bool {
    !name.is_empty() && !name.contains('\0') && !name.split('/').any(|component| component == "..")
}

/// Reads a regular file of at most `max_bytes`. The file is opened
/// non-blocking (so a FIFO cannot stall the event loop), the type is checked
/// on the opened handle (so there is no check/use race), and the read itself
/// is bounded. Returns `None` for anything else.
pub(crate) fn read_regular_file_bounded(path: &Path, max_bytes: u64) -> Option<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
        .ok()?;
    read_bounded(file, max_bytes)
}

fn read_bounded(file: File, max_bytes: u64) -> Option<Vec<u8>> {
    let meta = file.metadata().ok()?;
    if !meta.file_type().is_file() || meta.len() > max_bytes {
        return None;
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    file.take(max_bytes + 1).read_to_end(&mut data).ok()?;
    if data.len() as u64 > max_bytes {
        return None;
    }
    Some(data)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{fs, os::unix::fs::symlink};

    fn temp_dir(tag: &str) -> std::path::PathBuf {
        let dir =
            std::env::temp_dir().join(format!("niwoe-untrusted-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn rejects_traversal_and_nul() {
        assert!(is_safe_icon_name("firefox"));
        assert!(is_safe_icon_name("apps/firefox"));
        assert!(is_safe_icon_name("a..b"));
        assert!(!is_safe_icon_name(""));
        assert!(!is_safe_icon_name("../../x"));
        assert!(!is_safe_icon_name("a/../b"));
        assert!(!is_safe_icon_name(".."));
        assert!(!is_safe_icon_name("a\0b"));
    }

    #[test]
    fn reads_small_regular_file_and_follows_symlinks() {
        let dir = temp_dir("ok");
        fs::write(dir.join("a.png"), b"hello").unwrap();
        symlink(dir.join("a.png"), dir.join("link.png")).unwrap();
        assert_eq!(
            read_regular_file_bounded(&dir.join("a.png"), 16).unwrap(),
            b"hello"
        );
        assert_eq!(
            read_regular_file_bounded(&dir.join("link.png"), 16).unwrap(),
            b"hello"
        );
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn rejects_oversize_directory_and_device() {
        let dir = temp_dir("bad");
        fs::write(dir.join("big.png"), vec![0u8; 100]).unwrap();
        assert!(read_regular_file_bounded(&dir.join("big.png"), 99).is_none());
        assert!(read_regular_file_bounded(&dir, 1000).is_none());
        assert!(read_regular_file_bounded(Path::new("/dev/zero"), 1000).is_none());
        assert!(read_regular_file_bounded(&dir.join("missing"), 1000).is_none());
        let _ = fs::remove_dir_all(&dir);
    }
}
