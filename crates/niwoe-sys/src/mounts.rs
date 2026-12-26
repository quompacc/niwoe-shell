//! Reading the mount table.

use std::ffi::OsString;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

/// The file systems that lie on another computer.
const NETWORK: [&str; 7] = [
    "cifs",
    "smb3",
    "nfs",
    "nfs4",
    "sshfs",
    "fuse.sshfs",
    "davfs",
];

pub fn is_network(kind: &str) -> bool {
    NETWORK.contains(&kind)
}

/// A path as the table writes it: space, tab, line end and backslash stand
/// there as `\ooo`.
pub fn unescape(text: &str) -> PathBuf {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        let code = text
            .get(i + 1..i + 4)
            .filter(|_| bytes[i] == b'\\')
            .and_then(|digits| u8::from_str_radix(digits, 8).ok());
        out.push(code.unwrap_or(bytes[i]));
        i += if code.is_some() { 4 } else { 1 };
    }
    PathBuf::from(OsString::from_vec(out))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn escapes_are_undone_and_nothing_else() {
        for (text, path) in [
            ("/mnt/Meine\\040Ablage", "/mnt/Meine Ablage"),
            ("/mnt/a\\134b", "/mnt/a\\b"),
            ("/mnt/ü\\04", "/mnt/ü\\04"),
            ("/mnt/\\999", "/mnt/\\999"),
        ] {
            assert_eq!(unescape(text), PathBuf::from(path));
        }
    }
}
