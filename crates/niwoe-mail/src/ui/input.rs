//! What the pointer and the keys do in the window.

use niwoe_mail::store::ListScope;
use niwoe_scene::input::inner;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::scroll;

use super::app::{Action, App, Target, M};
use super::setup::{Draft, Wish};

impl App {
    pub fn moved(&mut self, x: f64, y: f64) -> bool {
        let part = self.at(x, y);
        let other = self.touch.to(part);
        if other {
            self.follow();
        }
        other
    }

    pub fn press(&mut self, x: f64, y: f64, mods: Mods) -> Action {
        self.note = None;
        self.moved(x, y);
        if let Some(doing) = &self.doing {
            if doing.at(x, y).is_none() {
                self.doing = None;
                self.moved(x, y);
                return Action::Redraw;
            }
        }
        self.touch.hold();
        match self.touch.over {
            Target::None if self.doing.is_some() => return Action::None,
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
                self.by_itself = false;
                self.setup = None;
                self.mails.leave();
            }
            Target::All => self.show(ListScope::Unified),
            Target::Shelf(id) => self.show(ListScope::Folder(id)),
            Target::Mail(id) => {
                self.mails.choose(id);
                self.arrange();
            }
            Target::Link(link) => self.follow_link(link, (x as f32, y as f32)),
            Target::Tool(tool) => self.use_tool(tool),
            Target::Do(what) => self.act(what),
            Target::Back => self.mails.close(),
            Target::Again => return Action::Again,
            Target::Anew => return Action::Anew,
            Target::Keep => self.removing = false,
            Target::Remove if !self.removing => self.removing = true,
            Target::Remove => return self.remove(),
            _ => {}
        }
        Action::Redraw
    }

    fn show(&mut self, scope: ListScope) {
        self.removing = false;
        self.setup = None;
        self.by_itself = false;
        self.mails.show(scope);
        self.arrange();
    }

    pub fn wheel(&mut self, steps: f64, x: f64, y: f64) -> bool {
        let way = scroll::way(steps);
        if self.setup.is_some() || self.broken.is_some() {
            return false;
        }
        if let Some(doing) = &mut self.doing {
            return doing.front().wheel(steps) | self.moved(x, y);
        }
        let area = self.side_rows();
        let moved = if x < f64::from(M.side) {
            let height = (self.side().len() as i32 * M.row) as f32;
            self.side_scroll.by(way, area.h, height)
        } else {
            let panes = self.mails.panes(self.width, self.height);
            let mails = &mut self.mails;
            match (panes.list, panes.read) {
                (Some(r), _) if x < f64::from(r.right()) => {
                    let height = mails.list_height();
                    let moved = mails.list.by(way, r.h, height);
                    mails.go_on(r.h);
                    moved
                }
                (_, Some(r)) => {
                    let height = mails.page_height();
                    mails.read.by(way, r.h, height)
                }
                _ => false,
            }
        };
        self.moved(x, y) || moved
    }

    fn remove(&mut self) -> Action {
        self.removing = false;
        if self.account().is_none() {
            return Action::Redraw;
        }
        let gone = self.accounts.all.remove(self.chosen);
        self.states.remove(&gone.id);
        self.mails.shelves.remove(&gone.id);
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
        if self.doing.is_some() {
            return self.menu_key(key);
        }
        if self.shows_mails() && key == Key::Delete {
            return self.delete_key();
        }
        if self.shows_mails() {
            return match self.mails.key(key, self.width, self.height) {
                true => {
                    self.arrange();
                    Action::Redraw
                }
                false => Action::None,
            };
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
