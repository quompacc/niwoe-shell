//! The worker reads a folder.

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;

use smithay_client_toolkit::reexports::calloop::channel::Sender;

use super::super::filter::{self, Filter};
use super::super::{format, Entry, Failure, More};
use super::{now_secs, Done, State};

/// Entries per chunk of a listing.
const CHUNK: usize = 256;
/// Folders with more entries than this are typed by name only, without
/// reading the start of every file.
const SNIFF_LIMIT: usize = 2000;
/// Counting what a subfolder holds stops here.
const COUNT_LIMIT: usize = 10_000;

/// When the folder `dir` itself changed last: seconds and nanoseconds.
pub fn stamp(dir: &Path) -> Option<(i64, i64)> {
    use std::os::unix::fs::MetadataExt;
    let meta = std::fs::metadata(dir).ok()?;
    Some((meta.mtime(), meta.mtime_nsec()))
}

impl State {
    pub(super) fn list(
        &mut self,
        window: u32,
        generation: u64,
        latest: &AtomicU64,
        dir: &Path,
        filters: &[Filter],
        done: &Sender<Done>,
    ) -> bool {
        let stale = || latest.load(Ordering::Relaxed) != generation;
        // What comes while it is read is seen by who follows it later.
        let seen = stamp(dir);
        let names: Vec<std::ffi::OsString> = match std::fs::read_dir(dir) {
            Ok(entries) => entries.flatten().map(|e| e.file_name()).collect(),
            Err(e) => {
                return done
                    .send(Done::Listed {
                        window,
                        generation,
                        entries: Vec::new(),
                        last: true,
                        error: Some(failure(&e)),
                        seen: None,
                    })
                    .is_ok();
            }
        };
        self.db();
        self.read_themes();
        let sniff = names.len() <= SNIFF_LIMIT;
        let now = format::local(now_secs());
        let mut chunk = Vec::with_capacity(CHUNK.min(names.len()));
        let mut subdirs = Vec::new();
        for (i, name) in names.iter().enumerate() {
            if stale() {
                return true;
            }
            let Some(entry) = self.entry(dir, name, sniff, now, filters) else {
                continue;
            };
            if entry.dir {
                subdirs.push(name.clone());
            }
            chunk.push(entry);
            if chunk.len() == CHUNK && i + 1 < names.len() {
                let entries = std::mem::replace(&mut chunk, Vec::with_capacity(CHUNK));
                let sent = done.send(Done::Listed {
                    window,
                    generation,
                    entries,
                    last: false,
                    error: None,
                    seen: None,
                });
                if sent.is_err() {
                    return false;
                }
            }
        }
        let sent = done.send(Done::Listed {
            window,
            generation,
            entries: chunk,
            last: true,
            error: None,
            seen,
        });
        if sent.is_err() {
            return false;
        }
        let mut counts = Vec::with_capacity(subdirs.len());
        for name in subdirs {
            if stale() {
                return true;
            }
            let n = std::fs::read_dir(dir.join(&name))
                .map(|entries| {
                    // Hidden ones do not count, as in the list.
                    entries
                        .flatten()
                        .filter(|e| !e.file_name().as_encoded_bytes().starts_with(b"."))
                        .take(COUNT_LIMIT)
                        .count() as u32
                })
                .ok();
            if let Some(n) = n {
                counts.push((
                    name.to_string_lossy().into_owned().into_boxed_str(),
                    format::count(n).into_boxed_str(),
                ));
            }
        }
        done.send(Done::Counted {
            window,
            generation,
            counts,
        })
        .is_ok()
    }

    fn more(&mut self, meta: &std::fs::Metadata, now: Option<format::Local>) -> More {
        use std::os::unix::fs::MetadataExt;
        let made = meta.created().ok();
        let made = made.and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok());
        let made = made.map_or(0, |d| d.as_secs() as i64);
        let created = match made {
            0 => Box::from(""),
            _ => format::date(format::local(made), now).into_boxed_str(),
        };
        let uid = meta.uid();
        let owner = self.owners.entry(uid).or_insert_with(|| {
            let known = niwoe_sys::account::Account::of(uid);
            known.map_or_else(|| uid.to_string(), |a| a.name).into()
        });
        More {
            made,
            created,
            owner: Arc::clone(owner),
            rights: format::rights(meta.mode()).into_boxed_str(),
        }
    }

    pub(super) fn entry(
        &mut self,
        dir: &Path,
        name: &std::ffi::OsStr,
        sniff: bool,
        now: Option<format::Local>,
        filters: &[Filter],
    ) -> Option<Entry> {
        let path = dir.join(name);
        // Follow links; a broken link is shown as a file of size 0.
        let meta = std::fs::metadata(&path)
            .or_else(|_| std::fs::symlink_metadata(&path))
            .ok()?;
        let text = name.to_string_lossy();
        let is_dir = meta.is_dir();
        let db = self.db.get()?;
        let mime = if is_dir {
            niwoe_mime::db::DIRECTORY.to_owned()
        } else if let Some(m) = db.type_of_name(&text) {
            m.to_owned()
        } else if sniff {
            db.type_of_path(&path)
        } else {
            db.type_of(&text, &[]).to_owned()
        };
        let filters = if is_dir {
            u64::MAX
        } else {
            filter::mask(filters, &text, &mime, db)
        };
        let mtime = std::os::unix::fs::MetadataExt::mtime(&meta);
        let more = self.more(&meta, now);
        let kind = self.kind(&mime);
        let mime = self.interned(mime);
        let theme = is_dir.then(|| self.themes.of(&path)).flatten();
        Some(Entry {
            theme,
            hidden: text.starts_with('.'),
            date: format::date(format::local(mtime), now).into_boxed_str(),
            amount: if is_dir {
                Box::from("")
            } else {
                format::size(meta.len()).into_boxed_str()
            },
            key: text.to_lowercase().into_boxed_str(),
            name: text.into_owned().into_boxed_str(),
            chosen: false,
            from: None,
            place: Box::from(""),
            hit: None,
            used: 0,
            stored: None,
            more,
            dir: is_dir,
            size: if is_dir { 0 } else { meta.len() },
            mtime,
            mime,
            kind,
            filters,
        })
    }
}

/// A reading error, sorted for the dialog.
fn failure(e: &std::io::Error) -> Failure {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => Failure::Denied,
        std::io::ErrorKind::NotFound => Failure::Gone,
        _ => Failure::Other(niwoe_i18n::t!(
            "The folder cannot be read ({error}).",
            error = e
        )),
    }
}
