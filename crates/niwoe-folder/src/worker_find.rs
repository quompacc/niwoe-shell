//! The worker's search by name and its "Zuletzt verwendet": both send
//! entries from many folders as one listing (each entry knows its folder).

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use niwoe_tokens::FileDialog;
use smithay_client_toolkit::reexports::calloop::channel::Sender;

use super::super::filter::Filter;
use super::super::{format, search, trash, uri, xbel, Entry};
use super::{now_secs, Done, State};

/// Hits per chunk.
const CHUNK: usize = 64;
/// Entries looked at, at most, before the search gives up.
const VISIT_LIMIT: usize = 400_000;

/// What a search or the recent list sends with every chunk.
pub(super) struct Out<'a> {
    pub window: u32,
    pub generation: u64,
    pub latest: &'a AtomicU64,
    pub done: &'a Sender<Done>,
}

impl Out<'_> {
    fn stale(&self) -> bool {
        self.latest.load(Ordering::Relaxed) != self.generation
    }

    fn send(&self, entries: Vec<Entry>, last: bool) -> bool {
        self.done
            .send(Done::Listed {
                window: self.window,
                generation: self.generation,
                entries,
                last,
                error: None,
                seen: None,
            })
            .is_ok()
    }
}

impl State {
    /// Names containing `text` below `root`; hidden files and folders only
    /// with `hidden`. Folders on the way are walked breadth first.
    pub(super) fn search(
        &mut self,
        out: &Out<'_>,
        root: &Path,
        text: &str,
        hidden: bool,
        filters: &[Filter],
        home: &Path,
    ) -> bool {
        self.db();
        let query = text.to_lowercase();
        let limit = FileDialog::DEFAULT.search_limit;
        let now = format::local(now_secs());
        let started = std::time::Instant::now();
        let mut queue = std::collections::VecDeque::from([root.to_path_buf()]);
        let (mut found, mut visited) = (0, 0);
        let mut chunk = Vec::with_capacity(CHUNK);
        while let Some(dir) = queue.pop_front() {
            let Ok(entries) = std::fs::read_dir(&dir) else {
                continue;
            };
            let from: Arc<Path> = Arc::from(dir.as_path());
            let place: Box<str> = search::place(&dir, home).into_boxed_str();
            for entry in entries.flatten() {
                visited += 1;
                if out.stale() {
                    return true;
                }
                let name = entry.file_name();
                let text = name.to_string_lossy();
                if !hidden && text.starts_with('.') {
                    continue;
                }
                // Links to folders are not followed (no loops).
                if entry.file_type().is_ok_and(|t| t.is_dir()) {
                    queue.push_back(dir.join(&name));
                }
                let Some(hit) = search::find(&text, &query) else {
                    continue;
                };
                let Some(mut e) = self.entry(&dir, &name, false, now, filters) else {
                    continue;
                };
                e.from = Some(Arc::clone(&from));
                e.place = place.clone();
                e.hit = Some(hit);
                chunk.push(e);
                found += 1;
                if chunk.len() == CHUNK && !out.send(std::mem::take(&mut chunk), false) {
                    return false;
                }
                if found >= limit {
                    log_done(found, visited, started);
                    return out.send(chunk, true);
                }
            }
            if visited >= VISIT_LIMIT {
                break;
            }
        }
        log_done(found, visited, started);
        out.send(chunk, true)
    }

    /// The files of `recently-used.xbel` that still exist, newest first.
    pub(super) fn recent(&mut self, out: &Out<'_>, filters: &[Filter], home: &Path) -> bool {
        self.db();
        let now = format::local(now_secs());
        let text = xbel::file()
            .and_then(|f| std::fs::read_to_string(f).ok())
            .unwrap_or_default();
        let mut entries = Vec::new();
        for item in xbel::parse(&text) {
            if entries.len() >= xbel::SHOWN || out.stale() {
                break;
            }
            let Some(path) = uri::to_path(&item.href) else {
                continue;
            };
            let (Some(dir), Some(name)) = (path.parent(), path.file_name()) else {
                continue;
            };
            if !path.is_file() {
                continue;
            }
            let Some(mut e) = self.entry(dir, name, false, now, filters) else {
                continue;
            };
            e.from = Some(Arc::from(dir));
            e.place = search::place(dir, home).into_boxed_str();
            if let Some(used) = xbel::seconds(&item.stamp) {
                e.used = used;
                // The day of use, not of the last change.
                e.date = format::date(format::local(used), now).into_boxed_str();
            }
            entries.push(e);
        }
        out.send(entries, true)
    }

    /// What was thrown away, by the names it had.
    pub(super) fn trash(&mut self, out: &Out<'_>, home: &Path) -> bool {
        self.db();
        let now = format::local(now_secs());
        let mut entries = Vec::new();
        for thrown in trash::list() {
            if out.stale() {
                return true;
            }
            let (Some(dir), Some(stored)) = (thrown.stored.parent(), thrown.stored.file_name())
            else {
                continue;
            };
            let Some(mut e) = self.entry(dir, stored, false, now, &[]) else {
                continue;
            };
            if let Some(name) = thrown.original.file_name() {
                let name = name.to_string_lossy();
                e.stored = Some(std::mem::replace(&mut e.name, name.as_ref().into()));
                e.key = name.to_lowercase().into_boxed_str();
            }
            e.from = Some(Arc::from(dir));
            if let Some(was) = thrown.original.parent().filter(|p| p.is_absolute()) {
                e.place = search::place(was, home).into_boxed_str();
            }
            e.used = thrown.at;
            if thrown.at > 0 {
                e.date = format::date(format::local(thrown.at), now).into_boxed_str();
            }
            // Here nothing is hidden from who looks for it.
            e.hidden = false;
            entries.push(e);
        }
        out.send(entries, true)
    }
}

fn log_done(found: usize, visited: usize, started: std::time::Instant) {
    let ms = started.elapsed().as_millis() as u64;
    tracing::info!(found, visited, ms, "search done");
}
