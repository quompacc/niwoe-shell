//! One running instance per lock file: an exclusive `flock` on a private
//! file. The kernel releases it when the holder dies, so a crashed program
//! never blocks its successor; the file itself is never removed (another
//! process may already hold the same inode).

use std::{
    fs::{File, OpenOptions},
    io,
    os::{fd::AsRawFd, unix::fs::OpenOptionsExt},
    path::Path,
};

/// Take the lock on `path` (created 0600, never through a symlink,
/// close-on-exec). `Ok(None)` while another process holds it; the lock
/// lasts as long as the returned file is open (in forked children too).
pub fn try_lock(path: &Path) -> io::Result<Option<File>> {
    let file = OpenOptions::new()
        .read(true)
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(path)?;
    // SAFETY: flock borrows the valid descriptor; File owns its lifetime.
    if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
        return Ok(Some(file));
    }
    let error = io::Error::last_os_error();
    if error.kind() == io::ErrorKind::WouldBlock {
        Ok(None)
    } else {
        Err(error)
    }
}

/// A file name for `program`'s lock in one Wayland session: `WAYLAND_DISPLAY`
/// (default `wayland-0`) is part of it, so a nested or test session runs its
/// own instance. A display given as a path is reduced to safe characters.
pub fn session_lock_name(program: &str, wayland_display: Option<&str>) -> String {
    let display = wayland_display
        .filter(|d| !d.is_empty())
        .unwrap_or("wayland-0");
    let display: String = display
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || "-_.".contains(c) {
                c
            } else {
                '_'
            }
        })
        .collect();
    format!("{program}-{display}.lock")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_one_owner_and_release_allows_restart() {
        let directory = std::env::temp_dir().join(format!(
            "niwoe-single-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        std::fs::create_dir(&directory).unwrap();
        let path = directory.join("x.lock");
        let first = try_lock(&path).unwrap().expect("first owner");
        assert!(try_lock(&path).unwrap().is_none());
        drop(first);
        let next = try_lock(&path).unwrap().expect("owner after restart");
        assert!(try_lock(&path).unwrap().is_none());
        drop(next);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn a_symlink_is_refused() {
        let directory =
            std::env::temp_dir().join(format!("niwoe-single-link-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&directory);
        std::fs::create_dir(&directory).unwrap();
        let link = directory.join("x.lock");
        std::os::unix::fs::symlink(directory.join("target"), &link).unwrap();
        assert!(try_lock(&link).is_err());
        assert!(!directory.join("target").exists());
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn the_session_lock_name_follows_the_wayland_display() {
        assert_eq!(
            session_lock_name("shell", Some("wayland-1")),
            "shell-wayland-1.lock"
        );
        assert_eq!(session_lock_name("shell", None), "shell-wayland-0.lock");
        assert_eq!(session_lock_name("shell", Some("")), "shell-wayland-0.lock");
        assert_eq!(
            session_lock_name("shell", Some("/run/user/1000/w-2")),
            "shell-_run_user_1000_w-2.lock"
        );
    }
}
