//! What the window has done outside of itself: tasks on files, programs,
//! the clipboard, the wallpaper; and what comes back.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use niwoe_folder::worker::Job;
use niwoe_folder::Entry;
use niwoe_i18n::t;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};

use super::carry::{moves, Onto};
use super::clip::Files;
use super::work::{Errand, Picking};
use super::Ui;
use crate::net::devices::Device;
use crate::net::gvfs::Ask;
use crate::net::Address;
use crate::open::Start;
use crate::ops::{self, Task};

const TOLD: Duration = Duration::from_millis(niwoe_tokens::Files::DEFAULT.told);

/// Answers of the threads.
pub enum Got {
    Text(String),
    /// Files out of the clipboard, for this folder.
    Files(Files, PathBuf),
    /// Files let go over the window; whether they may be moved.
    Dropped(Vec<PathBuf>, Onto, bool),
    Picked(Picking, Vec<PathBuf>, PathBuf),
    /// Bytes and files in these.
    Measured(Vec<PathBuf>, u64, u64),
    /// Something else did not work.
    Failed(String),
    Devices(Vec<Device>),
    /// The place of this name asks something before it opens.
    Near(String, Ask),
    /// A list of the network, for a half and its generation.
    Listed(u32, u64, Result<Vec<Entry>, String>),
    /// A connection: its task, its name, what to keep at the left, and
    /// where it is.
    Connected(u32, String, Option<Address>, Result<PathBuf, String>),
    LetGo(&'static str),
}

impl Ui {
    pub(super) fn errand(&mut self, errand: Errand) {
        match errand {
            Errand::Run(task) => self.run_task(task),
            Errand::Clip(paths, cut) => self.copy_files(paths, cut),
            Errand::PasteInto(dir) => self.ask_files(dir),
            Errand::Programs(mime) => self.worker.send(Job::Apps {
                window: 0,
                mime: mime.to_string(),
                sent: Vec::new(),
                theme: Arc::from(""),
                size: 0,
            }),
            Errand::With(id, paths) => self.launch(Start::With(id, paths)),
            Errand::Choose(path) => super::pick::program(path, self.got.clone()),
            Errand::Wallpaper(path) => self.wallpaper(&path),
            Errand::Terminal(dir) => self.launch(Start::Terminal(dir)),
            Errand::Bookmark(path) => self.worker.send(Job::Bookmark { path }),
            Errand::Pick(what, items) => {
                let start = self.app.browser.dir.clone();
                super::pick::folder(what, items, start, self.got.clone());
            }
            Errand::Measure(paths, card) => self.measure(paths, card),
            Errand::Connect(address, keep) => self.connect(address, keep),
            Errand::Keep(address, on) => self.keep(&address, on),
            Errand::KeepOpen(address) => {
                self.keep(&address, true);
                let action = self.app.go(address.path());
                self.apply(action, None);
            }
            Errand::LetGo(folder) => self.let_go(folder),
        }
    }

    pub(super) fn run_task(&mut self, task: Task) {
        self.tasks += 1;
        let events = self.events.clone();
        // A window that is gone needs no news.
        let tell = move |event| drop(events.send(event));
        let stop = ops::start(self.tasks, task.clone(), tell);
        self.app.started(self.tasks, &task, stop);
    }

    /// Say for a while that the last task can be undone.
    pub(super) fn tell(&mut self) {
        if let Some(token) = self.telling.take() {
            self.handle.remove(token);
        }
        if self.app.work.told.is_none() {
            return;
        }
        let timer = Timer::from_duration(TOLD);
        let token = self.handle.insert_source(timer, |_, _, ui| {
            ui.telling = None;
            ui.app.work.told = None;
            ui.redraw();
            TimeoutAction::Drop
        });
        self.telling = token.ok();
    }

    pub(super) fn got(&mut self, got: Got) {
        match got {
            Got::Text(text) => {
                let action = self.app.paste(&text);
                self.apply(action, None);
            }
            Got::Files(files, to) => {
                if files.paths.is_empty() {
                    return;
                }
                let items = files.paths;
                if files.cut {
                    // Moved once; a second time there is nothing left.
                    self.forget_cut();
                    self.run_task(Task::Move { items, to });
                } else {
                    self.run_task(Task::Copy { items, to });
                }
            }
            Got::Dropped(items, onto, may_move) => self.dropped(items, onto, may_move),
            Got::Picked(Picking::Copy, items, to) => self.run_task(Task::Copy { items, to }),
            Got::Picked(Picking::Move, items, to) => self.run_task(Task::Move { items, to }),
            Got::Picked(Picking::Extract, archives, to) => self.run_task(Task::Extract {
                archives,
                to,
                own: false,
            }),
            Got::Measured(of, bytes, files) => {
                if !self.app.measured(&of, bytes, files) {
                    return;
                }
            }
            Got::Devices(devices) => {
                self.app.near.devices = devices;
                // One of them may have been opened or closed.
                self.read_places();
                self.app.join_places();
            }
            Got::Near(name, ask) => self.app.ask_near(&name, ask),
            Got::Listed(half, generation, list) => self.net_listed(half, generation, list),
            Got::Connected(id, name, keep, folder) => self.connected(id, &name, keep, folder),
            Got::LetGo(told) => {
                self.app.work.told = Some(told);
                self.app.work.plain = true;
                self.read_places();
                self.tell();
            }
            Got::Failed(why) => {
                let title = t!("That did not work").to_owned();
                let card = super::card::Card::told(title, why);
                self.app.show_card(card, super::ask::Asking::Told);
            }
        }
        self.redraw();
    }

    fn dropped(&mut self, items: Vec<PathBuf>, onto: Onto, may_move: bool) {
        self.end_drop();
        if items.is_empty() {
            return;
        }
        let task = match onto {
            Onto::Trash => Task::Trash(items),
            Onto::Folder(to) => {
                let mods = self.keyboard.mods();
                match may_move && moves(&items, &to, mods.ctrl, mods.shift) {
                    true => Task::Move { items, to },
                    false => Task::Copy { items, to },
                }
            }
        };
        self.run_task(task);
    }

    /// Into NIWOE's settings; the shell shows it at once.
    fn wallpaper(&mut self, path: &Path) {
        let mode = niwoe_config::NiwoeConfig::load()
            .wallpaper
            .map_or(niwoe_config::WallpaperMode::Fill, |w| w.mode);
        niwoe_config::NiwoeConfig::save_wallpaper(&path.to_string_lossy(), mode);
        let got = self.got.clone();
        in_thread("wallpaper", move || {
            if let Err(e) = niwoe_ctl::send(&niwoe_ctl::Command::WallpaperReload) {
                let _ = got.send(Got::Failed(e));
            }
        });
    }

    fn measure(&self, paths: Vec<PathBuf>, card: super::card::Seen) {
        let got = self.got.clone();
        in_thread("measure", move || {
            let (mut bytes, mut files) = (0, 0);
            let mut open = paths.clone();
            while let Some(path) = open.pop() {
                if card.gone() {
                    return;
                }
                let Ok(meta) = std::fs::symlink_metadata(&path) else {
                    continue;
                };
                if meta.is_dir() {
                    let inside = std::fs::read_dir(&path).into_iter().flatten().flatten();
                    open.extend(inside.map(|e| e.path()));
                } else {
                    bytes += meta.len();
                    files += 1;
                }
            }
            let _ = got.send(Got::Measured(paths, bytes, files));
        });
    }
}

pub fn in_thread(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(work) {
        tracing::warn!("{name}: {e}");
    }
}
