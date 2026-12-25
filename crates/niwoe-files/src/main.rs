//! niwoe-files – NIWOE's file manager: `niwoe-files [folder or file]`. One
//! process per window, as the user, without any privilege.
//! Docs: `docs/dateimanager.md`.

mod open;
mod settings;
mod ui;

use std::path::{Path, PathBuf};

const LOG_FILE: &str = "files.log";

fn main() {
    init_logging();
    niwoe_sys::panic_log::install("niwoe-files", "files-panic.log");
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    let here = std::env::current_dir().unwrap_or_else(|_| home.clone());
    let (dir, name) = start(std::env::args_os().nth(1).as_deref(), &here, &home);
    if let Err(e) = ui::run(home, dir, name) {
        tracing::error!("{e}");
        eprintln!("niwoe-files: {e}");
        std::process::exit(1);
    }
}

/// Where to begin: the folder given, or the folder of a file given, with
/// its name to put the focus on. Paths and `file://` addresses.
fn start(given: Option<&std::ffi::OsStr>, here: &Path, home: &Path) -> (PathBuf, Option<Box<str>>) {
    let Some(given) = given.filter(|g| !g.is_empty()) else {
        return (home.to_owned(), None);
    };
    let from_uri = given.to_str().and_then(niwoe_folder::uri::to_path);
    let path = from_uri.unwrap_or_else(|| here.join(given));
    if path.is_file() {
        if let (Some(dir), Some(name)) = (path.parent(), path.file_name()) {
            return (dir.to_owned(), Some(name.to_string_lossy().into()));
        }
    }
    (path, None)
}

/// Log to `~/.local/state/niwoe/files.log`.
fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .log_internal_errors(false);
    match niwoe_sys::panic_log::open_private(LOG_FILE) {
        Some(file) => {
            if file
                .metadata()
                .is_ok_and(|m| m.len() > niwoe_sys::stdio::MAX_LOG_LEN)
            {
                let _ = file.set_len(0);
            }
            builder.with_writer(std::sync::Mutex::new(file)).init();
        }
        None => builder
            .with_writer(niwoe_sys::stdio::QuietStdout::default)
            .init(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_starts_at_the_folder_or_the_file_given() {
        let home = Path::new("/");
        let root = std::env::temp_dir().join(format!("niwoe-files-{}", std::process::id()));
        std::fs::create_dir_all(root.join("Mein Ordner")).unwrap();
        std::fs::write(root.join("a.txt"), "x").unwrap();
        let at = |s: &str| start(Some(s.as_ref()), &root, home);
        assert_eq!(start(None, &root, home), (home.into(), None));
        assert_eq!(at("Mein Ordner"), (root.join("Mein Ordner"), None));
        assert_eq!(at("a.txt"), (root.clone(), Some("a.txt".into())));
        let uri = format!("file://{}/Mein%20Ordner", root.display());
        assert_eq!(at(&uri), (root.join("Mein Ordner"), None));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
