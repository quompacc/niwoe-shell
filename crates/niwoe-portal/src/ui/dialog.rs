//! The state of one file dialog and what the pointer does in it: the
//! folder being browsed, the view (list or grid), scrolling, the filter
//! menu, the place being typed (Ctrl+L), and the texts that change with
//! the choice. Saving adds its own parts (`save.rs`). Drawing reads this;
//! nothing here talks to Wayland.

use niwoe_i18n::mark;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use niwoe_tokens::FileDialog;

use super::confirm::Confirm;
use super::content::{Columns, Content, Mode};
use super::crumbs::Crumb;
use super::field::Field;
use super::hold::Hold;
use super::layout::{Footer, Layout, Rect, Target};
use super::save::{Space, Trouble};
use super::sidebar::{self, Row};
use super::texts::Texts;
use super::widths::{Pulling, Widths};
use crate::files::browser::{Browser, Outcome};
use crate::files::filter::Filter;
use crate::files::places::Place;
use crate::files::uri;
use crate::files::worker::App;
use crate::portal::{Answer, Options};

const D: FileDialog = FileDialog::DEFAULT;
/// Two presses on the same item within this many milliseconds open it.
pub(super) const DOUBLE_CLICK_MS: u32 = 400;

/// What the window has to do after an event.
#[derive(Debug, PartialEq)]
pub enum Action {
    None,
    Redraw,
    /// Read the folder: send the listing job of this generation.
    List(u64),
    Answer(Answer),
    /// Move the window (the press was on the title).
    Move,
    /// Ask for the clipboard's text; it comes to `Dialog::paste`.
    Paste,
    /// Put this into the clipboard, then do the other.
    Copy(super::clip::Copied, Box<Action>),
    /// Add or take out the bookmark of this folder.
    Bookmark(PathBuf),
    /// "Öffnen mit": install this package from the store, or open the
    /// store in the shell.
    Install(String),
    Store(niwoe_ctl::Command),
}

/// What the dialog is for.
#[derive(Debug, Clone, PartialEq)]
pub enum Purpose {
    Open,
    /// Choosing a folder (`directory`, board 06).
    Folder,
    /// Saving one file (board 04).
    Save,
    /// Saving several files into a folder: their names.
    SaveMany(Vec<String>),
}

impl Purpose {
    /// Whether the dialog can make folders here.
    pub fn makes_folders(&self) -> bool {
        !matches!(self, Purpose::Open)
    }
}

pub struct Dialog {
    pub title: String,
    /// The output's; previews and icons are made for it.
    pub scale: niwoe_ui::Scale,
    pub purpose: Purpose,
    /// "Öffnen mit" (board 07) instead of files.
    pub chooser: Option<Box<super::chooser::Chooser>>,
    pub(super) label: String,
    pub browser: Browser,
    pub mode: Mode,
    pub layout: Layout,
    pub content: Content,
    pub footer: Footer,
    pub columns: Columns,
    pub widths: Widths,
    pub(super) pulling: Pulling,
    pub side: Vec<Row>,
    pub places: Vec<Place>,
    pub app: Option<App>,
    pub scroll: f32,
    pub hover: Target,
    pub pressed: Target,
    pub menu: Option<Vec<Rect>>,
    /// The place being typed (Ctrl+L).
    pub location: Option<Field>,
    /// How far the sidebar is scrolled, and how far it can be.
    pub side_scroll: f32,
    pub side_most: f32,
    pub crumbs: Vec<Crumb>,
    pub texts: Texts,
    pub(super) last_click: Option<(usize, u32)>,
    pub(super) home: PathBuf,
    /// A state that takes the place of the files (board 09).
    pub hold: Option<Hold>,
    /// Saving: the name, whether it has the keyboard, whether the user
    /// chose the extension (then the type pill leaves it alone).
    pub name: Field,
    pub name_focus: bool,
    pub own_extension: bool,
    /// The extension the app proposed, taken again by a type that fits it.
    pub first_extension: String,
    /// Previews of files, and whether the large view (Space) is open.
    pub previews: super::previews::Previews,
    pub quick: bool,
    /// Opening: the search, its scope pills (home, here), the context
    /// menu of a folder.
    pub search: Option<super::search::Search>,
    pub scope: [Rect; 2],
    pub context: Option<super::search::Context>,
    /// The field of a folder being made, and what went wrong with it.
    pub new_folder: Option<Field>,
    pub new_folder_error: Option<String>,
    pub confirm: Option<Confirm>,
    /// What keeps saving here, with a way out.
    pub trouble: Option<Trouble>,
    /// Free room and the right to write in a folder, by folder.
    pub space: Option<Space>,
    /// The name field, the type pill, the fix in the note (laid out).
    pub name_rect: Rect,
    pub kind_rect: Rect,
    pub fix_rect: Rect,
}

