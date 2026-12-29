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

/// Installs a panic hook that appends the panic (time, pid, place,
/// message, backtrace) to `file_name` in the state directory, then runs
/// the default hook. `program` names the process in the entry.
pub fn install(program: &'static str, file_name: &'static str) {
    let default_hook = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info| {
        let backtrace = std::backtrace::Backtrace::capture();
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .map(|s| s.to_string())
            .or_else(|| info.payload().downcast_ref::<String>().cloned())
            .unwrap_or_else(|| "<unknown panic>".to_string());
        let loc = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown location>".to_string());
        let pid = std::process::id();
        let line = format!(
            "[{}] {} panic pid={}\n  at: {}\n  msg: {}\n  trace: {:?}\n\n",
            unix_seconds(),
            program,
            pid,
            loc,
            payload,
            backtrace
        );
        append(file_name, &line);
        default_hook(info);
    }));
}

/// [`install`] for a program with secrets: only when and where. The message
/// can quote a text it was about, so neither the file nor stderr gets it.
pub fn install_silent(program: &'static str, file_name: &'static str) {
    std::panic::set_hook(Box::new(move |info| {
        let line = place_only(program, info.location());
        append(file_name, &line);
        eprint!("{line}");
    }));
}

fn place_only(program: &str, at: Option<&std::panic::Location<'_>>) -> String {
    let at = at.map_or_else(|| "<unknown location>".to_owned(), ToString::to_string);
    let pid = std::process::id();
    format!("[{}] {program} panic pid={pid} at {at}\n", unix_seconds())
}

fn unix_seconds() -> u64 {
    use std::time::{SystemTime, UNIX_EPOCH};
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{symlink, MetadataExt};

    const FILE_NAME: &str = "test-panic.log";

    #[test]
    fn the_silent_log_names_the_place_alone() {
        let line = place_only("x", Some(std::panic::Location::caller()));
        assert!(line.contains("panic_log.rs:") && line.ends_with('\n'));
    }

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
