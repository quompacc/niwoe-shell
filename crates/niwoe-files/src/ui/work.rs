//! What the window knows of its tasks: those under way, what can be taken
//! back, the menu and card that are open. The entries of the menu of the
//! right button are carried out here.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use niwoe_folder::browser::View;
use niwoe_folder::{disk, Entry};
use niwoe_i18n::t;
use niwoe_tokens::Files;

use super::app::{Action, App};
use super::ask::Asking;
use super::card::Card;
use super::context::{self, About, Context, Do};
use super::layout::Target;
use crate::net::{self, Address};
use crate::ops::{Event, Outcome, Progress, Task, Undo};

const M: Files = Files::DEFAULT;
/// Steps that can be taken back.
const STEPS: usize = 50;

/// What the window has done outside of itself.
#[derive(Debug, Clone, PartialEq)]
pub enum Errand {
    Run(Task),
    /// Into the clipboard; `true`: to be moved.
    Clip(Vec<PathBuf>, bool),
    PasteInto(PathBuf),
    /// Which programs open this type.
    Programs(Arc<str>),
    /// Open files with the program of this desktop id.
    With(String, Vec<PathBuf>),
    /// Let the user choose the program.
    Choose(PathBuf),
    Wallpaper(PathBuf),
    Terminal(PathBuf),
    Bookmark(PathBuf),
    /// Ask for a folder in the file dialog.
    Pick(Picking, Vec<PathBuf>),
    /// Add up what lies in these.
    /// Until the card is gone.
    Measure(Vec<PathBuf>, super::card::Seen),
    /// Connect, and keep it at the left.
    Connect(Address, bool),
    Keep(Address, bool),
    /// Keep a list of the network and open it.
    KeepOpen(Address),
    /// Disconnect or eject.
    LetGo(PathBuf),
}

/// What a folder is chosen for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Picking {
    Copy,
    Move,
    Extract,
}

/// A task under way.
pub struct Job {
    pub id: u32,
    pub title: &'static str,
    pub progress: Progress,
    since: Instant,
    /// Only what takes longer is shown.
    pub shown: bool,
    pub stop: Arc<AtomicBool>,
    /// What the user is told at the end.
    told: Option<&'static str>,
}

#[derive(Default)]
pub struct Work {
    pub context: Option<Context>,
    /// What the menu is about.
    pub about: Vec<PathBuf>,
    /// Programs for the type: id and name.
    pub programs: Vec<(String, String)>,
    /// Cards wait for each other; the first is shown.
    pub cards: VecDeque<(Card, Asking)>,
    pub jobs: Vec<Job>,
    pub undo: Vec<Undo>,
    /// Waiting to be moved by "Einfügen".
    pub cut: Vec<PathBuf>,
    /// Files wait in the clipboard.
    pub paste: bool,
    /// Said at the lower right, with "Rückgängig" beside it.
    pub told: Option<&'static str>,
    /// What is said has nothing to take back.
    pub plain: bool,
    /// Where an item was pressed that may be carried away.
    pub press: Option<(f64, f64)>,
    /// Pressed on one of several chosen: only a click chooses it alone.
    pub alone: Option<usize>,
    /// The window goes once its tasks have stopped.
    pub leaving: bool,
}

/// What a task is called while it runs, and what is said after it.
fn words(task: &Task) -> (&'static str, Option<&'static str>) {
    match task {
        Task::Copy { .. } => (t!("Copying"), None),
        Task::Move { .. } => (t!("Moving"), Some(t!("Moved"))),
        Task::Trash(_) => (t!("Moving to trash"), Some(t!("Moved to trash"))),
        Task::Delete(_) | Task::Empty => (t!("Deleting"), None),
        Task::Restore(_) => (t!("Restoring##trash"), None),
        Task::Extract { .. } => (t!("Extracting"), None),
        Task::Pack { .. } => (t!("Compressing"), None),
        Task::Undo(_) => (t!("Undoing"), None),
        Task::Rename { .. } | Task::Folder(_) | Task::File(_) => (t!("Renaming"), None),
    }
}

impl App {
    // ---- the menu of the right button ----

