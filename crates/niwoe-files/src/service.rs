//! "Im Ordner zeigen" of other programs (`org.freedesktop.FileManager1`):
//! the session bus starts `niwoe-files --service`, which opens the windows
//! and leaves again.

use std::path::PathBuf;
use std::process::{Command, Stdio};
use std::sync::Arc;
use std::time::Duration;

use tokio::sync::Notify;

const NAME: &str = "org.freedesktop.FileManager1";
const PATH: &str = "/org/freedesktop/FileManager1";
/// Without a question for this long it goes.
const IDLE: Duration = Duration::from_secs(20);
/// One question opens at most so many windows.
const WINDOWS: usize = 5;

struct Manager {
    asked: Arc<Notify>,
}

#[zbus::interface(name = "org.freedesktop.FileManager1")]
impl Manager {
    fn show_folders(&self, uris: Vec<String>, startup_id: String) {
        self.open(places(&uris, false), &startup_id);
    }

    fn show_items(&self, uris: Vec<String>, startup_id: String) {
        self.open(places(&uris, true), &startup_id);
    }

    fn show_item_properties(&self, uris: Vec<String>, startup_id: String) {
        self.open(places(&uris, true), &startup_id);
    }
}

impl Manager {
    fn open(&self, places: Vec<(PathBuf, bool)>, startup_id: &str) {
        self.asked.notify_one();
        for (place, item) in places {
            let own = std::env::current_exe().unwrap_or_else(|_| "niwoe-files".into());
            let mut command = Command::new(own);
            if item {
                command.arg("--select");
            }
            command.arg(place).stdin(Stdio::null());
            if !startup_id.is_empty() {
                command.env("XDG_ACTIVATION_TOKEN", startup_id);
            }
            match command.spawn() {
                Ok(mut child) => {
                    std::thread::spawn(move || drop(child.wait()));
                }
                Err(e) => tracing::warn!("window: {e}"),
            }
        }
    }
}

/// What to open: each folder once, with its first item to be shown.
fn places(uris: &[String], items: bool) -> Vec<(PathBuf, bool)> {
    let mut seen = Vec::new();
    let paths = uris.iter().filter_map(|u| niwoe_folder::uri::to_path(u));
    let places = paths.filter(|p| p.is_absolute()).filter(|path| {
        let folder = match items {
            true => path.parent().unwrap_or(path).to_owned(),
            false => path.clone(),
        };
        let new = !seen.contains(&folder);
        seen.push(folder);
        new
    });
    places.take(WINDOWS).map(|p| (p, items)).collect()
}

pub fn run() -> Result<(), String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let work = async {
        let asked = Arc::new(Notify::new());
        let manager = Manager {
            asked: Arc::clone(&asked),
        };
        let _bus = zbus::connection::Builder::session()?
            .serve_at(PATH, manager)?
            .name(NAME)?
            .build()
            .await?;
        while tokio::time::timeout(IDLE, asked.notified()).await.is_ok() {}
        zbus::Result::Ok(())
    };
    runtime.block_on(work).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_folder_opens_once_and_only_addresses_of_files_count() {
        let uris = [
            "file:///a/x.txt",
            "file:///a/y.txt",
            "https://b/z",
            "file:///b/z",
        ];
        let uris = uris.map(str::to_owned);
        let items = places(&uris, true);
        assert_eq!(items, [("/a/x.txt".into(), true), ("/b/z".into(), true)]);
        assert_eq!(places(&uris, false).len(), 3);
    }
}
