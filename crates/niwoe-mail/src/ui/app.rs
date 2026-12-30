//! What the window shows and what a press does, without Wayland.

use std::collections::HashMap;

use niwoe_i18n::t;
use niwoe_mail::accounts::{Account, Accounts};
use niwoe_mail::address::Address;
use niwoe_mail::post::{News, Shut, State};
use niwoe_mail::server::Setup;
use niwoe_mail::sync::Connection;
use niwoe_scene::input::{button_width, inner};
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_scene::touch::Touch;
use niwoe_scene::window::{self, Button, Buttons};
use niwoe_tokens::{Input, Mail};

use super::place::{places, Places};
use super::setup::{Draft, Part, Wish};

pub const M: Mail = Mail::DEFAULT;

/// A part of the window the pointer can be on.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Target {
    #[default]
    None,
    /// Free ground: moves the window.
    Ground,
    Frame(Button),
    Account(usize),
    Add,
    /// Take the account away; asked once more, then done.
    Remove,
    Keep,
    /// Try once more what does not work.
    Again,
    /// Fetch all mail anew: what is here cannot be opened.
    Anew,
    Setup(Part),
}

#[derive(Debug, PartialEq, Eq)]
pub enum Action {
    None,
    Redraw,
    Close,
    Move,
    Frame(Button),
    Paste,
    Find(Address),
    Try(Box<Setup>, Address),
    Again,
    Anew,
    /// Its password is to be forgotten.
    Removed(u32),
}

pub struct App {
    pub width: i32,
    pub height: i32,
    pub frame: Buttons,
    pub accounts: Accounts,
    /// Why the file of the accounts cannot be read: then nothing is
    /// written over it.
    pub broken: Option<String>,
    /// How the accounts are doing, by their number.
    pub states: HashMap<u32, State>,
    /// Why no mail is fetched at all.
    pub shut: Option<Shut>,
    pub chosen: usize,
    pub removing: bool,
    pub setup: Option<Draft>,
    pub touch: Touch<Target>,
}

impl App {
    pub fn new(accounts: Result<Accounts, String>) -> App {
        let (accounts, broken) = match accounts {
            Ok(accounts) => (accounts, None),
            Err(e) => (Accounts::default(), Some(e)),
        };
        let first = accounts.all.is_empty() && broken.is_none();
        App {
            width: M.width,
            height: M.height,
            frame: Buttons::default(),
            accounts,
            broken,
            states: HashMap::new(),
            shut: None,
            chosen: 0,
            removing: false,
            setup: first.then(Draft::new),
            touch: Touch::default(),
        }
    }

    pub fn resize(&mut self, width: i32, height: i32) {
        (self.width, self.height) = (width, height);
    }

    pub fn account(&self) -> Option<&Account> {
        self.accounts.all.get(self.chosen)
    }

    /// The account that was set up.
    pub fn added(&mut self, account: Account) {
        self.accounts.add(account);
        self.chosen = self.accounts.all.len() - 1;
        self.setup = None;
        self.removing = false;
    }

    /// The file could not be written: the card is there again and says so.
    pub fn unsaved(&mut self) {
        self.chosen = 0;
        let mut draft = Draft::new();
        draft.error = Some(t!("The account could not be saved").into());
        self.setup = Some(draft);
    }

    pub fn heard(&mut self, news: News) {
        match news {
            News::Open => self.shut = None,
            News::Shut(why) => self.shut = Some(why),
            News::Account(id, state) => {
                self.states.insert(id, state);
            }
        }
    }

    pub fn state(&self) -> Option<&State> {
        self.states.get(&self.account()?.id)
    }

    // ---- where things are ----

    /// Of the account that is being set up.
    pub fn places(&self) -> Option<Places> {
        let draft = self.setup.as_ref()?;
        let first = self.accounts.all.is_empty();
        Some(places(draft, first, self.width, self.height))
    }

    pub fn row(&self, i: usize) -> Rect {
        let (pad, h) = (M.side_pad as f32, M.row as f32);
        let w = (M.side - 2 * M.side_pad) as f32;
        Rect::new(pad, M.head as f32 + i as f32 * h, w, h)
    }

    pub fn add_row(&self) -> Rect {
        let r = self.row(0);
        let y = self.height as f32 - r.x - r.h;
        Rect { y, ..r }
    }

    /// Beside the accounts, below the window's buttons.
    pub fn body(&self) -> Rect {
        let pad = M.pad as f32;
        let (x, y) = (M.side as f32 + pad, M.head as f32);
        Rect::new(
            x,
            y,
            self.width as f32 - x - pad,
            self.height as f32 - y - pad,
        )
    }

    pub fn servers(&self) -> Rect {
        let body = self.body();
        let y = body.y + self.title_height();
        let w = body.w.min(M.card as f32);
        Rect::new(body.x, y, w, 2.0 * M.server as f32)
    }

    fn title_height(&self) -> f32 {
        let line = niwoe_scene::draw::line_height;
        line(M.title) + line(M.text) + (M.gap + M.gap_small) as f32
    }

    /// Where it says what removing means.
    pub fn removing_note(&self) -> Rect {
        let r = self.servers();
        let h = niwoe_scene::draw::line_height(M.text);
        Rect::new(r.x, r.bottom() + M.gap as f32, r.w, h)
    }

