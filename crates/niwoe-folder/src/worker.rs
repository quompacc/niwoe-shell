//! The worker thread: reads folders, counts what subfolders hold, finds
//! types and icons, reads the places and the asking app. The window side
//! never waits for the disk; answers come back over a calloop channel.
//!
//! A listing comes in chunks, so a large folder shows its first files at
//! once. A newer listing for the same window makes the older one stop
//! (`latest`).

use niwoe_i18n::t;
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{mpsc, Arc};

use niwoe_icons::IconCache;
use niwoe_mime::{DesktopIndex, MimeDb, XdgDirs};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use tiny_skia::Pixmap;

use super::filter::{self, Filter};
use super::places::{self, Place};
use super::theme::Themes;
use super::{format, Entry};

#[path = "worker_apps.rs"]
mod apps;
#[path = "worker_find.rs"]
mod find;

/// Entries per chunk of a listing.
const CHUNK: usize = 256;
/// Folders with more entries than this are typed by name only, without
/// reading the start of every file.
const SNIFF_LIMIT: usize = 2000;
/// Counting what a subfolder holds stops here.
const COUNT_LIMIT: usize = 10_000;

pub enum Job {
    List {
        window: u32,
        generation: u64,
        latest: Arc<AtomicU64>,
        dir: PathBuf,
        filters: Arc<[Filter]>,
    },
    Icon {
        theme: Arc<str>,
        mime: Arc<str>,
        size: u32,
    },
    Setup {
        window: u32,
        app_id: String,
        theme: Arc<str>,
        size: u32,
    },
    /// Names containing `text` below `root` (board 03).
    Search {
        window: u32,
        generation: u64,
        latest: Arc<AtomicU64>,
        root: PathBuf,
        text: String,
        hidden: bool,
        filters: Arc<[Filter]>,
        home: PathBuf,
    },
    /// "Öffnen mit": what to offer for a type.
    Apps {
        window: u32,
        mime: String,
        sent: Vec<String>,
        theme: Arc<str>,
        size: u32,
    },
    /// "Immer für … verwenden".
    Always { mime: String, id: String },
    /// "Im Store suchen" etc.: a line for the shell.
    Store(niwoe_ctl::Command),
    /// "Installieren" in "Öffnen mit" (a thread of its own).
    Install { window: u32, package: String },
    /// Note chosen or saved files in "Zuletzt verwendet" (as GTK does).
    Used { paths: Vec<PathBuf>, app: String },
    /// Add or take out the bookmark of a folder; all windows get the new
    /// places.
    Bookmark { path: PathBuf },
    /// What was thrown away.
    Trash {
        window: u32,
        generation: u64,
        latest: Arc<AtomicU64>,
        home: PathBuf,
    },
    /// "Zuletzt verwendet".
    Recent {
        window: u32,
        generation: u64,
        latest: Arc<AtomicU64>,
        filters: Arc<[Filter]>,
        home: PathBuf,
    },
}

/// The app that asks: its name and icon from its desktop entry.
pub struct App {
    pub name: String,
    pub icon: Option<Arc<Pixmap>>,
}

pub enum Done {
    Listed {
        window: u32,
        generation: u64,
        entries: Vec<Entry>,
        last: bool,
        error: Option<super::Failure>,
    },
    Counted {
        window: u32,
        generation: u64,
        counts: Vec<(Box<str>, Box<str>)>,
    },
    Icon {
        mime: Arc<str>,
        size: u32,
        image: Option<Arc<Pixmap>>,
    },
    Setup {
        window: u32,
        places: Vec<Place>,
        app: Option<App>,
    },
    /// "Öffnen mit": what to offer.
    Apps {
        window: u32,
        choices: Box<super::choices::Choices>,
    },
    /// An installation from "Öffnen mit" moved on or ended.
    Install {
        window: u32,
        step: super::install::Step,
    },
    /// The places changed (a bookmark): for every window.
    Places { places: Vec<Place> },
    /// From the preview thread.
    Preview {
        window: u32,
        key: u64,
        px: u32,
        preview: super::preview::Preview,
    },
}

pub struct Worker {
    jobs: mpsc::Sender<Job>,
}

impl Worker {
    pub fn spawn(done: Sender<Done>) -> std::io::Result<Worker> {
        let (jobs, rx) = mpsc::channel();
        std::thread::Builder::new()
            .name("files".into())
            .spawn(move || State::default().run(rx, done))?;
        Ok(Worker { jobs })
    }

