//! What the window shows and what input does to it. No drawing, no
//! Wayland.

use std::collections::HashSet;

use niwoe_scene::field::Field;
use niwoe_scene::keys::Mods;
use niwoe_scene::kit::Rect;
use niwoe_scene::window::{self, Button, Buttons};
use niwoe_sys::{local_time, password};
use niwoe_tokens::Passwords;
use niwoe_vault::{fields, otp, EntryId, GroupId, Vault};
use zeroize::Zeroizing;

use super::card::Card;
use super::edit::Job;
use super::form::{Form, Spot};
use super::new::{Draft, Part};
use super::page::Page;
use super::reopen::Reopen;
use super::sheet::{Sheet, Taste};
use crate::settings::{Settings, Yubikey};
use crate::tree::{self, Item, Kind, Line, Row};

pub const M: Passwords = Passwords::DEFAULT;

/// A part of the window the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    None,
    /// Free ground: moves the window.
    Ground,
    Frame(Button),
    Search,
    Row(usize),
    Lock,
    /// An entry in the list in the middle.
    Item(usize),
    /// The buttons of a line.
    Show(usize),
    Web(usize),
    Copy(usize),
    // In the head.
    /// A step of the way to what is shown.
    Step(usize),
    New,
    Edit,
    Delete,
    /// Take a folder out of the bin.
    Restore,
    Rekey,
    /// A part of the form or of a sheet.
    Form(Spot),
    /// A part of the card for a new database.
    Make(Part),
    /// On the card that opens a database.
    Password,
    KeyFile,
    Stick,
    Other,
    Reopen,
    Unlock,
}

pub enum Action {
    None,
    Redraw,
    Close,
    Move,
    Frame(Button),
    /// The text and what it is called.
    Copy(Zeroizing<String>, Box<str>),
    Paste,
    Web(String),
    Unlock,
    Lock,
    PickDatabase,
    AskTouch,
    /// The settings changed.
    Keep,
    PickKey,
    MakeKey,
    FindStick,
    SetUpStick(super::setup::Store),
    PickPlace,
    Save(Job),
    /// Say it at the lower edge.
    Tell(String),
}

/// Before a database is open.
pub struct Locked {
    pub password: Zeroizing<String>,
    pub busy: bool,
    pub error: Option<String>,
    /// A new database instead of one that is there.
    pub new: Option<Draft>,
}