    /// The buttons under an account.
    pub fn buttons(&self) -> Vec<(Target, &'static str, Rect)> {
        let r = self.removing_note();
        let away = [Connection::Offline, Connection::Rejected];
        let stuck = match self.shut {
            Some(Shut::Key) => Some((Target::Anew, t!("Fetch everything again"))),
            Some(Shut::Newer) => None,
            Some(_) => Some((Target::Again, t!("Try again"))),
            None => (self.state().is_some_and(|s| away.contains(&s.connection)))
                .then(|| (Target::Again, t!("Try again"))),
        };
        let words = match self.removing {
            // Removing keeps its place: the other one goes away by itself,
            // and a second click must not land on what moved up.
            false => std::iter::once((Target::Remove, t!("Remove account")))
                .chain(stuck)
                .collect(),
            true => vec![(Target::Remove, t!("Remove")), (Target::Keep, t!("Cancel"))],
        };
        let mut x = r.x;
        let y = match self.removing {
            true => r.bottom() + M.gap as f32,
            false => r.y,
        };
        let place = |(target, word)| {
            let w = button_width(word);
            let at = Rect::new(x, y, w, Input::DEFAULT.button as f32);
            x += w + M.gap_small as f32;
            (target, word, at)
        };
        words.into_iter().map(place).collect()
    }

    fn at(&self, x: f64, y: f64) -> Target {
        if let Some(button) = window::at(self.frame, self.width as f32, x, y) {
            return Target::Frame(button);
        }
        if let Some(places) = self.places() {
            let hit = places.parts.iter().find(|(_, r)| r.contains(x, y));
            return hit.map_or(Target::Ground, |(part, _)| Target::Setup(*part));
        }
        if self.broken.is_some() {
            return Target::Ground;
        }
        if self.add_row().contains(x, y) {
            return Target::Add;
        }
        let rows = 0..self.accounts.all.len();
        if let Some(i) = rows.into_iter().find(|i| self.row(*i).contains(x, y)) {
            return Target::Account(i);
        }
        let buttons = self.account().map(|_| self.buttons()).unwrap_or_default();
        let hit = buttons.iter().find(|(_, _, r)| r.contains(x, y));
        hit.map_or(Target::Ground, |(target, _, _)| *target)
    }

    /// Whether the pointer is over something to write in.
    pub fn over_text(&self) -> bool {
        let writes = |part| {
            matches!(
                part,
                Part::Address | Part::Host(_) | Part::Port(_) | Part::User(_) | Part::Password
            )
        };
        matches!(self.touch.over, Target::Setup(part) if writes(part))
    }

    // ---- input ----

    pub fn moved(&mut self, x: f64, y: f64) -> bool {
        let part = self.at(x, y);
        self.touch.to(part)
    }

    pub fn press(&mut self, x: f64, y: f64, mods: Mods) -> Action {
        self.moved(x, y);
        self.touch.hold();
        match self.touch.over {
            Target::Ground | Target::None => return Action::Move,
            Target::Setup(part) if self.over_text() => {
                let places = self.places();
                let known = |a: &str| self.accounts.has(a);
                let Some(draft) = self.setup.as_mut().filter(|d| !d.busy()) else {
                    return Action::None;
                };
                draft.press(part, known);
                let r = places.and_then(|p| p.parts.into_iter().find(|(p, _)| *p == part));
                if let (Some((_, r)), Some(field)) = (r, draft.field(part)) {
                    field.click(x as f32 - inner(r).x, M.text, mods.shift);
                }
            }
            _ => {}
        }
        Action::Redraw
    }

    pub fn release(&mut self, x: f64, y: f64) -> Action {
        let Some(pressed) = self.touch.let_go(self.at(x, y)) else {
            return Action::Redraw;
        };
        match pressed {
            Target::Frame(button) => return Action::Frame(button),
            Target::Setup(_) if self.over_text() => {}
            Target::Setup(part) => {
                let known = |a: &str| self.accounts.has(a);
                let wish = self.setup.as_mut().map(|d| d.press(part, known));
                return self.wished(wish);
            }
            Target::Add => self.setup = Some(Draft::new()),
            Target::Account(i) => {
                self.chosen = i;
                self.removing = false;
            }
            Target::Again => return Action::Again,
            Target::Anew => return Action::Anew,
            Target::Keep => self.removing = false,
            Target::Remove if !self.removing => self.removing = true,
            Target::Remove => return self.remove(),
            _ => {}
        }
        Action::Redraw
    }

    fn remove(&mut self) -> Action {
        self.removing = false;
        if self.account().is_none() {
            return Action::Redraw;
        }
        let gone = self.accounts.all.remove(self.chosen);
        self.states.remove(&gone.id);
        self.chosen = self.chosen.saturating_sub(1);
        if self.accounts.all.is_empty() {
            self.setup = Some(Draft::new());
        }
        Action::Removed(gone.id)
    }

    fn wished(&mut self, wish: Option<Wish>) -> Action {
        match wish {
            None | Some(Wish::None) => Action::None,
            Some(Wish::Redraw) => Action::Redraw,
            Some(Wish::Find(address)) => Action::Find(address),
            Some(Wish::Try(setup, address)) => Action::Try(setup, address),
            Some(Wish::Leave) => {
                // The first account is needed: the card stays.
                if !self.accounts.all.is_empty() {
                    self.setup = None;
                }
                Action::Redraw
            }
        }
    }

    pub fn key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        if mods.ctrl && key == Key::Char('q') {
            return Action::Close;
        }
        let known = |a: &str| self.accounts.has(a);
        if let Some(draft) = &mut self.setup {
            if mods.ctrl && key == Key::Char('v') {
                return Action::Paste;
            }
            let wish = draft.key(key, mods, text, known);
            return self.wished(Some(wish));
        }
        let last = self.accounts.all.len().saturating_sub(1);
        match key {
            Key::Escape if self.removing => self.removing = false,
            Key::Up => self.chosen = self.chosen.saturating_sub(1),
            Key::Down => self.chosen = (self.chosen + 1).min(last),
            _ => return Action::None,
        }
        if key != Key::Escape {
            self.removing = false;
        }
        Action::Redraw
    }
}