    /// The things chosen, or the one with the focus.
    pub fn picked(&self) -> Vec<&Entry> {
        let b = &self.browser;
        let chosen: Vec<&Entry> = b.chosen().collect();
        match chosen.is_empty() {
            true => b.focused().into_iter().collect(),
            false => chosen,
        }
    }

    pub fn picked_paths(&self) -> Vec<PathBuf> {
        // What a list of the network shows is no file.
        if self.in_net() {
            return Vec::new();
        }
        let dir = &self.browser.dir;
        self.picked().iter().map(|e| e.path_in(dir)).collect()
    }

    /// Whether new things can be put into the open folder.
    pub fn takes_files(&self) -> bool {
        self.browser.view == View::Folder && disk::writable(&self.browser.dir)
    }

    pub fn right(&mut self, x: f64, y: f64) -> Action {
        if !self.work.cards.is_empty() {
            return Action::None;
        }
        self.menu = None;
        self.work.context = None;
        self.typing = None;
        self.location = None;
        let at = (x as f32, y as f32);
        match self.hit(x, y) {
            Target::Item(vis) => {
                if !self.browser.entry(vis).is_some_and(|e| e.chosen) {
                    self.browser.click(vis, false, false);
                    self.describe();
                }
                self.item_menu(at)
            }
            Target::Files | Target::Head(_) => {
                self.browser.choose_where(|_| false);
                self.describe();
                self.ground_menu(at)
            }
            Target::Place(i) => self.place_menu(i, at),
            Target::Browse => self.net_menu(None, at),
            Target::Trash => {
                self.work.about = Vec::new();
                self.open_context(context::for_thrown(0), at)
            }
            _ => Action::Redraw,
        }
    }

    /// The menu by its key, at the item with the focus.
    pub fn context_key(&mut self) -> Action {
        self.menu = None;
        match self.browser.focus {
            Some(vis) => {
                let r = self.grid.rect(vis, self.scroll);
                let at = (r.x + r.w / 2.0, r.middle());
                self.item_menu(at)
            }
            None => {
                let r = self.layout.files;
                self.ground_menu((r.x + M.pad as f32, r.y + M.pad as f32))
            }
        }
    }

    pub fn open_context(&mut self, items: Vec<context::Item>, at: (f32, f32)) -> Action {
        let size = (self.layout.width, self.layout.height);
        self.work.context = Some(Context::new(items, at, size));
        self.hover = Target::None;
        Action::Redraw
    }

    fn item_menu(&mut self, at: (f32, f32)) -> Action {
        let picked = self.picked();
        let Some(first) = picked.first() else {
            return self.ground_menu(at);
        };
        if self.in_net() {
            let path = first.path_in(&self.browser.dir);
            return self.net_menu(Some(path), at);
        }
        let paths = self.picked_paths();
        if self.browser.view == View::Trash {
            let count = picked.len();
            self.work.about = paths;
            return self.open_context(context::for_thrown(count), at);
        }
        let mime = Arc::clone(&first.mime);
        let files = picked.iter().all(|e| !e.dir);
        let about = About {
            count: picked.len(),
            folder: !files,
            picture: mime.starts_with("image/"),
            archive: files
                && picked
                    .iter()
                    .all(|e| super::render_files::is_archive(&e.mime)),
            marked: self.places.iter().any(|p| paths.first() == Some(&p.path)),
            paste: self.work.paste,
            writable: paths
                .iter()
                .filter_map(|p| p.parent())
                .collect::<std::collections::HashSet<_>>()
                .into_iter()
                .all(disk::writable),
            scattered: self.browser.view != View::Folder,
            undo: false,
        };
        self.work.about = paths;
        self.work.programs.clear();
        self.open_context(context::for_items(about), at);
        if files {
            return Action::Do(Errand::Programs(mime));
        }
        Action::Redraw
    }

