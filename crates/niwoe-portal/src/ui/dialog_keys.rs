//! The keyboard in the "Öffnen" dialog (draft board 01 hints): arrows,
//! Page/Home/End move the focus (Shift extends, Ctrl moves alone), Enter
//! opens, Backspace or Alt+Up go up, Alt+Left/Right go back and forward,
//! Ctrl+L types a place, Ctrl+H shows hidden files, Ctrl+A chooses all,
//! Ctrl+1/2 switch list and grid, Escape cancels.

use std::path::PathBuf;

use super::content::{Mode, Step};
use super::dialog::{Action, Dialog};
use crate::portal::Answer;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
    Escape,
    BackSpace,
    Delete,
    Tab,
    Space,
    /// A key that types this (lower case for letters).
    Char(char),
    Other,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

impl Dialog {
    /// A key press; `text` is what it types (empty for none).
    pub fn key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        if self.placeholder.is_some() {
            return match key {
                Key::Escape => Action::Answer(Answer::Cancelled),
                _ => Action::None,
            };
        }
        // Shift and the like arrive as keys of their own.
        if key == Key::Other && text.is_empty() {
            return Action::None;
        }
        if self.confirm.is_some() {
            return self.confirm_key(key, mods);
        }
        if self.context.take().is_some() && key == Key::Escape {
            return Action::Redraw;
        }
        if self.quick {
            match key {
                Key::Space | Key::Escape => {
                    self.quick = false;
                    return Action::Redraw;
                }
                // The arrows go on to the next file with the view open.
                Key::Up | Key::Down | Key::Left | Key::Right => {}
                _ => return Action::None,
            }
        }
        if self.menu.is_some() {
            return self.menu_key(key);
        }
        if self.location.is_some() {
            return self.location_key(key, mods, text);
        }
        if self.new_folder.is_some() {
            return self.new_folder_key(key, mods, text);
        }
        if let Some(action) = self.search_key(key, mods, text) {
            return action;
        }
        if key == Key::Char('n') && mods.ctrl && mods.shift && self.purpose.makes_folders() {
            return self.start_new_folder();
        }
        let save = self.purpose == super::dialog::Purpose::Save;
        if save && self.name_focus && !(mods.ctrl && key == Key::Char('l')) {
            return self.name_key(key, mods, text);
        }
        if save && key == Key::Tab {
            self.name_focus = true;
            return Action::Redraw;
        }
        let step = |step| Some(step);
        let moved = match key {
            Key::Up if mods.alt => return self.up(),
            Key::Left if mods.alt => return self.activate(super::layout::Target::Back),
            Key::Right if mods.alt => return self.activate(super::layout::Target::Forward),
            Key::Up => step(Step::Up),
            Key::Down => step(Step::Down),
            Key::Left => step(Step::Left),
            Key::Right => step(Step::Right),
            Key::PageUp => step(Step::PageUp),
            Key::PageDown => step(Step::PageDown),
            Key::Home => step(Step::Home),
            Key::End => step(Step::End),
            _ => None,
        };
        if let Some(step) = moved {
            if let Some(to) = self.content.step(self.browser.focus, step) {
                self.browser.focus_to(to, mods.shift, mods.ctrl);
            }
            return self.after_choice();
        }
        match key {
            Key::Escape => Action::Answer(Answer::Cancelled),
            Key::Enter if save => match self.browser.focused() {
                Some(e) if e.dir => {
                    let path = e.path_in(&self.browser.dir);
                    self.go(path)
                }
                _ => self.save(),
            },
            Key::Enter if mods.ctrl && self.saving() => self.save(),
            Key::Enter => match self.browser.focus {
                Some(vis) if !mods.ctrl => {
                    let outcome = self.browser.open(vis);
                    self.outcome(outcome)
                }
                _ => self.activate(super::layout::Target::Accept),
            },
            Key::BackSpace => self.up(),
            Key::Space if mods.ctrl => {
                self.browser.toggle_focused();
                self.after_choice()
            }
            Key::Space => {
                // The large view of the focused file.
                self.quick = self.browser.focused().is_some_and(|e| !e.dir);
                Action::Redraw
            }
            Key::Char('l') if mods.ctrl => {
                let mut path = self.browser.dir.to_string_lossy().into_owned();
                if !path.ends_with('/') {
                    path.push('/');
                }
                self.location = Some(path);
                self.location_all = true;
                Action::Redraw
            }
            Key::Char('h') if mods.ctrl => self.activate(super::layout::Target::Hidden),
            Key::Char('f') if mods.ctrl => self.start_search(""),
            Key::Char('d') if mods.ctrl => self.toggle_bookmark(),
            Key::Char('a') if mods.ctrl => {
                self.browser.select_all();
                self.after_choice()
            }
            Key::Char('1') if mods.ctrl => self.set_mode(Mode::List),
            Key::Char('2') if mods.ctrl => self.set_mode(Mode::Grid),
            // Typing a path starts the place field, as in GTK.
            Key::Char('/' | '~') if !mods.ctrl && !mods.alt => {
                self.location = Some(text.to_owned());
                self.location_all = false;
                Action::Redraw
            }
            // Typing a name searches for it, as in GTK.
            _ if self.searches()
                && !mods.ctrl
                && !mods.alt
                && !text.trim().is_empty()
                && !text.chars().any(char::is_control) =>
            {
                self.start_search(text)
            }
            _ => Action::None,
        }
    }

    fn up(&mut self) -> Action {
        match self.browser.up() {
            Some(generation) => self.listing(generation),
            None => Action::None,
        }
    }

    fn menu_key(&mut self, key: Key) -> Action {
        let n = self.browser.filters.len();
        let current = self.browser.filter.unwrap_or(0);
        let pick = match key {
            Key::Escape => {
                self.menu = None;
                return Action::Redraw;
            }
            Key::Enter | Key::Space => {
                self.menu = None;
                return Action::Redraw;
            }
            Key::Up => current.saturating_sub(1),
            Key::Down => (current + 1).min(n.saturating_sub(1)),
            _ => return Action::None,
        };
        self.browser.set_filter(Some(pick));
        self.follow_filter();
        self.relayout();
        Action::Redraw
    }

    fn location_key(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        let Some(typed) = self.location.as_mut() else {
            return Action::None;
        };
        let all = std::mem::take(&mut self.location_all);
        match key {
            Key::Char('a') if mods.ctrl => {
                self.location_all = true;
                Action::Redraw
            }
            Key::BackSpace if all => {
                typed.clear();
                Action::Redraw
            }
            Key::Escape => {
                self.location = None;
                Action::Redraw
            }
            Key::BackSpace => {
                typed.pop();
                Action::Redraw
            }
            Key::Enter => {
                let path = self.typed_path();
                if path.is_dir() {
                    self.go(path)
                } else if path.is_file() && !self.browser.folders_only {
                    self.location = None;
                    self.outcome(crate::files::browser::Outcome::Choose(vec![path]))
                } else {
                    Action::None
                }
            }
            _ if !mods.ctrl
                && !mods.alt
                && !text.is_empty()
                && !text.chars().any(char::is_control) =>
            {
                if all {
                    typed.clear();
                }
                typed.push_str(text);
                Action::Redraw
            }
            _ => Action::None,
        }
    }

    /// The typed place as a path: `~` is home, a relative one starts in
    /// the open folder.
    pub fn typed_path(&self) -> PathBuf {
        let typed = self.location.as_deref().unwrap_or("").trim();
        if typed == "~" {
            return self.home().to_path_buf();
        }
        if let Some(rest) = typed.strip_prefix("~/") {
            return self.home().join(rest);
        }
        if typed.starts_with('/') {
            return PathBuf::from(typed);
        }
        self.browser.dir.join(typed)
    }
}
