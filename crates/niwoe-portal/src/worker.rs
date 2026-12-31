//! The worker thread: finds the programs, types and icons, reads the asking
//! program and starts installations. The window side never waits for the
//! disk; answers come back over a calloop channel.

use std::sync::{mpsc, Arc};

use niwoe_icons::IconCache;
use niwoe_mime::{Associations, DesktopIndex, MimeDb, XdgDirs};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use tiny_skia::Pixmap;

use crate::choices::{self, Choices};

pub enum Job {
    /// The icon of the type `of`.
    Icon {
        theme: Arc<str>,
        of: Arc<str>,
        size: u32,
    },
    /// The program that asks.
    Setup { window: u32, app_id: String },
    /// What to offer for a type.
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
    /// "Installieren" (a thread of its own).
    Install { window: u32, package: String },
}

/// The app that asks: its name from its desktop entry.
pub struct App {
    pub name: String,
}

pub enum Done {
    Icon {
        of: Arc<str>,
        size: u32,
        image: Option<Arc<Pixmap>>,
    },
    Setup {
        window: u32,
        app: Option<App>,
    },
    Apps {
        window: u32,
        choices: Box<Choices>,
    },
    /// An installation moved on or ended.
    Install {
        window: u32,
        step: crate::install::Step,
    },
}

pub struct Worker(mpsc::Sender<Job>);

impl Worker {
    pub fn spawn(done: Sender<Done>) -> std::io::Result<Worker> {
        let (jobs, todo) = mpsc::channel();
        std::thread::Builder::new()
            .name("programs".into())
            .spawn(move || {
                let mut state = State::default();
                // Until the window side is gone.
                while todo.recv().is_ok_and(|job| state.work(job, &done)) {}
            })?;
        Ok(Worker(jobs))
    }

    pub fn send(&self, job: Job) {
        if self.0.send(job).is_err() {
            tracing::warn!("the worker has ended");
        }
    }
}

#[derive(Default)]
struct State {
    dirs: Option<XdgDirs>,
    db: Option<MimeDb>,
    icons: Option<(Arc<str>, IconCache)>,
}

impl State {
    /// Whether anyone still listens.
    fn work(&mut self, job: Job, done: &Sender<Done>) -> bool {
        match job {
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
                to_store(&command);
                true
            }
            Job::Install { window, package } => {
                crate::install::start(window, package, done.clone());
                true
            }
            Job::Icon { theme, of, size } => {
                let image = self.icon(&theme, &of, size);
                done.send(Done::Icon { of, size, image }).is_ok()
            }
            Job::Setup { window, app_id } => {
                let app = self.app(&app_id);
                done.send(Done::Setup { window, app }).is_ok()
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
            self.db = Some(MimeDb::load(self.dirs()));
        }
        self.db.get_or_insert_default()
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
        let names = self.db().icon_names(of);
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

    /// The choices for `mime` with icons of `size` from `theme`.
    fn choices(&mut self, mime: &str, sent: &[String], theme: &Arc<str>, size: u32) -> Choices {
        self.db();
        let apps = DesktopIndex::load(self.dirs());
        let assoc = Associations::load(self.dirs());
        let Some(db) = self.db.as_ref() else {
            return Choices::default();
        };
        let mut found = choices::build(mime, sent, db, &apps, &assoc);
        if size == 0 {
            return found;
        }
        // The store's offers with the catalogue's own icons, as the store
        // shows them.
        let icons = niwoe_catalog::extra::dir().join("icons");
        for offer in &mut found.store {
            offer.icon = ["svg", "png"].iter().find_map(|ext| {
                let path = icons.join(format!("{}.{ext}", offer.package));
                niwoe_icons::decode_file(&path, size)
                    .and_then(|image| niwoe_icons::icon_image_to_pixmap(&image))
                    .map(Arc::new)
            });
        }
        let lists = [&mut found.recommended, &mut found.others, &mut found.rest];
        for list in lists {
            for p in list.iter_mut() {
                let names = std::mem::take(&mut p.icon_names);
                p.icon = self.named_icon(theme, &names, size);
                p.icon_names = names;
            }
        }
        found
    }

    /// "Immer für … verwenden": `id` becomes the default for `mime` only
    /// (decision of the user), written atomically by niwoe-mime.
    fn always(&mut self, mime: &str, id: &str) {
        let user = self.dirs().user_mimeapps();
        let desktop = format!("{id}.desktop");
        match niwoe_mime::set_default(&user, &[mime], &desktop) {
            Ok(()) => tracing::info!(mime, id, "default set"),
            Err(e) => tracing::warn!("default not set: {e}"),
        }
    }
    fn app(&mut self, app_id: &str) -> Option<App> {
        if app_id.is_empty() {
            return None;
        }
        let index = DesktopIndex::load(self.dirs());
        let entry = index.get(&format!("{app_id}.desktop"))?;
        Some(App {
            name: entry.name.clone(),
        })
    }
}

/// Ask the shell to open its store (no shell: nothing happens).
fn to_store(command: &niwoe_ctl::Command) {
    if let Err(e) = niwoe_ctl::send(command) {
        tracing::info!("store not opened: {e}");
    }
}