    fn ground_menu(&mut self, at: (f32, f32)) -> Action {
        if self.browser.view == View::Trash {
            self.work.about = Vec::new();
            return self.open_context(context::for_thrown(0), at);
        }
        if self.browser.view != View::Folder {
            return Action::Redraw;
        }
        if self.in_net() {
            return self.net_menu(None, at);
        }
        let about = About {
            paste: self.work.paste,
            writable: self.takes_files(),
            undo: !self.work.undo.is_empty(),
            ..About::default()
        };
        self.work.about = vec![self.browser.dir.clone()];
        self.open_context(context::for_ground(about), at)
    }

    /// The programs for the menu's file are known.
    pub fn programs_known(&mut self, programs: Vec<(String, String)>) {
        self.work.programs = programs;
        if self
            .work
            .context
            .as_ref()
            .is_some_and(|c| c.programs.is_some())
        {
            self.show_programs();
        }
    }

    pub fn show_programs(&mut self) {
        let size = (self.layout.width, self.layout.height);
        let names: Vec<String> = self.work.programs.iter().map(|p| p.1.clone()).collect();
        if let Some(context) = self.work.context.as_mut() {
            context.show_programs(&names, size);
        }
    }

    /// Carry out an entry of the menu.
    pub fn act(&mut self, what: Do) -> Action {
        if what == Do::With {
            self.show_programs();
            return Action::Redraw;
        }
        self.work.context = None;
        let about = std::mem::take(&mut self.work.about);
        let first = about.first().cloned();
        let near = first.as_deref().filter(|_| about.len() == 1);
        if let Some(path) = near.filter(|p| net::is_list(p) || net::of_path(p).is_some()) {
            let path = path.to_owned();
            return match (what, net::of_path(&path)) {
                (Do::Server, _) => self.ask_server(),
                (Do::Open | Do::Connect, _) => self.go(path),
                (Do::Bookmark | Do::Forget, Some(address)) => {
                    Action::Do(Errand::Keep(address, what == Do::Bookmark))
                }
                _ => Action::Redraw,
            };
        }
        let errand = match (what, first) {
            (Do::Open, Some(path)) if about.len() == 1 && path.is_dir() => return self.go(path),
            (Do::Open, Some(_)) => return Action::Open(about),
            (Do::Window, Some(path)) => return Action::Window(path),
            (Do::Program(i), _) => match self.work.programs.get(i) {
                Some((id, _)) => Errand::With(id.clone(), about),
                None => return Action::Redraw,
            },
            (Do::OtherProgram, Some(path)) => Errand::Choose(path),
            (Do::Wallpaper, Some(path)) => Errand::Wallpaper(path),
            (Do::Cut, _) => Errand::Clip(about, true),
            (Do::Copy, _) => Errand::Clip(about, false),
            (Do::Paste, Some(dir)) => Errand::PasteInto(dir),
            (Do::CopyTo, _) => Errand::Pick(Picking::Copy, about),
            (Do::MoveTo, _) => Errand::Pick(Picking::Move, about),
            (Do::Rename, Some(path)) => return self.ask_name(path),
            (Do::ExtractHere | Do::ExtractOwn, Some(path)) => Errand::Run(Task::Extract {
                to: path.parent().unwrap_or(&path).to_owned(),
                archives: about,
                own: what == Do::ExtractOwn,
            }),
            (Do::ExtractTo, _) => Errand::Pick(Picking::Extract, about),
            (Do::Pack, Some(_)) => return self.ask_pack(about),
            (Do::Trash, _) => Errand::Run(Task::Trash(about)),
            (Do::Delete, _) => return self.ask_delete(about),
            (Do::Restore, _) => Errand::Run(Task::Restore(about)),
            (Do::Empty, _) => return self.ask_empty(),
            (Do::Bookmark | Do::Forget, Some(path)) => match net::of_open(&path) {
                Some(address) => Errand::Keep(address, what == Do::Bookmark),
                None => Errand::Bookmark(path),
            },
            (Do::Eject | Do::Disconnect, Some(path)) => Errand::LetGo(path),
            (Do::Terminal, Some(path)) => Errand::Terminal(path),
            (Do::Folder, Some(dir)) => return self.ask_folder(dir),
            (Do::TextFile, Some(dir)) => return self.ask_file(dir),
            (Do::Undo, _) => return self.take_back(),
            (Do::Properties, Some(_)) => return self.show_properties(about),
            _ => return Action::Redraw,
        };
        Action::Do(errand)
    }

