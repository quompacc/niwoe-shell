//! A one-line text field: the file name when saving, the name of a new
//! folder. Caret and selection are byte offsets on char boundaries.

use std::cell::Cell;

use super::dialog_keys::{Key, Mods};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Field {
    pub text: String,
    pub caret: usize,
    /// The other end of the selection; equal to `caret` when none.
    pub anchor: usize,
    /// Pixels of the text left of the field's edge, as last drawn.
    pub hidden: Cell<f32>,
}

/// What a key did to the field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Edit {
    /// The text changed.
    Changed,
    /// Only caret or selection moved.
    Moved,
    /// The key is not the field's (Enter, Escape, Tab, Up …).
    Pass,
}

impl Field {
    pub fn new(text: &str) -> Field {
        Field {
            text: text.to_owned(),
            caret: text.len(),
            anchor: text.len(),
            hidden: Cell::default(),
        }
    }

    pub fn selected(&self) -> &str {
        let (a, b) = self.selection();
        &self.text[a..b]
    }

    /// The first byte to draw so that the caret is inside `room` pixels.
    pub fn first(&self, room: f32, size: f32) -> usize {
        let width = |s: &str| niwoe_ui::measure_text(s, size).0 as f32;
        let mut from = 0;
        while from < self.caret && width(&self.text[from..self.caret]) > room {
            from = self.next(from);
        }
        self.hidden.set(width(&self.text[..from]));
        from
    }

    /// The selected range, start first.
    pub fn selection(&self) -> (usize, usize) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn select(&mut self, from: usize, to: usize) {
        self.anchor = from.min(self.text.len());
        self.caret = to.min(self.text.len());
    }

    pub fn select_all(&mut self) {
        self.select(0, self.text.len());
    }

    pub fn set(&mut self, text: &str) {
        *self = Field::new(text);
    }

    /// Replace the selection with `s`.
    pub fn insert(&mut self, s: &str) {
        let (a, b) = self.selection();
        self.text.replace_range(a..b, s);
        self.caret = a + s.len();
        self.anchor = self.caret;
    }

    fn prev(&self, at: usize) -> usize {
        self.text[..at]
            .char_indices()
            .next_back()
            .map_or(0, |(i, _)| i)
    }

    fn next(&self, at: usize) -> usize {
        self.text[at..]
            .chars()
            .next()
            .map_or(at, |c| at + c.len_utf8())
    }

    fn go(&mut self, to: usize, extend: bool) {
        self.caret = to;
        if !extend {
            self.anchor = to;
        }
    }

    /// Put the caret at `x` pixels from the text's start (`size`).
    pub fn click(&mut self, x: f32, size: f32, extend: bool) {
        let x = x + self.hidden.get();
        let mut best = (0usize, x.abs());
        for (i, c) in self.text.char_indices() {
            let end = i + c.len_utf8();
            let w = niwoe_ui::measure_text(&self.text[..end], size).0 as f32;
            if (w - x).abs() < best.1 {
                best = (end, (w - x).abs());
            }
        }
        self.go(best.0, extend);
    }

    pub fn key(&mut self, key: Key, mods: Mods, typed: &str) -> Edit {
        let (a, b) = self.selection();
        match key {
            Key::Left if a != b && !mods.shift => self.go(a, false),
            Key::Right if a != b && !mods.shift => self.go(b, false),
            Key::Left => self.go(self.prev(self.caret), mods.shift),
            Key::Right => self.go(self.next(self.caret), mods.shift),
            Key::Home => self.go(0, mods.shift),
            Key::End => self.go(self.text.len(), mods.shift),
            Key::Char('a') if mods.ctrl => self.select_all(),
            Key::BackSpace | Key::Delete if a != b => {
                self.insert("");
                return Edit::Changed;
            }
            Key::BackSpace if self.caret > 0 => {
                self.anchor = self.prev(self.caret);
                self.insert("");
                return Edit::Changed;
            }
            Key::Delete if self.caret < self.text.len() => {
                self.anchor = self.next(self.caret);
                self.insert("");
                return Edit::Changed;
            }
            Key::BackSpace | Key::Delete => return Edit::Moved,
            Key::Enter | Key::Escape | Key::Tab | Key::Up | Key::Down => return Edit::Pass,
            _ if !mods.ctrl
                && !mods.alt
                && !typed.is_empty()
                && !typed.chars().any(char::is_control) =>
            {
                self.insert(typed);
                return Edit::Changed;
            }
            _ => return Edit::Pass,
        }
        Edit::Moved
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn typing_replaces_the_selection() {
        let none = Mods::default();
        let shift = Mods {
            shift: true,
            ..Mods::default()
        };
        let mut f = Field::new("Bericht.odt");
        f.select(0, 7);
        assert_eq!(f.key(Key::Char('n'), none, "N"), Edit::Changed);
        assert_eq!(f.text, "N.odt");
        f.key(Key::Char('ä'), none, "ä");
        assert_eq!(f.text, "Nä.odt");
        f.key(Key::BackSpace, none, "");
        f.key(Key::End, none, "");
        f.key(Key::Left, shift, "");
        f.key(Key::Left, shift, "");
        assert_eq!(f.selection(), (3, 5));
        f.key(Key::Delete, none, "");
        assert_eq!(f.text, "N.o");
        assert_eq!(f.key(Key::Enter, none, ""), Edit::Pass);
        f.key(Key::Home, none, "");
        f.key(Key::Delete, none, "");
        assert_eq!(f.text, ".o");
    }
}
