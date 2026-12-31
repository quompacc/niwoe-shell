//! The user's own folders for music, pictures and so on
//! (`~/.config/user-dirs.dirs`).

use std::path::{Path, PathBuf};

/// `XDG_<NAME>_DIR="$HOME/Dokumente"` from the text of `user-dirs.dirs`.
pub fn user_dir(text: &str, key: &str, home: &Path) -> Option<PathBuf> {
    let line = text
        .lines()
        .map(str::trim)
        .find(|line| line.strip_prefix(key).is_some_and(|r| r.starts_with('=')))?;
    let value = line.split_once('=')?.1.trim().trim_matches('"');
    if let Some(rest) = value.strip_prefix("$HOME") {
        let rest = rest.trim_start_matches('/');
        return Some(if rest.is_empty() {
            home.to_path_buf()
        } else {
            home.join(rest)
        });
    }
    value.starts_with('/').then(|| PathBuf::from(value))
}

/// The user's folder for `key`, as the file says; else `fallback` in the
/// home folder.
pub fn folder(key: &str, fallback: &str) -> PathBuf {
    let config = crate::XdgDirs::from_env().config_home;
    let text = std::fs::read_to_string(config.join("user-dirs.dirs")).unwrap_or_default();
    let home = std::env::var_os("HOME")
        .map(PathBuf::from)
        .unwrap_or_default();
    user_dir(&text, key, &home).unwrap_or_else(|| home.join(fallback))
}