    /// Down or up through the entries of the open menu.
    pub fn step_context(&mut self, down: bool) -> Action {
        let Some(context) = &self.work.context else {
            return Action::None;
        };
        let entries = context.entries();
        let on = match self.hover {
            Target::Entry(what) => entries.iter().position(|e| *e == what),
            _ => None,
        };
        let n = entries.len().max(1);
        let next = match (on, down) {
            (Some(i), true) => (i + 1) % n,
            (Some(i), false) => (i + n - 1) % n,
            (None, true) => 0,
            (None, false) => n - 1,
        };
        if let Some(what) = entries.get(next) {
            self.hover = Target::Entry(*what);
        }
        Action::Redraw
    }

    // ---- shortcuts on the files ----

    pub fn clip(&self, cut: bool) -> Action {
        let paths = self.picked_paths();
        if paths.is_empty() || self.browser.view == View::Trash {
            return Action::None;
        }
        Action::Do(Errand::Clip(paths, cut))
    }

    pub fn paste_files(&self) -> Action {
        match self.takes_files() && self.work.paste {
            true => Action::Do(Errand::PasteInto(self.browser.dir.clone())),
            false => Action::None,
        }
    }

    pub fn remove(&mut self, for_good: bool) -> Action {
        let paths = self.picked_paths();
        if paths.is_empty() {
            return Action::None;
        }
        if for_good || self.browser.view == View::Trash {
            return self.ask_delete(paths);
        }
        Action::Do(Errand::Run(Task::Trash(paths)))
    }

    pub fn take_back(&mut self) -> Action {
        self.work.told = None;
        match self.work.undo.pop() {
            Some(undo) => Action::Do(Errand::Run(Task::Undo(undo))),
            None => Action::Redraw,
        }
    }

    // ---- tasks ----

    pub fn started(&mut self, id: u32, task: &Task, stop: Arc<AtomicBool>) {
        let (title, told) = words(task);
        self.work.told = None;
        self.work.jobs.push(Job {
            id,
            title,
            progress: Progress::default(),
            since: Instant::now(),
            shown: false,
            stop,
            told,
        });
    }

    /// A connection is being made; it shows as a task that can be stopped.
    pub fn reaching(&mut self, id: u32, name: &str) -> Arc<AtomicBool> {
        let stop = Arc::new(AtomicBool::new(false));
        self.started(id, &Task::Empty, Arc::clone(&stop));
        if let Some(job) = self.work.jobs.last_mut() {
            job.title = t!("Connecting");
            job.progress.name = name.into();
            job.shown = true;
        }
        stop
    }

    pub fn reached(&mut self, id: u32) -> Action {
        self.work.jobs.retain(|j| j.id != id);
        match self.work.leaving && self.work.jobs.is_empty() {
            true => Action::Close,
            false => Action::Redraw,
        }
    }

    /// News of a task; whether to draw, or more to be done.
    pub fn event(&mut self, event: Event) -> Action {
        match event {
            Event::Progress(id, progress) => {
                let after = Duration::from_millis(M.task_after);
                let Some(job) = self.work.jobs.iter_mut().find(|j| j.id == id) else {
                    return Action::None;
                };
                job.progress = progress;
                job.shown |= job.since.elapsed() >= after;
                match job.shown {
                    true => Action::Redraw,
                    false => Action::None,
                }
            }
            Event::Ask(id, question) => {
                self.ask_clash(id, question);
                Action::Redraw
            }
            Event::Password(name, wrong, reply) => {
                self.ask_password(name, wrong, reply);
                Action::Redraw
            }
            Event::Done(id, outcome) => self.finished(id, outcome),
        }
    }