    pub fn send(&self, job: Job) {
        if self.jobs.send(job).is_err() {
            tracing::warn!("file worker is gone");
        }
    }
}

#[derive(Default)]
struct State {
    dirs: Option<XdgDirs>,
    db: Option<MimeDb>,
    icons: Option<(Arc<str>, IconCache)>,
    kinds: HashMap<String, Arc<str>>,
    mimes: HashMap<String, Arc<str>>,
    themes: Themes,
}

impl State {
    fn run(mut self, rx: mpsc::Receiver<Job>, done: Sender<Done>) {
        while let Ok(job) = rx.recv() {
            let ok = match job {
                Job::List {
                    window,
                    generation,
                    latest,
                    dir,
                    filters,
                } => self.list(window, generation, &latest, &dir, &filters, &done),
                Job::Search {
                    window,
                    generation,
                    latest,
                    root,
                    text,
                    hidden,
                    filters,
                    home,
                } => {
                    let out = find::Out {
                        window,
                        generation,
                        latest: &latest,
                        done: &done,
                    };
                    self.search(&out, &root, &text, hidden, &filters, &home)
                }
                Job::Trash {
                    window,
                    generation,
                    latest,
                    home,
                } => {
                    let out = find::Out {
                        window,
                        generation,
                        latest: &latest,
                        done: &done,
                    };
                    self.trash(&out, &home)
                }
                Job::Recent {
                    window,
                    generation,
                    latest,
                    filters,
                    home,
                } => {
                    let out = find::Out {
                        window,
                        generation,
                        latest: &latest,
                        done: &done,
                    };
                    self.recent(&out, &filters, &home)
                }
                Job::Apps {
                    window,
                    mime,
                    sent,
                    theme,
                    size,
                } => {
                    let choices = Box::new(self.choices(&mime, &sent, &theme, size));
                    done.send(Done::Apps { window, choices }).is_ok()
                }
                Job::Always { mime, id } => {
                    self.always(&mime, &id);
                    true
                }
                Job::Store(command) => {
                    apps::to_store(&command);
                    true
                }
                Job::Install { window, package } => {
                    super::install::start(window, package, done.clone());
                    true
                }
                Job::Used { paths, app } => {
                    self.used(&paths, &app);
                    true
                }
                Job::Bookmark { path } => {
                    let config = self.dirs().config_home.clone();
                    match places::store_bookmark(&config, &path) {
                        Ok(added) => tracing::info!(?path, added, "bookmark"),
                        Err(e) => tracing::warn!("bookmark not stored: {e}"),
                    }
                    let places = self.places();
                    done.send(Done::Places { places }).is_ok()
                }
                Job::Icon { theme, mime, size } => {
                    let image = self.icon(&theme, &mime, size);
                    done.send(Done::Icon { mime, size, image }).is_ok()
                }
                Job::Setup {
                    window,
                    app_id,
                    theme,
                    size,
                } => {
                    let places = self.places();
                    let app = self.app(&app_id, &theme, size);
                    done.send(Done::Setup {
                        window,
                        places,
                        app,
                    })
                    .is_ok()
                }
            };
            if !ok {
                break;
            }
        }
    }

    fn dirs(&mut self) -> &XdgDirs {
        self.dirs.get_or_insert_with(|| {
            // The session's defaults (niwoe-mimeapps.list), as the shell
            // and the programs it starts read them.
            let mut dirs = XdgDirs::from_env().with_desktop("niwoe");
            // D-Bus activation may start us without a locale.
            if dirs.locales.is_empty() {
                let code = niwoe_i18n::current().code();
                dirs.locales = niwoe_app_catalog::locale_keys(code);
            }
            dirs
        })
    }

    fn db(&mut self) -> &MimeDb {
        if self.db.is_none() {
            let db = MimeDb::load(self.dirs());
            self.db = Some(db);
        }
        self.db.get_or_insert_with(MimeDb::default)
    }

