//! The worker thread: reads folders, counts what subfolders hold, finds
//! types and icons, reads the places and the asking app. The window side
//! never waits for the disk; answers come back over a calloop channel.
//!
//! A listing comes in chunks, so a large folder shows its first files at
//! once. A newer listing for the same window makes the older one stop
//! (`latest`). A folder on a server that is gone holds up its own thread
//! only (`crew.rs`).

use niwoe_i18n::t;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::Duration;

use niwoe_icons::IconCache;
use niwoe_mime::{DesktopIndex, MimeDb, XdgDirs};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use tiny_skia::Pixmap;

use super::crew::{Crew, Rule};
use super::filter::Filter;
use super::places::{self, Place};
use super::theme::Themes;
use super::Entry;

#[path = "worker_apps.rs"]
mod apps;
#[path = "worker_find.rs"]
mod find;
#[path = "worker_list.rs"]
mod list;
pub use list::stamp;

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
        of: Arc<str>,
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
        /// The last of a folder: its [`stamp`] before it was read.
        seen: Option<(i64, i64)>,
    },
    Counted {
        window: u32,
        generation: u64,
        counts: Vec<(Box<str>, Box<str>)>,
    },
    Icon {
        of: Arc<str>,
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

/// Folders are read apart from the rest: each can be one that never answers.
const READING: Rule = Rule {
    name: "folders",
    usual: 1,
    patience: Duration::ZERO,
    most: 16,
    newest_first: false,
};
/// One after the other: icons, places, programs.
const REST: Rule = Rule {
    name: "files",
    usual: 1,
    patience: Duration::MAX,
    most: 1,
    newest_first: false,
};

pub struct Worker {
    reading: Crew<Job>,
    rest: Crew<Job>,
}

impl Worker {
    pub fn spawn(done: Sender<Done>) -> Worker {
        let db: Arc<OnceLock<MimeDb>> = Arc::default();
        let crew = |rule| {
            let db = Arc::clone(&db);
            // A sender cannot be shared by threads, only given to them.
            let done = Mutex::new(done.clone());
            Crew::new(rule, move || {
                let done = done.lock().unwrap_or_else(PoisonError::into_inner).clone();
                let mut state = State {
                    db: Arc::clone(&db),
                    ..State::default()
                };
                Box::new(move |job: Job| {
                    let listing = job.listing();
                    let work = std::panic::AssertUnwindSafe(|| state.work(job, &done));
                    if let Err(panic) = std::panic::catch_unwind(work) {
                        // Who waits for a folder must not wait for ever.
                        if let Some((window, generation)) = listing {
                            let _ = done.send(broken(window, generation));
                        }
                        std::panic::resume_unwind(panic);
                    }
                })
            })
        };
        Worker {
            reading: crew(READING),
            rest: crew(REST),
        }
    }

    pub fn send(&self, job: Job) {
        // Noting used files looks into them.
        if job.listing().is_some() || matches!(job, Job::Used { .. }) {
            self.reading.send(job);
        } else {
            self.rest.send(job);
        }
    }
}

impl Job {
    /// The window and listing it reads for.
    fn listing(&self) -> Option<(u32, u64)> {
        match self {
            Job::List {
                window, generation, ..
            }
            | Job::Search {
                window, generation, ..
            }
            | Job::Trash {
                window, generation, ..
            }
            | Job::Recent {
                window, generation, ..
            } => Some((*window, *generation)),
            _ => None,
        }
    }
}

fn broken(window: u32, generation: u64) -> Done {
    Done::Listed {
        window,
        generation,
        entries: Vec::new(),
        last: true,
        error: Some(super::Failure::Other(
            t!("The folder cannot be read.").into(),
        )),
        seen: None,
    }
}

#[derive(Default)]
struct State {
    dirs: Option<XdgDirs>,
    /// The same for all threads.
    db: Arc<OnceLock<MimeDb>>,
    icons: Option<(Arc<str>, IconCache)>,
    kinds: HashMap<String, Arc<str>>,
    mimes: HashMap<String, Arc<str>>,
    /// Login names by user id.
    owners: HashMap<u32, Arc<str>>,
    themes: Themes,
}

impl State {
    /// Whether anyone still listens.
    fn work(&mut self, job: Job, done: &Sender<Done>) -> bool {
        match job {
            Job::List {
                window,
                generation,
                latest,
                dir,
                filters,
            } => self.list(window, generation, &latest, &dir, &filters, done),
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
                    done,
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
                    done,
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
                    done,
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
            Job::Icon { theme, of, size } => {
                let image = self.icon(&theme, &of, size);
                done.send(Done::Icon { of, size, image }).is_ok()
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
        if self.db.get().is_none() {
            let db = MimeDb::load(self.dirs());
            let _ = self.db.set(db);
        }
        self.db.get_or_init(MimeDb::default)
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
                .get()
                .and_then(|db| db.comment(mime))
                .unwrap_or_else(|| mime.to_owned())
        };
        let k: Arc<str> = Arc::from(name);
        self.kinds.insert(mime.to_owned(), Arc::clone(&k));
        k
    }

    fn icons(&mut self, theme: &Arc<str>) -> &mut IconCache {
        if self.icons.as_ref().is_none_or(|(t, _)| t != theme) {
            let ink = niwoe_tokens::Palette::DARK.text_dim.to_hex();
            let cache = IconCache::new_for_theme(theme, &ink);
            self.icons = Some((Arc::clone(theme), cache));
        }
        &mut self.icons.as_mut().expect("just set").1
    }

    fn icon(&mut self, theme: &Arc<str>, of: &str, size: u32) -> Option<Arc<Pixmap>> {
        let names = if of == niwoe_mime::db::DIRECTORY {
            vec!["folder".to_owned()]
        } else if of.contains('/') {
            self.db().icon_names(of)
        } else {
            // Not every theme tells folders apart.
            vec![of.to_owned(), "folder".to_owned()]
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
