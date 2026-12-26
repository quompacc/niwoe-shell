//! Crash-safe file replacement shared by every NIWOE writer.

use std::{
    ffi::OsString,
    fs::{self, File, OpenOptions, Permissions},
    io::{self, Write},
    os::unix::fs::{OpenOptionsExt, PermissionsExt},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

/// Mode for new files that other programs (GTK, Qt, niri, xdg) must read.
pub const MODE_SHARED: u32 = 0o644;
/// Mode for new files that only the user needs.
pub const MODE_PRIVATE: u32 = 0o600;

/// Replace `path` with `bytes` so readers see either the old or the new file,
/// never a half-written one. The data goes to a unique sibling temp file
/// (`create_new`, never an existing file), is fsynced, then renamed over the
/// target and the directory is fsynced. An existing target keeps its
/// permission bits; a new file gets `default_mode`. A symlinked target is
/// followed, so a dotfile manager's link stays a link. Missing parent
/// directories are created.
pub fn write_atomic(path: &Path, bytes: &[u8], default_mode: u32) -> io::Result<()> {
    write_atomic_in_place(&resolve_target(path), bytes, default_mode)
}

/// [`write_atomic`] without following a symlink: a symlinked `path` is
/// replaced by a regular file (niri's generated files, which NIWOE owns).
pub fn write_atomic_in_place(target: &Path, bytes: &[u8], default_mode: u32) -> io::Result<()> {
    let parent = target
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or_else(|| Path::new("."));
    fs::create_dir_all(parent)?;
    let mode = fs::metadata(target)
        .map(|m| m.permissions().mode() & 0o7777)
        .unwrap_or(default_mode);

    let temp = temp_path(target);
    let result = (|| -> io::Result<()> {
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(mode)
            .open(&temp)?;
        // The creation mode is filtered by the umask; set it exactly.
        file.set_permissions(Permissions::from_mode(mode))?;
        file.write_all(bytes)?;
        if let Ok(old) = OpenOptions::new()
            .read(true)
            .custom_flags(libc::O_NONBLOCK)
            .open(target)
        {
            crate::copy::attributes_and_access(&old, &file);
        }
        file.sync_all()?;
        fs::rename(&temp, target)
    })();
    if result.is_err() {
        let _ = fs::remove_file(&temp);
        return result;
    }
    // Best effort: the rename is already visible, durability of the entry is
    // a bonus.
    let _ = File::open(parent).and_then(|dir| dir.sync_all());
    Ok(())
}

fn resolve_target(path: &Path) -> PathBuf {
    match fs::symlink_metadata(path) {
        Ok(meta) if meta.file_type().is_symlink() => {
            fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf())
        }
        _ => path.to_path_buf(),
    }
}

fn temp_path(target: &Path) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or_default();
    let mut name = OsString::from(".");
    name.push(target.file_name().unwrap_or_default());
    name.push(format!(".{}-{nanos}.tmp", std::process::id()));
    target.with_file_name(name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::symlink;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("niwoe-atomic-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&d);
        fs::create_dir_all(&d).unwrap();
        d
    }

    fn leftovers(d: &Path) -> usize {
        fs::read_dir(d)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().ends_with(".tmp"))
            .count()
    }

    #[test]
    fn creates_with_default_mode_and_replaces() {
        let d = dir("new");
        let path = d.join("sub/a.conf");
        write_atomic(&path, b"one", MODE_PRIVATE).unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        write_atomic(&path, b"two", MODE_SHARED).unwrap();
        assert_eq!(fs::read(&path).unwrap(), b"two");
        // existing permissions win over the default
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o600
        );
        assert_eq!(leftovers(&d.join("sub")), 0);
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn keeps_the_tags_of_a_file() {
        let d = dir("tags");
        let path = d.join("a.txt");
        fs::write(&path, "alt").unwrap();
        let name = std::ffi::CString::new(path.to_str().unwrap()).unwrap();
        let key = c"user.xdg.tags";
        // SAFETY: C strings and a buffer of the length given.
        let set = unsafe {
            libc::setxattr(
                name.as_ptr(),
                key.as_ptr(),
                b"wichtig".as_ptr().cast(),
                7,
                0,
            )
        };
        // Not every file system has them.
        if set == 0 {
            write_atomic(&path, b"neu", MODE_SHARED).unwrap();
            let mut got = [0u8; 16];
            // SAFETY: as above.
            let n =
                unsafe { libc::getxattr(name.as_ptr(), key.as_ptr(), got.as_mut_ptr().cast(), 16) };
            assert_eq!(&got[..n.max(0) as usize], b"wichtig");
        }
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn keeps_existing_mode() {
        let d = dir("mode");
        let path = d.join("b.conf");
        fs::write(&path, "old").unwrap();
        fs::set_permissions(&path, Permissions::from_mode(0o640)).unwrap();
        write_atomic(&path, b"new", MODE_PRIVATE).unwrap();
        assert_eq!(
            fs::metadata(&path).unwrap().permissions().mode() & 0o777,
            0o640
        );
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn follows_symlink_and_keeps_it() {
        let d = dir("link");
        let real = d.join("real.conf");
        let link = d.join("link.conf");
        fs::write(&real, "old").unwrap();
        symlink(&real, &link).unwrap();
        write_atomic(&link, b"new", MODE_SHARED).unwrap();
        assert!(fs::symlink_metadata(&link)
            .unwrap()
            .file_type()
            .is_symlink());
        assert_eq!(fs::read(&real).unwrap(), b"new");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn in_place_replaces_a_symlink_instead_of_following_it() {
        let d = dir("inplace");
        let real = d.join("real.kdl");
        let link = d.join("link.kdl");
        fs::write(&real, "old").unwrap();
        symlink(&real, &link).unwrap();
        write_atomic_in_place(&link, b"new", MODE_SHARED).unwrap();
        assert!(fs::symlink_metadata(&link).unwrap().file_type().is_file());
        assert_eq!(fs::read(&link).unwrap(), b"new");
        assert_eq!(fs::read(&real).unwrap(), b"old");
        let _ = fs::remove_dir_all(&d);
    }

    #[test]
    fn failed_write_leaves_old_file_and_no_temp() {
        let d = dir("fail");
        let path = d.join("c.conf");
        fs::write(&path, "old").unwrap();
        // renaming a file over a directory fails
        let blocked = d.join("blocked");
        fs::create_dir(&blocked).unwrap();
        assert!(write_atomic(&blocked, b"x", MODE_SHARED).is_err());
        assert_eq!(fs::read(&path).unwrap(), b"old");
        assert_eq!(leftovers(&d), 0);
        let _ = fs::remove_dir_all(&d);
    }
}