impl Locked {
    pub fn new() -> Locked {
        Locked {
            password: password::new(),
            busy: false,
            error: None,
            new: None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum View {
    All,
    Due,
    Folder(GroupId),
    Entry(EntryId),
}

pub struct Open {
    pub vault: Vault,
    pub closed: HashSet<GroupId>,
    pub rows: Vec<Row>,
    pub view: View,
    /// Entries of the list in the middle.
    pub items: Vec<EntryId>,
    /// Lines whose value is shown, by name.
    pub shown: HashSet<Box<str>>,
    pub page: Page,
    /// The entry is being changed, or a new one is made.
    pub form: Option<Form>,
    pub sheet: Option<Sheet>,
    /// A change is on its way to the file: until then no other.
    pub busy: bool,
    /// Its encryption is old: NIWOE offers a better one.
    pub weak: bool,
    pub side_scroll: f32,
    pub scroll: f32,
}

pub enum State {
    Locked(Locked),
    Open(Box<Open>),
}

pub struct App {
    pub width: i32,
    pub height: i32,
    pub frame: Buttons,
    pub settings: Settings,
    pub state: State,
    pub search: Field,
    pub typing: bool,
    pub hover: Target,
    pub pressed: Target,
    pub told: Option<String>,
    /// YubiKeys that would answer, once looked for, and whether that is
    /// going on.
    pub sticks: Vec<Yubikey>,
    pub finding: bool,
    /// One waits to be touched.
    pub touch: bool,
    pub reopen: Reopen,
    pub taste: Taste,
    /// Seconds since 1970, for the codes.
    pub now: u64,
}

impl App {
    pub fn new(settings: Settings) -> App {
        App {
            width: M.width,
            height: M.height,
            frame: Buttons::default(),
            settings,
            state: State::Locked(Locked::new()),
            search: Field::default(),
            typing: false,
            hover: Target::None,
            pressed: Target::None,
            told: None,
            sticks: Vec::new(),
            finding: false,
            touch: false,
            reopen: Reopen::default(),
            taste: Taste::default(),
            now: 0,
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        (self.width, self.height) = (width, height);
        self.arrange();
    }

    pub fn open(&mut self, vault: Vault) {
        let (closed, weak) = (tree::closed(vault.db()), vault.is_weak());
        self.search = Field::default();
        self.typing = true;
        self.state = State::Open(Box::new(Open {
            vault,
            closed,
            rows: Vec::new(),
            view: View::All,
            items: Vec::new(),
            shown: HashSet::new(),
            page: Page::default(),
            form: None,
            sheet: None,
            busy: false,
            weak,
            side_scroll: 0.0,
            scroll: 0.0,
        }));
        self.refresh();
    }

    /// Forget everything of the database. Whether one was open.
    pub fn lock(&mut self) -> bool {
        self.search = Field::default();
        self.hover = Target::None;
        self.pressed = Target::None;
        self.told = None;
        let was = std::mem::replace(&mut self.state, State::Locked(Locked::new()));
        matches!(was, State::Open(_))
    }

    /// What is shown is worked out anew, after the search or the view
    /// changed.
    pub fn refresh(&mut self) {
        let State::Open(o) = &mut self.state else {
            return;
        };
        let db = o.vault.db();
        o.rows = tree::rows(db, &o.closed, &self.search.text);
        if o.weak && self.search.text.trim().is_empty() {
            let first = |r: &Row| !matches!(r.item, Item::All | Item::Due);
            let at = o.rows.iter().position(first).unwrap_or(o.rows.len());
            o.rows.insert(at, tree::renew());
        }
        o.items = match o.view {
            View::All => tree::all(db),
            View::Due => tree::all_due(db),
            View::Folder(id) => tree::inside(db, id),
            View::Entry(_) => Vec::new(),
        };
        self.arrange();
    }

    pub fn arrange(&mut self) {
        let (body, side) = (self.body(), self.side_rows());
        let State::Open(o) = &mut self.state else {
            return;
        };
        let height = match (&mut o.form, o.view) {
            (Some(form), _) => {
                form.arrange(body);
                form.height
            }
            (None, View::Entry(id)) => {
                o.page = match o.vault.db().entry(id) {
                    Some(entry) => Page::new(&entry, body),
                    None => Page::default(),
                };
                o.page.height
            }
            _ => o.items.len() as f32 * M.item as f32 + M.pad as f32,
        };
        o.scroll = o.scroll.clamp(0.0, (height - body.h).max(0.0));
        let rows = o.rows.len() as f32 * M.row as f32;
        o.side_scroll = o.side_scroll.clamp(0.0, (rows - side.h).max(0.0));
    }

    pub fn show(&mut self, view: View) {
        if let State::Open(o) = &mut self.state {
            o.view = view;
            o.shown.clear();
            o.scroll = 0.0;
        }
        self.refresh();
    }

    // ---- where things are ----

    pub fn search_field(&self) -> Rect {
        let pad = M.side_pad as f32;
        let w = (M.side - 2 * M.side_pad) as f32;
        Rect::new(pad, pad, w, M.search as f32)
    }

    pub fn lock_row(&self) -> Rect {
        let pad = M.side_pad as f32;
        let y = self.height as f32 - pad - M.search as f32;
        Rect::new(pad, y, self.search_field().w, M.search as f32)
    }

    /// The rows between the search and "Sperren".
    pub fn side_rows(&self) -> Rect {
        let search = self.search_field();
        let y = search.bottom() + M.row_pad as f32;
        let h = self.lock_row().y - M.side_pad as f32 - y;
        Rect::new(search.x, y, search.w, h)
    }

    pub fn row(&self, i: usize, scroll: f32) -> Rect {
        let area = self.side_rows();
        let y = area.y + i as f32 * M.row as f32 - scroll;
        Rect::new(area.x, y, area.w, M.row as f32)
    }

    /// Below the head, beside the rows.
    pub fn body(&self) -> Rect {
        let (x, y) = (M.side as f32, M.head as f32);
        Rect::new(x, y, self.width as f32 - x, self.height as f32 - y)
    }

    pub fn item(&self, i: usize, scroll: f32) -> Rect {
        let body = self.body();
        let pad = M.pad as f32;
        let y = body.y + i as f32 * M.item as f32 - scroll;
        // The signs stand under the name in the head.
        let inset = M.row_pad as f32;
        Rect::new(
            body.x + pad - inset,
            y,
            body.w - 2.0 * (pad - inset),
            M.item as f32,
        )
    }

    pub fn card(&self) -> Card {
        Card::new(self)
    }

    fn at(&self, x: f64, y: f64) -> Target {
        if let Some(button) = window::at(self.frame, self.width as f32, x, y) {
            return Target::Frame(button);
        }
        match &self.state {
            State::Locked(l) => match &l.new {
                Some(new) => new.at(self.width, self.height, x, y),
                None => self.card().at(x, y),
            },
            State::Open(o) => self.at_open(o, x, y),
        }
    }

    fn at_open(&self, o: &Open, x: f64, y: f64) -> Target {
        if o.sheet.is_none() {
            if let Some((target, _)) = self.tools().iter().find(|t| t.1.contains(x, y)) {
                return *target;
            }
            if let Some(i) = self.crumb_at(x, y) {
                return Target::Step(i);
            }
        }
        if let Some(target) = self.at_form(o, x, y) {
            return target;
        }
        if x < f64::from(M.side) {
            if self.search_field().contains(x, y) {
                return Target::Search;
            }
            if self.lock_row().contains(x, y) {
                return Target::Lock;
            }
            let rows = 0..o.rows.len();
            let hit = |i: &usize| self.row(*i, o.side_scroll).contains(x, y);
            let inside = self.side_rows().contains(x, y);
            return match rows.into_iter().find(hit).filter(|_| inside) {
                Some(i) => Target::Row(i),
                None => Target::Ground,
            };
        }
        if !self.body().contains(x, y) {
            return Target::Ground;
        }
        match o.view {
            View::Entry(_) => o.page.at(x, y + f64::from(o.scroll)),
            _ => (0..o.items.len())
                .find(|i| self.item(*i, o.scroll).contains(x, y))
                .map_or(Target::Ground, Target::Item),
        }
    }

    // ---- input ----

    pub fn moved(&mut self, x: f64, y: f64) -> bool {
        // What is held stays held, wherever the pointer goes.
        if self.pressed == Target::Form(Spot::Length) {
            self.slide(x);
            return true;
        }
        let hover = self.at(x, y);
        hover != std::mem::replace(&mut self.hover, hover)
    }

    pub fn left(&mut self) -> bool {
        self.pressed = Target::None;
        std::mem::take(&mut self.hover) != Target::None
    }

    pub fn press(&mut self, x: f64, y: f64, mods: Mods) -> Action {
        self.moved(x, y);
        self.pressed = self.hover;
        match self.hover {
            Target::Ground | Target::None => Action::Move,
            Target::Form(spot) => self.press_form(spot, x, y, mods),
            Target::Make(part) => self.press_new(part),
            Target::Search => {
                if !self.leave() {
                    return self.stay();
                }
                self.arrange();
                self.typing = true;
                let r = Self::field_text(self.search_field());
                self.search.click(x as f32 - r.x, M.text, mods.shift);
                Action::Redraw
            }
            _ => Action::Redraw,
        }
    }

    /// Where the text of the search field lies in it.
    pub fn field_text(area: Rect) -> Rect {
        let before = 2.0 * M.row_pad as f32 + M.icon as f32;
        let w = area.w - before - M.row_pad as f32;
        Rect::new(area.x + before, area.y, w, area.h)
    }

    pub fn release(&mut self, x: f64, y: f64) -> Action {
        let pressed = std::mem::take(&mut self.pressed);
        self.moved(x, y);
        if pressed != self.hover {
            return Action::Redraw;
        }
        match pressed {
            Target::Frame(Button::Close) => Action::Close,
            Target::Frame(button) => Action::Frame(button),
            Target::Step(i) => self.take_step(i),
            Target::Row(i) if self.on_arrow(i, x) => self.toggle(i),
            Target::Row(i) => self.choose(i),
            Target::Item(i) => {
                if let State::Open(o) = &self.state {
                    if let Some(id) = o.items.get(i).copied() {
                        self.show(View::Entry(id));
                    }
                }
                Action::Redraw
            }
            Target::Lock => Action::Lock,
            Target::New if matches!(self.state, State::Locked(_)) => self.start_new(),
            Target::New => self.edit(true),
            Target::Make(part) => self.release_new(part),
            Target::Edit => self.edit(false),
            Target::Delete => self.delete(),
            Target::Restore => self.restore(),
            Target::Rekey => self.start_rekey(),
            Target::Form(spot) => self.release_form(spot),
            Target::Show(i) => {
                if let (Some(line), State::Open(o)) = (self.line(i), &mut self.state) {
                    if !o.shown.remove(&line.field) {
                        o.shown.insert(line.field);
                    }
                }
                Action::Redraw
            }
            Target::Copy(i) => match self.line(i) {
                Some(line) => self.copy(&line.field, line.name),
                None => Action::None,
            },
            Target::Web(i) => match self.line(i).and_then(|l| self.value(&l.field)) {
                Some(address) => tree::web(&address).map_or(Action::None, Action::Web),
                None => Action::None,
            },
            Target::KeyFile => match self.settings.key_file.take() {
                Some(_) => Action::Redraw,
                None => Action::PickKey,
            },
            Target::Stick => self.turn_stick(),
            Target::Reopen => self.turn_reopen(),
            Target::Other => Action::PickDatabase,
            Target::Unlock => match &self.state {
                State::Locked(l) if l.password.is_empty() && self.reopens() => Action::AskTouch,
                _ => self.unlock(),
            },
            _ => Action::Redraw,
        }
    }

    fn line(&self, i: usize) -> Option<Line> {
        match &self.state {
            State::Open(o) => o.page.lines.get(i).map(|(line, _)| line.clone()),
            State::Locked(_) => None,
        }
    }

    /// The value of a field of the open entry; of the one-time code its
    /// digits now.
    pub fn value(&self, field: &str) -> Option<Zeroizing<String>> {
        let State::Open(o) = &self.state else {
            return None;
        };
        let View::Entry(id) = o.view else { return None };
        let entry = o.vault.db().entry(id)?;
        if field == fields::OTP {
            if let Some(code) = otp::code(&entry, self.now) {
                return Some(code.digits);
            }
        }
        let value = entry.get(field).filter(|v| !v.is_empty())?;
        Some(Zeroizing::new(value.to_owned()))
    }

    pub fn copy(&mut self, field: &str, name: Box<str>) -> Action {
        // Not a code that has just run out.
        self.now = local_time::unix_now().max(0) as u64;
        match self.value(field) {
            Some(value) => Action::Copy(value, name),
            None => Action::None,
        }
    }

    /// Whether a one-time code is in sight, so the seconds count.
    pub fn counts(&self) -> bool {
        match &self.state {
            State::Open(o) => o.page_shown().any(|(l, _)| l.kind == Kind::Code),
            State::Locked(_) => false,
        }
    }

    pub fn unlock(&mut self) -> Action {
        let ready = self.settings.database.is_some();
        match &mut self.state {
            State::Locked(l) if ready && !l.busy => {
                l.busy = true;
                l.error = None;
                Action::Unlock
            }
            _ => Action::None,
        }
    }

    pub fn pasted(&mut self, text: &str) {
        let all = text;
        let text = text.lines().next().unwrap_or_default();
        match &mut self.state {
            State::Locked(l) if !l.busy => {
                let field = match &mut l.new {
                    Some(new) => &mut new.passwords[new.focus],
                    None => &mut l.password,
                };
                for ch in text.chars().filter(|c| !c.is_control()) {
                    password::push(field, ch);
                }
            }
            State::Open(o) if o.sheet.is_some() => {
                self.paste_rekey(text);
                self.paste_name(text);
                self.paste_setup(text);
            }
            State::Open(o) if o.form.is_some() => self.paste_form(all),
            State::Open(_) if self.typing => {
                self.search.insert(text);
                self.refresh();
            }
            _ => {}
        }
    }

    pub fn wheel(&mut self, steps: f64, x: f64, y: f64) -> bool {
        let State::Open(o) = &mut self.state else {
            return false;
        };
        let by = niwoe_scene::scroll::way(steps);
        let before = (o.side_scroll, o.scroll);
        match x < f64::from(M.side) {
            true => o.side_scroll += by,
            false => o.scroll += by,
        }
        self.arrange();
        let moved = match &self.state {
            State::Open(o) => (o.side_scroll, o.scroll) != before,
            State::Locked(_) => false,
        };
        self.moved(x, y) || moved
    }
}

impl Open {
    /// The lines of the open entry; none while a list shows.
    pub fn page_shown(&self) -> impl Iterator<Item = &(Line, Rect)> {
        let entry = matches!(self.view, View::Entry(_)) && self.form.is_none();
        self.page.lines.iter().filter(move |_| entry)
    }
}
