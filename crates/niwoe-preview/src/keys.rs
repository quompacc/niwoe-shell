//! What the keys do.

use niwoe_scene::field::Edit;
use niwoe_scene::keys::{Key, Mods};

use crate::app::{Action, App, Kind, State, M};
use crate::card::Answer;
use crate::edit::{Go, Pos};
use crate::file::Stamp;

impl App {
    /// Rows of the text in sight, but for one that stays.
    fn sheet(&self) -> usize {
        let room = self.height - (M.top + M.bottom) as f32;
        ((room / self.line_height()) as usize).max(2) - 1
    }

    pub fn key(&mut self, key: Key, mods: Mods, typed: &str) -> Action {
        let _scale = self.scaled();
        let action = self.key_pressed(key, mods, typed);
        self.sync();
        action
    }

    fn key_pressed(&mut self, key: Key, mods: Mods, typed: &str) -> Action {
        if self.card.is_some() {
            return self.card_key(key, mods);
        }
        self.told = None;
        if mods.ctrl && !mods.alt {
            if let Some(action) = self.command(key, mods) {
                return action;
            }
        }
        if !self.ready() {
            let leave = matches!(key, Key::Escape) && self.state != State::Loading;
            return if leave { Action::Close } else { Action::None };
        }
        if self.model.is_some() {
            return self.solid_key(key, mods);
        }
        if self.search.as_ref().is_some_and(|s| s.on) {
            return self.search_key(key, mods, typed);
        }
        if key == Key::Escape && self.search.is_some() {
            self.search = None;
            return Action::Redraw;
        }
        if self.book.is_some() {
            return self.book_key(key, mods);
        }
        if self.shown {
            return self.page_key(key, mods);
        }
        self.text_key(key, mods, typed)
    }

    /// What Ctrl does everywhere.
    fn command(&mut self, key: Key, mods: Mods) -> Option<Action> {
        let Key::Char(c) = key else { return None };
        let field = self.search.as_ref().is_some_and(|s| s.on);
        Some(match c {
            'w' | 'q' => self.close(),
            _ if !self.ready() => return None,
            _ if self.model.is_some() => return None,
            'p' if self.sheets.is_some() => Action::Print,
            's' if !self.writable() => Action::None,
            '+' | '=' | '-' | '0' if self.sheets.is_some() => self.zoom_key(c),
            's' if mods.shift => Action::SaveAs,
            's' => self.save(),
            'f' => self.find(),
            'e' if self.kind == Kind::Markdown => self.show(!self.shown),
            'v' => Action::Paste,
            'c' | 'x' => {
                let cut = c == 'x';
                if let Some(search) = self.search.as_mut().filter(|s| s.on) {
                    let text = search.field.selected().to_owned();
                    if cut && !text.is_empty() {
                        search.field.insert("");
                        self.look_up();
                    }
                    return Some(copied(text));
                }
                let text = self.picked_text();
                if cut && !self.shown && self.writable() && !text.is_empty() {
                    self.editor.insert("");
                    self.reveal();
                }
                copied(text)
            }
            'a' if self.book.is_some() && !field => {
                self.pick_all_cells();
                Action::Redraw
            }
            'a' if self.shown && !field => {
                if let Some(sheets) = &mut self.sheets {
                    let line = sheets.plain.len().saturating_sub(1);
                    let at = sheets.plain.last().map_or(0, String::len);
                    sheets.picked = (Pos::default(), Pos { line, at });
                    sheets.offered = false;
                    return Some(Action::Redraw);
                }
                let end = self.page.as_ref().map_or(0, |p| p.plain.len());
                self.picked = (0, end);
                Action::Redraw
            }
            _ if self.shown || self.book.is_some() || field => return None,
            'a' => {
                self.editor.select_all();
                Action::Redraw
            }
            'z' if mods.shift => self.back(false),
            'z' => self.back(true),
            'y' => self.back(false),
            'b' if self.kind == Kind::Markdown => self.formatted(|e| e.around("**")),
            'i' if self.kind == Kind::Markdown => self.formatted(|e| e.around("*")),
            _ => return None,
        })
    }

    fn back(&mut self, undo: bool) -> Action {
        let done = if undo {
            self.editor.undo()
        } else {
            self.editor.redo()
        };
        if done {
            self.reveal();
        }
        Action::Redraw
    }

    pub fn formatted(&mut self, change: impl FnOnce(&mut crate::edit::Editor)) -> Action {
        change(&mut self.editor);
        self.reveal();
        Action::Redraw
    }

    fn search_key(&mut self, key: Key, mods: Mods, typed: &str) -> Action {
        match key {
            Key::Escape => {
                self.search = None;
                return Action::Redraw;
            }
            Key::Enter => return self.step(!mods.shift),
            Key::Down => return self.step(true),
            Key::Up => return self.step(false),
            _ => {}
        }
        let Some(search) = &mut self.search else {
            return Action::None;
        };
        match search.field.key(key, mods, typed) {
            Edit::Changed => {
                self.look_up();
                self.nearest();
                Action::Redraw
            }
            Edit::Moved => Action::Redraw,
            Edit::Pass => Action::None,
        }
    }

    fn zoom_key(&mut self, c: char) -> Action {
        let by = match c {
            '-' => Some(1.0 / M.zoom_step),
            '0' => None,
            _ => Some(M.zoom_step),
        };
        self.zoomed(by, self.height / 2.0)
    }