    fn list(
        &mut self,
        window: u32,
        generation: u64,
        latest: &AtomicU64,
        dir: &Path,
        filters: &[Filter],
        done: &Sender<Done>,
    ) -> bool {
        let stale = || latest.load(Ordering::Relaxed) != generation;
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

    fn entry(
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
        let db = self.db.as_ref()?;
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
            dir: is_dir,
            size: if is_dir { 0 } else { meta.len() },
            mtime,
            mime,
            kind,
            filters,
        })
    }

    fn interned(&mut self, mime: String) -> Arc<str> {
        if let Some(m) = self.mimes.get(&mime) {
            return Arc::clone(m);
        }
        let m: Arc<str> = Arc::from(mime.as_str());
        self.mimes.insert(mime, Arc::clone(&m));
        m
    }

    /// The type's name in German, once per type.
    fn kind(&mut self, mime: &str) -> Arc<str> {
        if let Some(k) = self.kinds.get(mime) {
            return Arc::clone(k);
        }
        let name = if mime == niwoe_mime::db::DIRECTORY {
            t!("Folder").to_owned()
        } else {
            self.db
                .as_ref()
                .and_then(|db| db.comment(mime))
                .unwrap_or_else(|| mime.to_owned())
        };
        let k: Arc<str> = Arc::from(name);
        self.kinds.insert(mime.to_owned(), Arc::clone(&k));
        k
    }

    fn icons(&mut self, theme: &Arc<str>) -> &mut IconCache {
        if self.icons.as_ref().is_none_or(|(t, _)| t != theme) {
            let cache = IconCache::new_for_theme(theme, "#888888");
            self.icons = Some((Arc::clone(theme), cache));
        }
        &mut self.icons.as_mut().expect("just set").1
    }

    fn icon(&mut self, theme: &Arc<str>, mime: &str, size: u32) -> Option<Arc<Pixmap>> {
        let names = if mime == niwoe_mime::db::DIRECTORY {
            vec!["folder".to_owned()]
        } else {
            self.db().icon_names(mime)
        };
        self.named_icon(theme, &names, size)
    }

    fn named_icon(&mut self, theme: &Arc<str>, names: &[String], size: u32) -> Option<Arc<Pixmap>> {
        let cache = self.icons(theme);
        names.iter().find_map(|name| {
            cache.warm(&[name.as_str()], size);
            cache
                .lookup(name, size)
                .and_then(niwoe_icons::icon_image_to_pixmap)
                .map(Arc::new)
        })
    }

    fn used(&mut self, paths: &[PathBuf], app: &str) {
        let Some(file) = super::xbel::file() else {
            return;
        };
        let db = self.db();
        let items: Vec<_> = paths
            .iter()
            .map(|p| (super::uri::from_path(p), db.type_of_path(p)))
            .collect();
        if let Err(e) = super::xbel::note(&file, &items, app) {
            tracing::warn!("recently used not noted: {e}");
        }
    }

    fn read_themes(&mut self) {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let file = self.dirs().config_home.join("user-dirs.dirs");
        let text = std::fs::read_to_string(file).unwrap_or_default();
        self.themes = Themes::new(&home.unwrap_or_default(), &text);
    }

    fn places(&mut self) -> Vec<Place> {
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_default();
        let config = self.dirs().config_home.clone();
        let user = std::env::var("USER")
            .or_else(|_| std::env::var("LOGNAME"))
            .unwrap_or_default();
        let mountinfo = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
        let mut places = places::read(&home, &config, &user, &mountinfo);
        let gvfs = std::env::var_os("XDG_RUNTIME_DIR").map(|dir| PathBuf::from(dir).join("gvfs"));
        places.extend(super::shares::read(&mountinfo, gvfs.as_deref()));
        places
    }

    fn app(&mut self, app_id: &str, theme: &Arc<str>, size: u32) -> Option<App> {
        if app_id.is_empty() {
            return None;
        }
        let index = DesktopIndex::load(self.dirs());
        let entry = index.get(&format!("{app_id}.desktop"))?;
        let name = entry.name.clone();
        let icon = entry.icon.clone();
        let icon = icon.and_then(|icon| self.named_icon(theme, &[icon], size));
        Some(App { name, icon })
    }
}

fn now_secs() -> i64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64)
}

/// A reading error, sorted for the dialog.
fn failure(e: &std::io::Error) -> super::Failure {
    match e.kind() {
        std::io::ErrorKind::PermissionDenied => super::Failure::Denied,
        std::io::ErrorKind::NotFound => super::Failure::Gone,
        _ => super::Failure::Other(niwoe_i18n::t!(
            "The folder cannot be read ({error}).",
            error = e
        )),
    }
}
