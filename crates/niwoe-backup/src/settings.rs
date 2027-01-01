//! What the user chose (`backup.toml` beside config.toml) and what the last
//! runs did (`backup.toml` in the state folder). Two files: a run never
//! writes the user's choices.

use serde::{de::DeserializeOwned, Deserialize, Serialize};
use std::io::Write;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Every {
    Hour,
    #[default]
    Day,
    Week,
    /// Only when asked to.
    Never,
}

/// How many backups stay: the last of each day, week and month.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Keep {
    pub days: u32,
    pub weeks: u32,
    pub months: u32,
}

impl Default for Keep {
    fn default() -> Self {
        Self {
            days: 7,
            weeks: 4,
            months: 6,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Settings {
    /// Off: it stays set up, but nothing runs on its own.
    pub on: bool,
    /// The folder restic keeps its data in.
    pub target: PathBuf,
    #[serde(default)]
    pub every: Every,
    /// Folders left out, besides the caches and the trash.
    #[serde(default)]
    pub exclude: Vec<PathBuf>,
    #[serde(default)]
    pub keep: Keep,
}

impl Settings {
    pub fn new(target: PathBuf) -> Self {
        Self {
            on: true,
            target,
            every: Every::default(),
            exclude: Vec::new(),
            keep: Keep::default(),
        }
    }
}

/// What the last runs did; times in seconds since 1970, 0 for never.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Record {
    /// Set up at; an overdue first backup counts from here.
    pub since: i64,
    pub last_success: i64,
    pub last_try: i64,
    pub last_cleanup: i64,
    /// The last time it was tried whether the backup can be read.
    pub last_test: i64,
    /// It could not: something in the backup is broken.
    pub damaged: bool,
    /// Why the last run failed, as a code; empty after a good one.
    pub failure: String,
    /// Files the last good run could not read.
    pub unread: u64,
    /// The user was told about the missing backups at.
    pub told: i64,
}

/// `None` when there is no such file. One that cannot be read is an error:
/// it must not look like "never set up".
pub fn load<T: DeserializeOwned>(path: &Path) -> Result<Option<T>, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => toml::from_str(&text)
            .map(Some)
            .map_err(|e| format!("{}: {e}", path.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(format!("{}: {e}", path.display())),
    }
}

pub fn save<T: Serialize>(path: &Path, value: &T) -> Result<(), String> {
    let text = toml::to_string(value).map_err(|e| e.to_string())?;
    write_private(path, text.as_bytes()).map_err(|e| format!("{}: {e}", path.display()))
}

/// Replaces `path` in one step with a file only its owner can read.
pub(crate) fn write_private(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".{}.new", std::process::id()));
    let new = path.with_file_name(name);
    let _ = std::fs::remove_file(&new);
    let mut file = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(&new)?;
    let written = file
        .write_all(bytes)
        .and_then(|()| file.sync_all())
        .and_then(|()| std::fs::rename(&new, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&new);
    }
    written
}
