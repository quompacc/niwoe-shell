//! niwoe-files – NIWOE's file manager: `niwoe-files [folder or file]`. One
//! process per window, as the user, without any privilege.
//! Docs: `docs/dateimanager.md`.

mod net;
mod open;
mod ops;
mod service;
mod settings;
mod ui;

use std::path::{Path, PathBuf};

const LOG_FILE: &str = "files.log";

fn main() {
    init_logging();
    niwoe_sys::panic_log::install("niwoe-files", "files-panic.log");
    let home = std::env::var_os("HOME").map_or_else(|| PathBuf::from("/"), PathBuf::from);
    let here = std::env::current_dir().unwrap_or_else(|_| home.clone());
    let mut args = std::env::args_os().skip(1);
    let first = args.next();
    let run = match first.as_ref().and_then(|a| a.to_str()) {
        Some("--service") => service::run(),
        // Show this in its folder, also when it is a folder itself.
        Some("--select") => {
            let item = args.next().map(PathBuf::from).unwrap_or_default();
            let (dir, name) = match (item.parent(), item.file_name()) {
                (Some(dir), Some(name)) if dir.is_dir() => {
                    (dir.to_owned(), Some(name.to_string_lossy().into()))
                }
                _ => (home.clone(), None),
            };
            ui::run(home, dir, name)
        }
        _ => {
            let (dir, name) = start(first.as_deref(), &here, &home);
            ui::run(home, dir, name)
        }
    };
    if let Err(e) = run {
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
    let address = given.to_str().filter(|g| net::is_list(Path::new(g)));
    if let Some(address) = address {
        return (address.into(), None);
    }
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
