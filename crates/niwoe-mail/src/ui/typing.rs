//! What the pages to write on share: a text of many lines, and the keys for
//! the clipboard.

use std::ops::Range;

use niwoe_scene::area;
use niwoe_scene::field::{Edit, Field};
use niwoe_scene::keys::{Key, Mods};
use niwoe_ui::Scale;

/// So many lines go by with a page key.
const LEAF: usize = 12;

/// What a key wants beyond the page.
#[derive(Debug, PartialEq, Eq)]
pub enum Wish {
    None,
    Redraw,
    Leave,
    /// Send the letter, keep the appointment.
    Send,
    Paste,
    Copy(String),
}

/// The text as it was broken last.
#[derive(Default)]
pub struct Broken {
    text: String,
    room: f32,
    scale: Option<Scale>,
    pub lines: Vec<Range<usize>>,
}

impl Broken {
    pub fn fit(&mut self, text: &str, room: f32) {
        let scale = Some(niwoe_ui::scale::current());
        if (self.room, self.scale) != (room, scale) {
            self.lines = area::lines(text, room);
            (self.room, self.scale) = (room, scale);
        } else if self.text != *text {
            self.lines = area::again(text, room, (&self.text, &self.lines));
        } else {
            return;
        }
        text.clone_into(&mut self.text);
    }

    /// A key in the text of many lines.
    pub fn key(&self, field: &mut Field, key: Key, mods: Mods, text: &str) -> Edit {
        let at = (&self.lines[..], self.room);
        let way = match key {
            Key::PageUp => Key::Up,
            Key::PageDown => Key::Down,
            _ => return area::key(field, at, key, mods, text),
        };
        for _ in 0..LEAF {
            area::key(field, at, way, mods, text);
        }
        Edit::Moved
    }
}

/// What is typed or pasted into a line, or into the text.
pub fn plain(text: &str, lines: bool) -> String {
    let text = text.replace("\r\n", "\n").replace('\t', "    ");
    match lines {
        true => text
            .chars()
            .filter(|c| *c == '\n' || !c.is_control())
            .collect(),
        false => {
            let text = text.trim().replace('\n', " ");
            text.chars().filter(|c| !c.is_control()).collect()
        }
    }
}

/// The keys for the clipboard, and whether they changed the field. `None`
/// for every other.
pub fn clip(field: Option<&mut Field>, key: Key, mods: Mods) -> Option<(Wish, bool)> {
    match key {
        Key::Char('v') if mods.ctrl => Some((Wish::Paste, false)),
        Key::Char('c' | 'x') if mods.ctrl => {
            let held = field.as_ref().map_or("", |f| f.selected()).to_owned();
            if held.is_empty() {
                return Some((Wish::None, false));
            }
            let cuts = key == Key::Char('x');
            if let Some(field) = field.filter(|_| cuts) {
                field.insert("");
            }
            Some((Wish::Copy(held), cuts))
        }
        _ => None,
    }
}