    /// What a key does on the pages of a PDF only.
    fn sheet_key(&mut self, key: Key) -> Option<Action> {
        let sheets = self.sheets.as_mut()?;
        let side = |to: f32| to.clamp(0.0, sheets.reach());
        let step = (M.code_line * M.wheel_rows) as f32;
        Some(match key {
            Key::Left if sheets.reach() > 0.0 => {
                sheets.scroll.0 = side(sheets.scroll.0 - step);
                Action::Redraw
            }
            Key::Right if sheets.reach() > 0.0 => {
                sheets.scroll.0 = side(sheets.scroll.0 + step);
                Action::Redraw
            }
            Key::Left => self.leaf(-1),
            Key::Right => self.leaf(1),
            Key::Char(c @ ('+' | '-' | '0')) => self.zoom_key(c),
            Key::Escape if sheets.offered => {
                sheets.offered = false;
                sheets.picked = Default::default();
                Action::Redraw
            }
            _ => return None,
        })
    }

    fn page_key(&mut self, key: Key, mods: Mods) -> Action {
        if let Some(action) = self.sheet_key(key) {
            return action;
        }
        let line = self.line_height() * M.wheel_rows as f32;
        let sheet = self.sheet() as f32 * self.line_height();
        let down = self.down();
        let to = match key {
            Key::Up => down - line,
            Key::Down => down + line,
            Key::PageUp => down - sheet,
            Key::PageDown => down + sheet,
            Key::Space if mods.shift => down - sheet,
            Key::Space => down + sheet,
            Key::Home => 0.0,
            Key::End => self.depth(),
            Key::Escape => return self.close(),
            _ => return Action::None,
        };
        self.scroll_to(to);
        Action::Redraw
    }

    fn text_key(&mut self, key: Key, mods: Mods, typed: &str) -> Action {
        let sheet = self.sheet();
        let go = match key {
            Key::Left if mods.ctrl => Go::WordLeft,
            Key::Right if mods.ctrl => Go::WordRight,
            Key::Home if mods.ctrl => Go::Start,
            Key::End if mods.ctrl => Go::End,
            Key::Up if mods.ctrl => {
                self.scroll_to(self.down() - self.line_height());
                return Action::Redraw;
            }
            Key::Down if mods.ctrl => {
                self.scroll_to(self.down() + self.line_height());
                return Action::Redraw;
            }
            Key::Left => Go::Left,
            Key::Right => Go::Right,
            Key::Up => Go::Up(1),
            Key::Down => Go::Down(1),
            Key::Home => Go::RowStart,
            Key::End => Go::RowEnd,
            Key::PageUp => Go::Up(sheet),
            Key::PageDown => Go::Down(sheet),
            _ => return self.typed(key, mods, typed),
        };
        self.editor.go(go, mods.shift, &self.wrap);
        self.reveal();
        Action::Redraw
    }

    fn typed(&mut self, key: Key, mods: Mods, typed: &str) -> Action {
        match key {
            Key::BackSpace if mods.ctrl => self.editor.erase(Go::WordLeft, &self.wrap),
            Key::BackSpace => self.editor.erase(Go::Left, &self.wrap),
            Key::Delete if mods.ctrl => self.editor.erase(Go::WordRight, &self.wrap),
            Key::Delete => self.editor.erase(Go::Right, &self.wrap),
            Key::Enter => {
                let lists = self.kind == Kind::Markdown && !mods.shift;
                self.editor.next_line(lists);
            }
            Key::Tab if !mods.ctrl && !mods.alt => self.tab(mods.shift),
            Key::Escape => {
                let caret = self.editor.caret;
                self.editor.put(caret, false);
                return Action::Redraw;
            }
            _ if !mods.ctrl
                && !mods.alt
                && !typed.is_empty()
                && !typed.chars().any(char::is_control) =>
            {
                self.editor.insert(typed);
            }
            _ => return Action::None,
        }
        self.reveal();
        Action::Redraw
    }

    // ---- the question ----

    fn card_key(&mut self, key: Key, mods: Mods) -> Action {
        let Some(card) = &mut self.card else {
            return Action::None;
        };
        let count = card.buttons.len();
        match key {
            Key::Escape => return self.answer(Answer::Cancel),
            Key::Enter | Key::Space => {
                let answer = card.buttons[card.on].0;
                return self.answer(answer);
            }
            Key::Tab if mods.shift => card.on = (card.on + count - 1) % count,
            Key::Tab | Key::Right => card.on = (card.on + 1) % count,
            Key::Left => card.on = (card.on + count - 1) % count,
            _ => return Action::None,
        }
        Action::Redraw
    }

    pub fn answer(&mut self, answer: Answer) -> Action {
        self.card = None;
        match answer {
            Answer::Cancel => Action::Redraw,
            Answer::Discard => Action::Close,
            Answer::Save => self.save_and_close(),
            Answer::Over => {
                self.stamp = self.path.as_deref().and_then(Stamp::of);
                Action::Save
            }
            Answer::Reload => {
                self.give_up = true;
                Action::Load
            }
        }
    }
}

fn copied(text: String) -> Action {
    match text.is_empty() {
        true => Action::Redraw,
        false => Action::Copy(text),
    }
}
