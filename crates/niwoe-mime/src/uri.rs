//! `file://` URIs: the dialog answers with them, the GTK bookmarks are
//! written in them. Paths are bytes; everything but the unreserved
//! characters and `/` is percent-encoded.

use std::ffi::OsString;
use std::os::unix::ffi::{OsStrExt, OsStringExt};
use std::path::{Path, PathBuf};

/// The `file://` URI of an absolute path.
pub fn from_path(path: &Path) -> String {
    let mut out = String::from("file://");
    for &b in path.as_os_str().as_bytes() {
        if b.is_ascii_alphanumeric() || b"-._~/".contains(&b) {
            out.push(b as char);
        } else {
            out.push_str(&format!("%{b:02X}"));
        }
    }
    out
}

/// The path of a local `file://` URI (`file:///…` or `file://localhost/…`);
/// `None` for other schemes, hosts or broken escapes.
pub fn to_path(uri: &str) -> Option<PathBuf> {
    let rest = uri.strip_prefix("file://")?;
    let rest = rest.strip_prefix("localhost").unwrap_or(rest);
    if !rest.starts_with('/') {
        return None;
    }
    let bytes = rest.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let hex = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    if out.contains(&0) {
        return None;
    }
    Some(PathBuf::from(OsString::from_vec(out)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip_with_spaces_and_umlauts() {
        let path = Path::new("/home/ed/Urlaub 2026/Dünen #1.jpg");
        let uri = from_path(path);
        assert_eq!(uri, "file:///home/ed/Urlaub%202026/D%C3%BCnen%20%231.jpg");
        assert_eq!(to_path(&uri).as_deref(), Some(path));
    }

    #[test]
    fn only_local_files() {
        assert_eq!(
            to_path("file://localhost/tmp").as_deref(),
            Some(Path::new("/tmp"))
        );
        assert_eq!(to_path("sftp://host/tmp"), None);
        assert_eq!(to_path("file://host/tmp"), None);
        assert_eq!(to_path("file:///a%2"), None);
        assert_eq!(to_path("file:///a%00b"), None);
    }
}
