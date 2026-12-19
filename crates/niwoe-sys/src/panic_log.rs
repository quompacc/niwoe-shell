//! Panic log file in the user's state directory
//! (`$XDG_STATE_HOME/niwoe/` or `~/.local/state/niwoe/`), never in a shared
//! directory such as `/tmp`. Each program passes its own file name
//! (`shell-panic.log`, `polkit-panic.log`).

use std::{
    fs::{DirBuilder, File, OpenOptions},
    io::Write,
    os::unix::fs::{DirBuilderExt, OpenOptionsExt},
    path::{Path, PathBuf},
};

/// `$XDG_STATE_HOME/niwoe`, else `$HOME/.local/state/niwoe`. Relative or
/// empty values are ignored; `None` when neither is usable.
pub fn state_dir(xdg_state_home: Option<&str>, home: Option<&str>) -> Option<PathBuf> {
    let absolute =
        |value: &str| (!value.is_empty() && value.starts_with('/')).then(|| value.to_owned());
    if let Some(base) = xdg_state_home.and_then(absolute) {
        return Some(PathBuf::from(base).join("niwoe"));
    }
    let home = home.and_then(absolute)?;
    Some(PathBuf::from(home).join(".local/state/niwoe"))
}

fn open_log(dir: &Path, file_name: &str) -> Option<File> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(dir)
        .ok()?;
    OpenOptions::new()
        .create(true)
        .append(true)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(dir.join(file_name))
        .ok()
}

/// Opens (creates) `file_name` in the state directory for appending: the
/// directory 0700, the file 0600, never through a symlink, close-on-exec.
/// `None` without a usable state directory.
pub fn open_private(file_name: &str) -> Option<File> {
    let dir = state_dir(
        std::env::var("XDG_STATE_HOME").ok().as_deref(),
        std::env::var("HOME").ok().as_deref(),
    )?;
    open_log(&dir, file_name)
}

/// Appends `line` to the panic log `file_name` in the state directory;
/// silently does nothing without a usable state directory (stderr still gets
/// the panic).
pub fn append(file_name: &str, line: &str) {
    if let Some(mut file) = open_private(file_name) {
        let _ = file.write_all(line.as_bytes());
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, MetadataExt};

    const FILE_NAME: &str = "test-panic.log";

    #[test]
    fn resolves_state_dir() {
        assert_eq!(
            state_dir(Some("/s"), Some("/h")),
            Some(PathBuf::from("/s/niwoe"))
        );
        assert_eq!(
            state_dir(None, Some("/h")),
            Some(PathBuf::from("/h/.local/state/niwoe"))
        );
        assert_eq!(
            state_dir(Some(""), Some("/h")),
            Some(PathBuf::from("/h/.local/state/niwoe"))
        );
        assert_eq!(state_dir(Some("rel"), None), None);
        assert_eq!(state_dir(None, None), None);
    }

    #[test]
    fn creates_private_dir_and_file_and_refuses_symlink() {
        let base = std::env::temp_dir().join(format!("niwoe-panic-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let dir = base.join("niwoe");
        let mut file = open_log(&dir, FILE_NAME).expect("opens");
        file.write_all(b"x").unwrap();
        assert_eq!(std::fs::metadata(&dir).unwrap().mode() & 0o777, 0o700);
        assert_eq!(
            std::fs::metadata(dir.join(FILE_NAME)).unwrap().mode() & 0o777,
            0o600
        );
        std::fs::remove_file(dir.join(FILE_NAME)).unwrap();
        symlink(base.join("target"), dir.join(FILE_NAME)).unwrap();
        assert!(open_log(&dir, FILE_NAME).is_none());
        assert!(!base.join("target").exists());
        let _ = std::fs::remove_dir_all(&base);
    }
}
