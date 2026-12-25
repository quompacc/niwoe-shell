//! What a folder's file system holds and whether the user may write
//! there: `statvfs` and `access` through libc.

use std::ffi::CString;
use std::path::Path;

fn c_path(path: &Path) -> Option<CString> {
    CString::new(path.as_os_str().as_encoded_bytes()).ok()
}

/// The size of `path`'s file system and the room left for the user, in
/// bytes.
pub fn space(path: &Path) -> Option<(u64, u64)> {
    let c = c_path(path)?;
    // SAFETY: plain data, written by statvfs.
    let mut st: libc::statvfs = unsafe { std::mem::zeroed() };
    // SAFETY: a valid C string and a valid out pointer.
    if unsafe { libc::statvfs(c.as_ptr(), &mut st) } != 0 {
        return None;
    }
    let size = st.f_blocks.saturating_mul(st.f_frsize);
    let free = st.f_bavail.saturating_mul(st.f_frsize);
    Some((size, free))
}

/// Whether the user may create files in `dir`.
pub fn writable(dir: &Path) -> bool {
    let Some(c) = c_path(dir) else {
        return false;
    };
    // SAFETY: a valid C string.
    unsafe { libc::access(c.as_ptr(), libc::W_OK | libc::X_OK) == 0 }
}

/// Whether the user may change what is at `path`.
pub fn changeable(path: &Path) -> bool {
    let Some(c) = c_path(path) else {
        return false;
    };
    // SAFETY: a valid C string.
    unsafe { libc::access(c.as_ptr(), libc::W_OK) == 0 }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_temp_folder_has_room_and_may_be_written() {
        let dir = std::env::temp_dir();
        let (size, free) = space(&dir).expect("statvfs");
        assert!(size >= free);
        assert!(writable(&dir));
        assert!(!writable(Path::new("/proc/1")));
    }
}