    fn finished(&mut self, id: u32, out: Outcome) -> Action {
        let told = match self.work.jobs.iter().position(|j| j.id == id) {
            Some(i) => self.work.jobs.remove(i).told,
            None => None,
        };
        if self.work.leaving && self.work.jobs.is_empty() {
            return Action::Close;
        }
        if let Some(undo) = out.undo {
            self.work.undo.push(undo);
            if self.work.undo.len() > STEPS {
                self.work.undo.remove(0);
            }
            self.work.told = told;
            self.work.plain = false;
        }
        if !out.failed.is_empty() {
            self.tell_failed(&out.failed);
        }
        if !out.no_trash.is_empty() {
            self.ask_no_trash(out.no_trash);
        }
        // What is new here is chosen.
        let here = |p: &&PathBuf| p.parent() == Some(&self.browser.dir);
        let made: Vec<Box<str>> = out
            .made
            .iter()
            .filter(here)
            .filter_map(|p| p.file_name())
            .map(|n| n.to_string_lossy().into())
            .collect();
        match made.is_empty() {
            true => self.browser.reload(),
            false => self.browser.reload_to(made),
        };
        Action::Read
    }

    /// Stop the task shown at place `i`.
    pub fn stop(&mut self, i: usize) -> Action {
        if let Some(job) = self.work.jobs.iter().filter(|j| j.shown).nth(i) {
            job.stop.store(true, Ordering::Relaxed);
        }
        Action::Redraw
    }

    /// Whether the window may close; if not, it asks.
    pub fn may_close(&mut self) -> bool {
        if self.work.jobs.is_empty() || self.work.leaving {
            return self.work.jobs.is_empty();
        }
        self.ask_leave();
        false
    }

    // ---- carrying ----

    /// The pointer moved with the button down on an item: what it carries
    /// from now on.
    pub fn carries(&mut self, x: f64, y: f64) -> Option<Vec<PathBuf>> {
        let (px, py) = self.work.press?;
        if (x - px).hypot(y - py) < M.carry {
            return None;
        }
        self.work.press = None;
        self.work.alone = None;
        self.clicked = None;
        self.pressed = Target::None;
        if self.browser.view == View::Trash {
            return None;
        }
        Some(self.picked_paths()).filter(|p| !p.is_empty())
    }

    /// Where something let go at (x, y) would go. Marks the place.
    pub fn onto(&mut self, x: f64, y: f64, carried: &[PathBuf]) -> Option<Onto> {
        let target = self.hit(x, y);
        let b = &self.browser;
        let dir = match target {
            Target::Item(vis) => match b.entry(vis).filter(|e| e.dir) {
                Some(e) if b.view != View::Trash => Some(e.path_in(&b.dir)),
                _ => None,
            },
            Target::Place(i) => self.places.get(i).map(|p| p.path.clone()),
            Target::Crumb(i) => self.crumbs.get(i).map(|c| c.path.clone()),
            Target::Trash => {
                self.hover = target;
                return Some(Onto::Trash);
            }
            _ => None,
        };
        // Not into itself.
        let dir = dir.filter(|d| net::of_path(d).is_none());
        let dir = dir.filter(|d| !carried.iter().any(|c| d.starts_with(c)));
        self.hover = if dir.is_some() { target } else { Target::None };
        let ground = matches!(target, Target::Files | Target::Item(_) | Target::Head(_));
        dir.or_else(|| (ground && self.takes_files()).then(|| self.browser.dir.clone()))
            .map(Onto::Folder)
    }

    /// Whether the clipboard's things in this entry wait to be moved.
    pub fn is_cut(&self, e: &Entry) -> bool {
        !self.work.cut.is_empty() && self.work.cut.contains(&e.path_in(&self.browser.dir))
    }
}

/// Where something carried is let go.
#[derive(Debug, Clone, PartialEq)]
pub enum Onto {
    Folder(PathBuf),
    Trash,
}

/// Whether to move what is carried: within a drive, else copy. Ctrl always
/// copies, Shift always moves.
pub fn moves(items: &[PathBuf], to: &Path, ctrl: bool, shift: bool) -> bool {
    use std::os::unix::fs::MetadataExt;
    if ctrl || shift {
        return shift && !ctrl;
    }
    let device = |p: &Path| std::fs::symlink_metadata(p).ok().map(|m| m.dev());
    let there = std::fs::metadata(to).ok().map(|m| m.dev());
    there.is_some() && items.iter().all(|i| device(i) == there)
}