pub const CANCEL: &str = mark!("Cancel");
pub const HIDDEN: &str = mark!("Hidden files");

impl Dialog {
    pub fn new(title: String, options: &Options, home: PathBuf) -> Dialog {
        let mut filters: Vec<Filter> = options.filters.clone();
        let filter = match &options.current_filter {
            Some(current) => match filters.iter().position(|f| f == current) {
                Some(i) => Some(i),
                None => {
                    filters.insert(0, current.clone());
                    Some(0)
                }
            },
            None if !filters.is_empty() => Some(0),
            None => None,
        };
        filters.truncate(crate::files::filter::MAX);
        let start = options
            .current_folder
            .as_ref()
            .map(|bytes| PathBuf::from(std::ffi::OsStr::from_bytes(bytes)))
            .filter(|dir| dir.is_absolute() && dir.is_dir())
            .unwrap_or_else(|| home.clone());
        let mut browser = Browser::new(start, Arc::from(filters), filter);
        browser.multiple = options.multiple;
        browser.folders_only = options.directory;
        let label = match options.accept_label.as_deref().map(|l| l.replace('_', "")) {
            Some(l) if !l.trim().is_empty() => l,
            _ if options.directory => niwoe_i18n::t!("Choose").into(),
            _ => niwoe_i18n::t!("Open").into(),
        };
        let purpose = if options.directory {
            Purpose::Folder
        } else {
            Purpose::Open
        };
        Dialog {
            scale: niwoe_ui::Scale::ONE,
            title,
            purpose,
            chooser: None,
            label,
            browser,
            mode: Mode::List,
            layout: Layout::default(),
            content: Content::default(),
            footer: Footer::default(),
            columns: Columns::new(0.0, false, Widths::default()),
            widths: Widths::of_user(),
            pulling: Default::default(),
            side: Vec::new(),
            places: Vec::new(),
            app: None,
            scroll: 0.0,
            hover: Target::None,
            pressed: Target::None,
            menu: None,
            location: None,
            side_scroll: 0.0,
            side_most: 0.0,
            crumbs: Vec::new(),
            texts: Texts::default(),
            last_click: None,
            home,
            hold: None,
            name: Field::default(),
            name_focus: false,
            own_extension: false,
            first_extension: String::new(),
            previews: Default::default(),
            quick: false,
            search: None,
            scope: [Rect::default(); 2],
            context: None,
            new_folder: None,
            new_folder_error: None,
            confirm: None,
            trouble: None,
            space: None,
            name_rect: Rect::default(),
            kind_rect: Rect::default(),
            fix_rect: Rect::default(),
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        self.layout = Layout::new(width, height);
        self.relayout();
    }

    pub fn saving(&self) -> bool {
        matches!(self.purpose, Purpose::Save | Purpose::SaveMany(_))
    }

    pub fn hit(&self, x: f64, y: f64) -> Target {
        let l = &self.layout;
        if self.chooser.is_some() {
            return self.chooser_hit(x, y);
        }
        if let Some(c) = &self.context {
            return if c.row.contains(x, y) {
                Target::Context
            } else {
                Target::None
            };
        }
        if let Some(c) = &self.confirm {
            return c
                .buttons
                .iter()
                .position(|r| r.contains(x, y))
                .map_or(Target::None, Target::Confirm);
        }
        if let Some(menu) = &self.menu {
            return menu
                .iter()
                .position(|r| r.contains(x, y))
                .map_or(Target::None, Target::Menu);
        }
        if let Some(i) = self
            .hold
            .as_ref()
            .and_then(|h| h.rects.iter().position(|r| r.contains(x, y)))
        {
            return Target::Fix(i);
        }
        let f = &self.footer;
        let fixed = [
            (self.name_rect, Target::Name),
            (self.kind_rect, Target::Kind),
            (l.new_folder, Target::NewFolder),
            (l.search, Target::Search),
            (self.scope[0], Target::Scope(true)),
            (self.scope[1], Target::Scope(false)),
            (self.fix_rect, Target::Suggest),
            (l.close, Target::Close),
            (l.back, Target::Back),
            (l.forward, Target::Forward),
            (l.list, Target::List),
            (l.grid, Target::Grid),
            (f.filter, Target::Filter),
            (f.toggle, Target::Hidden),
            (f.cancel, Target::Cancel),
            (f.accept, Target::Accept),
        ];
        if let Some((_, t)) = fixed.iter().find(|(r, _)| r.contains(x, y)) {
            return *t;
        }
        if l.path.contains(x, y) {
            if self.location.is_some() {
                return Target::Location;
            }
            return self
                .crumbs
                .iter()
                .position(|c| c.rect.contains(x, y))
                .map_or(Target::None, Target::Crumb);
        }
        if self.hold.is_none() {
            if let Some(v) = self.content.hit(x, y, self.scroll) {
                return Target::Item(v);
            }
        }
        if self.content.head.contains(x, y) {
            return self.head_at(x as f32 - self.content.head.x);
        }
        let side = l.sidebar_inner.contains(x, y);
        if let Some(t) = sidebar::hit(&self.side, x, y).filter(|_| side) {
            return t;
        }
        if (y as f32) < l.title.h {
            return Target::TitleBar;
        }
        Target::None
    }

    pub fn pointer_moved(&mut self, x: f64, y: f64) -> bool {
        if self.is_pulling() {
            return self.pull_to(x);
        }
        let target = self.hit(x, y);
        let changed = target != self.hover;
        self.hover = target;
        changed
    }

    /// A press of the main button at (`x`, `y`) at `time` (ms).
    pub fn press(&mut self, x: f64, y: f64, time: u32, ctrl: bool, shift: bool) -> Action {
        if self.quick {
            self.quick = false;
            return Action::Redraw;
        }
        if self.chooser.is_some() {
            return self.chooser_press(x, y, time);
        }
        let target = self.hit(x, y);
        if self.context.is_some() && target != Target::Context {
            self.context = None;
            return Action::Redraw;
        }
        if self.menu.is_some() && !matches!(target, Target::Menu(_)) {
            self.menu = None;
            return Action::Redraw;
        }
        if self.new_folder.is_some() && !self.content.lead.contains(x, y) {
            // A press elsewhere drops the folder being named.
            self.new_folder = None;
            self.relayout();
        }
        if let Some(s) = self.search.as_mut() {
            s.focus = target == Target::Search;
        }
        match target {
            Target::TitleBar => Action::Move,
            Target::Search => {
                self.start_search("");
                let at = x as f32 - self.search_text_x();
                if let Some(s) = self.search.as_mut() {
                    s.field.click(at, D.body_size, shift);
                }
                Action::Redraw
            }
            Target::Name => {
                let at = x as f32 - self.name_text_x();
                self.press_name(at, shift)
            }
            Target::Item(v) => {
                self.name_focus = false;
                let double = self
                    .last_click
                    .is_some_and(|(at, t)| at == v && time.wrapping_sub(t) < DOUBLE_CLICK_MS);
                self.location = None;
                if double && !ctrl && !shift {
                    self.last_click = None;
                    let file = self.browser.entry(v).is_some_and(|e| !e.dir);
                    if self.purpose == Purpose::Save && file {
                        self.borrow_name(v);
                        return self.save();
                    }
                    let outcome = self.browser.open(v);
                    return self.outcome(outcome);
                }
                self.last_click = Some((v, time));
                self.browser.click(v, ctrl, shift);
                self.borrow_name(v);
                self.after_choice()
            }
            Target::Location => {
                let at = x as f32 - self.location_text_x();
                if let Some(field) = self.location.as_mut() {
                    field.click(at, D.body_size, shift);
                }
                Action::Redraw
            }
            Target::None => Action::None,
            Target::Edge(edge) => {
                self.press_edge(edge, x, time, DOUBLE_CLICK_MS);
                Action::Redraw
            }
            other => {
                self.pressed = other;
                Action::Redraw
            }
        }
    }

    pub fn release(&mut self, x: f64, y: f64) -> Action {
        if self.end_pull() {
            self.hover = self.hit(x, y);
            return Action::Redraw;
        }
        let pressed = std::mem::take(&mut self.pressed);
        if pressed == Target::None {
            return Action::None;
        }
        if self.hit(x, y) != pressed {
            return Action::Redraw;
        }
        self.activate(pressed)
    }

    pub fn activate(&mut self, target: Target) -> Action {
        if self.chooser.is_some() {
            return self.chooser_activate(target);
        }
        match target {
            Target::Close | Target::Cancel => Action::Answer(Answer::Cancelled),
            Target::Accept if self.saving() => self.save(),
            Target::Accept if !self.texts.accept_on => Action::Redraw,
            Target::Accept => {
                let outcome = self.browser.accept();
                self.outcome(outcome)
            }
            Target::Confirm(i) => self.confirm_choose(i),
            Target::Fix(i) => self.hold_fix(i),
            Target::Suggest => self.take_fix(),
            Target::NewFolder => self.start_new_folder(),
            Target::Kind => {
                self.menu = Some(self.menu_rows());
                Action::Redraw
            }
            Target::Back => self
                .browser
                .back()
                .map_or(Action::Redraw, |g| self.listing(g)),
            Target::Forward => self
                .browser
                .forward()
                .map_or(Action::Redraw, |g| self.listing(g)),
            Target::Crumb(i) => match self.crumbs.get(i) {
                Some(c) if c.path != self.browser.dir => {
                    let path = c.path.clone();
                    self.go(path)
                }
                _ => Action::Redraw,
            },
            Target::Place(i) => match self.places.get(i) {
                Some(p) => {
                    let path = p.path.clone();
                    self.go(path)
                }
                None => Action::Redraw,
            },
            Target::Scope(wide) => self.set_scope(wide),
            Target::Recent => self.show_recent(),
            Target::Context => match self.context.take() {
                Some(c) => Action::Bookmark(c.path),
                None => Action::Redraw,
            },
            Target::List => self.set_mode(Mode::List),
            Target::Grid => self.set_mode(Mode::Grid),
            Target::Head(sort) => {
                self.browser.set_sort(sort);
                self.relayout();
                Action::Redraw
            }
            Target::Filter => {
                self.menu = Some(self.menu_rows());
                Action::Redraw
            }
            Target::Menu(i) => {
                self.menu = None;
                self.browser.set_filter(Some(i));
                self.follow_filter();
                self.relayout();
                Action::Redraw
            }
            Target::Hidden => {
                let show = !self.browser.show_hidden;
                self.browser.set_hidden(show);
                if matches!(
                    self.browser.view,
                    crate::files::browser::View::Search { .. }
                ) {
                    // The walk left hidden ones out: search again.
                    return self.run_search();
                }
                self.relayout();
                Action::Redraw
            }
            _ => Action::Redraw,
        }
    }

    pub fn set_mode(&mut self, mode: Mode) -> Action {
        self.mode = mode;
        self.relayout();
        self.reveal_focus();
        Action::Redraw
    }

    /// One wheel step is `dy` (positive: down), with the pointer at `x`.
    pub fn wheel(&mut self, x: f64, dy: f64) -> bool {
        if let Some(c) = self.chooser.as_deref_mut() {
            return c.wheel(dy);
        }
        if x < f64::from(self.layout.sidebar.right()) {
            let to = (self.side_scroll + dy as f32).clamp(0.0, self.side_most);
            let by = to - std::mem::replace(&mut self.side_scroll, to);
            sidebar::shift(&mut self.side, by);
            return by != 0.0;
        }
        let before = self.scroll;
        self.scroll = (self.scroll + dy as f32).clamp(0.0, self.content.max_scroll());
        self.scroll != before
    }

    pub fn go(&mut self, dir: PathBuf) -> Action {
        self.location = None;
        self.search = None;
        let generation = self.browser.go(dir);
        self.listing(generation)
    }

    pub fn listing(&mut self, generation: u64) -> Action {
        self.scroll = 0.0;
        self.last_click = None;
        self.quick = false;
        self.context = None;
        // Back from a search to the folder: the search is over.
        let typed = self
            .search
            .as_ref()
            .is_some_and(|s| !s.field.text.trim().is_empty());
        if typed && self.browser.view == crate::files::browser::View::Folder {
            self.search = None;
        }
        self.relayout();
        Action::List(generation)
    }

    pub fn outcome(&mut self, outcome: Outcome) -> Action {
        match outcome {
            Outcome::Enter(dir) => self.go(dir),
            Outcome::Choose(paths) => Action::Answer(Answer::Files {
                uris: paths.iter().map(|p| uri::from_path(p)).collect(),
            }),
            Outcome::Nothing => Action::Redraw,
        }
    }

    /// After the choice or focus changed: texts, buttons, scrolling.
    pub fn after_choice(&mut self) -> Action {
        self.relayout();
        self.reveal_focus();
        Action::Redraw
    }

    pub fn reveal_focus(&mut self) {
        if let Some(focus) = self.browser.focus {
            self.scroll = self.content.reveal(focus, self.scroll);
        }
    }

    /// The place whose folder is open, for the sidebar.
    pub fn current_place(&self) -> Option<usize> {
        if self.browser.view != crate::files::browser::View::Folder {
            return None;
        }
        self.places.iter().position(|p| p.path == self.browser.dir)
    }

    pub fn home(&self) -> &Path {
        &self.home
    }
}

#[cfg(test)]
#[path = "dialog_tests.rs"]
pub(crate) mod tests;
