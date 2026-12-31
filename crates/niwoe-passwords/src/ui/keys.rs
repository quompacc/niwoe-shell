//! What the keys do.

use niwoe_i18n::t;
use niwoe_scene::field::{Edit, Field};
use niwoe_scene::keys::{Key, Mods};
use niwoe_sys::password;
use niwoe_vault::fields;

use super::app::{Action, App, State, View, M};
use super::sheet::Sheet;
use crate::tree::{Item, Row};

impl App {
    pub fn key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        if mods.ctrl && key == Key::Char('v') {
            return Action::Paste;
        }
        if mods.ctrl && key == Key::Char('q') {
            return Action::Close;
        }
        match &mut self.state {
            State::Locked(l) if l.new.is_some() => self.key_new(key, mods, text),
            State::Locked(_) if mods.ctrl && key == Key::Char('n') => self.start_new(),
            State::Locked(_) => self.key_locked(key, mods, text),
            State::Open(_) if mods.ctrl && key == Key::Char('l') => Action::Lock,
            State::Open(o) if matches!(o.sheet, Some(Sheet::Key(_))) => {
                self.key_rekey(key, mods, text)
            }
            State::Open(o) if matches!(o.sheet, Some(Sheet::SetUp(_))) => {
                self.key_setup(key, mods, text)
            }
            State::Open(o) if matches!(o.sheet, Some(Sheet::Name(_))) => {
                self.key_name(key, mods, text)
            }
            State::Open(o) if o.sheet.is_some() => self.key_sheet(key),
            State::Open(o) if o.form.is_some() => self.key_form(key, mods, text),
            State::Open(_) => self.key_open(key, mods, text),
        }
    }

    fn key_locked(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        let reopens = self.reopens();
        let State::Locked(l) = &mut self.state else {
            return Action::None;
        };
        if l.busy {
            return Action::None;
        }
        let empty = l.password.is_empty();
        let types = !mods.ctrl && !mods.alt && text.chars().any(|c| !c.is_control());
        if types || key == Key::Escape {
            self.reopen.stop();
        }
        match key {
            Key::Enter if empty && reopens => return Action::AskTouch,
            Key::Enter if self.settings.database.is_none() => return Action::PickDatabase,
            Key::Enter => return self.unlock(),
            Key::Escape => password::clear(&mut l.password),
            Key::BackSpace if mods.ctrl => password::clear(&mut l.password),
            Key::BackSpace => password::backspace(&mut l.password),
            _ if mods.ctrl || mods.alt => return Action::None,
            _ => {
                for ch in text.chars().filter(|c| !c.is_control()) {
                    password::push(&mut l.password, ch);
                }
            }
        }
        Action::Redraw
    }

    fn key_open(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        if mods.ctrl {
            let (field, name) = match key {
                Key::Char('n') => return self.edit(true),
                Key::Char('e') => return self.edit(false),
                Key::Char('f') => {
                    self.typing = true;
                    self.search.select_all();
                    return Action::Redraw;
                }
                // As in KeePassXC.
                Key::Char('b') => (fields::USERNAME, t!("Username")),
                Key::Char('c') if self.search.selected().is_empty() => {
                    (fields::PASSWORD, t!("Password"))
                }
                Key::Char('t') => (fields::OTP, t!("One-time code")),
                _ => ("", ""),
            };
            if !field.is_empty() {
                return self.copy(field, name.into());
            }
        }
        match key {
            Key::Down => return self.step(1),
            Key::Up => return self.step(-1),
            Key::PageDown => return self.scrolled(self.body().h),
            Key::PageUp => return self.scrolled(-self.body().h),
            Key::Enter => {
                // What was found first.
                if !self.search.text.trim().is_empty() {
                    if let State::Open(o) = &self.state {
                        let entry = |r: &Row| matches!(r.item, Item::Entry(_));
                        if let Some(i) = o.rows.iter().position(entry) {
                            return self.choose(i);
                        }
                    }
                }
                return Action::None;
            }
            Key::Escape if !self.search.text.is_empty() => {
                self.search = Field::default();
                self.refresh();
                return Action::Redraw;
            }
            _ => {}
        }
        // Typing searches, wherever the pointer was.
        match self.search.key(key, mods, text) {
            Edit::Changed => {
                self.typing = true;
                if let State::Open(o) = &mut self.state {
                    o.side_scroll = 0.0;
                }
                self.refresh();
            }
            Edit::Moved => {}
            Edit::Pass => return Action::None,
        }
        Action::Redraw
    }

    /// To the next entry or folder in the rows, or the one before.
    fn step(&mut self, by: isize) -> Action {
        let State::Open(o) = &self.state else {
            return Action::None;
        };
        let view = |r: &Row| match r.item {
            Item::All => Some(View::All),
            Item::Due => Some(View::Due),
            Item::Entry(id) => Some(View::Entry(id)),
            Item::Group(id) => Some(View::Folder(id)),
            Item::Trash(_) | Item::Renew => None,
        };
        let stops: Vec<(usize, View)> = o
            .rows
            .iter()
            .enumerate()
            .filter_map(|(i, r)| Some((i, view(r)?)))
            .collect();
        let at = stops.iter().position(|s| s.1 == o.view);
        let to = match at {
            Some(at) => at.checked_add_signed(by),
            None => Some(0),
        };
        let Some((row, view)) = to.and_then(|to| stops.get(to)).copied() else {
            return Action::None;
        };
        self.show(view);
        let area = self.side_rows();
        if let State::Open(o) = &mut self.state {
            let top = row as f32 * M.row as f32;
            let bottom = top + M.row as f32;
            o.side_scroll = o.side_scroll.max(bottom - area.h).min(top);
        }
        Action::Redraw
    }

    fn scrolled(&mut self, by: f32) -> Action {
        if let State::Open(o) = &mut self.state {
            o.scroll += by;
        }
        self.arrange();
        Action::Redraw
    }
}
