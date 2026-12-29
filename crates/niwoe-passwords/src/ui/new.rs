//! Making a new database: what is typed and chosen, and where that is.

use std::path::PathBuf;

use niwoe_i18n::t;
use niwoe_scene::draw::line_height;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_sys::password;
use niwoe_vault::cipher::Manual;
use zeroize::Zeroizing;

use super::app::{Action, App, State, Target, M};
use super::card::file_name;

/// Fewer letters than this can be tried out one after the other.
const SHORT: usize = 12;

/// Whether a password that was begun is too short to be good.
pub fn short(typed: &str) -> bool {
    (1..SHORT).contains(&typed.chars().count())
}

/// What stands in the way of a new master password.
pub fn pair_wrong(first: &str, again: &str) -> Option<&'static str> {
    if first.is_empty() {
        return Some(t!("Choose a master password first"));
    }
    (first != again).then(|| t!("The two passwords are not the same"))
}

/// A part of the card.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// The master password, and once more.
    Password(usize),
    Recommended,
    Manual,
    /// The value before, or the next one, of a row.
    Less(usize),
    More(usize),
    Back,
    Make,
}

pub struct Draft {
    pub passwords: [Zeroizing<String>; 2],
    pub focus: usize,
    pub manual: Option<Manual>,
    pub key_file: Option<PathBuf>,
}

pub struct Places {
    pub title: Rect,
    /// Below the passwords: what to know, or what is wrong.
    pub hint: Rect,
    /// The rows of values, or a word that there is nothing to do.
    pub list: Rect,
    pub parts: Vec<(Part, Rect)>,
}

pub const ROWS: usize = 6;
/// The row of the key file.
const KEY: usize = 5;

/// The value after `now` in `all`, or before it.
fn next<T: Copy + PartialEq>(all: &[T], now: T, more: bool) -> T {
    let at = all.iter().position(|v| *v == now).unwrap_or(0);
    let to = if more { at + 1 } else { at.saturating_sub(1) };
    all[to.min(all.len() - 1)]
}

impl Draft {
    pub fn new() -> Draft {
        Draft {
            passwords: [password::new(), password::new()],
            focus: 0,
            manual: None,
            key_file: None,
        }
    }

    /// What is chosen by hand: a name and its value.
    pub fn rows(&self) -> [(&'static str, String); ROWS] {
        let m = self.manual.unwrap_or_default();
        let cipher = if m.chacha20 { "ChaCha20" } else { "AES-256" };
        let kdf = if m.argon2d { "Argon2d" } else { "Argon2id" };
        let key = match &self.key_file {
            Some(path) => file_name(path),
            None => t!("None##file").into(),
        };
        [
            (t!("Encryption"), cipher.into()),
            (t!("Key derivation"), kdf.into()),
            (t!("Memory"), format!("{} MB", m.memory)),
            (t!("Time to open"), format!("{} s", m.seconds)),
            (t!("Threads"), m.lanes.to_string()),
            (t!("Key file"), key),
        ]
    }

    fn change(&mut self, row: usize, more: bool) {
        let Some(m) = &mut self.manual else { return };
        match row {
            0 => m.chacha20 = more,
            1 => m.argon2d = more,
            2 => m.memory = next(&Manual::MEMORY, m.memory, more),
            3 => m.seconds = next(&Manual::SECONDS, m.seconds, more),
            4 => m.lanes = next(&Manual::LANES, m.lanes, more),
            _ => {}
        }
    }

    /// Whether there is another value on that side.
    pub fn can(&self, row: usize, more: bool) -> bool {
        let m = self.manual.unwrap_or_default();
        match row {
            0 => m.chacha20 != more,
            1 => m.argon2d != more,
            2 => next(&Manual::MEMORY, m.memory, more) != m.memory,
            3 => next(&Manual::SECONDS, m.seconds, more) != m.seconds,
            4 => next(&Manual::LANES, m.lanes, more) != m.lanes,
            // Another, or to make one or have none.
            _ => true,
        }
    }

    /// What stands in the way of making it.
    pub fn wrong(&self) -> Option<&'static str> {
        let [first, again] = &self.passwords;
        pair_wrong(first, again)
    }

    pub fn hint(&self) -> (&'static str, bool) {
        match short(&self.passwords[0]) {
            true => (t!("Short. Four or five random words are better."), true),
            false => (t!("Nobody can recover it, not even NIWOE."), false),
        }
    }

    pub fn places(&self, width: i32, height: i32) -> Places {
        let f = |v: i32| v as f32;
        let (gap, small) = (f(M.gap), f(M.row_pad));
        let (title, line) = (line_height(M.title), line_height(M.text));
        let w = f(M.make);
        let list = ROWS as f32 * f(M.fact);
        let choice = f(M.choice);
        let labels = 2.0 * f(M.caption);
        let h = title + labels + f(M.field) + line + choice + list + f(M.ok) + 5.0 * gap;
        let x = ((f(width) - w) / 2.0).round();
        let mut y = ((f(height) - h) / 2.0).round().max(f(M.side_pad));
        let mut down = |h: f32, gap: f32| {
            let r = Rect::new(x, y, w, h);
            y += h + gap;
            r
        };
        let halves = |r: Rect| {
            let w = (r.w - small) / 2.0;
            [
                Rect { w, ..r },
                Rect {
                    x: r.x + w + small,
                    w,
                    ..r
                },
            ]
        };
        let title = down(title, gap + f(M.caption));
        let [first, again] = halves(down(f(M.field), small / 2.0));
        let hint = down(line, gap + f(M.caption));
        let [easy, hand] = halves(down(choice, gap / 2.0));
        let list = down(list, gap);
        let mut parts = vec![
            (Part::Password(0), first),
            (Part::Password(1), again),
            (Part::Recommended, easy),
            (Part::Manual, hand),
        ];
        if self.manual.is_some() {
            for i in 0..ROWS {
                let r = Draft::row(list, i);
                let size = r.h;
                let more = Rect::new(r.right() - size, r.y, size, size);
                let less = Rect {
                    x: r.right() - f(M.value),
                    ..more
                };
                parts.extend([(Part::Less(i), less), (Part::More(i), more)]);
            }
        }
        let r = down(f(M.ok), 0.0);
        let wide = |s: &str| niwoe_ui::measure_text(s, M.text).0 as f32 + 2.0 * f(M.ok_pad);
        let w = wide(t!("Create"));
        let make = Rect {
            x: r.right() - w,
            w,
            ..r
        };
        let w = wide(t!("Cancel"));
        let back = Rect {
            x: make.x - small - w,
            w,
            ..r
        };
        parts.extend([(Part::Make, make), (Part::Back, back)]);
        Places {
            title,
            hint,
            list,
            parts,
        }
    }

    pub fn row(list: Rect, i: usize) -> Rect {
        let h = M.fact as f32;
        Rect::new(list.x, list.y + i as f32 * h, list.w, h)
    }

    pub fn at(&self, width: i32, height: i32, x: f64, y: f64) -> Target {
        let parts = self.places(width, height).parts;
        let hit = parts.iter().find(|(_, r)| r.contains(x, y));
        // Free ground still moves the window.
        hit.map_or(Target::Ground, |(part, _)| Target::Make(*part))
    }
}

impl App {
    fn making(&mut self) -> Option<&mut Draft> {
        match &mut self.state {
            State::Locked(l) if !l.busy => l.new.as_mut(),
            _ => None,
        }
    }

    pub fn start_new(&mut self) -> Action {
        if let State::Locked(l) = &mut self.state {
            if !l.busy {
                password::clear(&mut l.password);
                l.error = None;
                l.new = Some(Draft::new());
            }
        }
        Action::Redraw
    }

    pub(super) fn press_new(&mut self, part: Part) -> Action {
        if let (Some(new), Part::Password(i)) = (self.making(), part) {
            new.focus = i;
        }
        Action::Redraw
    }

    pub(super) fn release_new(&mut self, part: Part) -> Action {
        let Some(new) = self.making() else {
            return Action::Redraw;
        };
        match part {
            Part::Recommended => {
                new.manual = None;
                new.key_file = None;
            }
            Part::Manual => new.manual = new.manual.or(Some(Manual::default())),
            Part::More(KEY) => return Action::PickKey,
            Part::Less(KEY) if new.key_file.is_none() => return Action::MakeKey,
            Part::Less(KEY) => new.key_file = None,
            Part::Less(i) => new.change(i, false),
            Part::More(i) => new.change(i, true),
            Part::Back => self.leave_new(),
            Part::Make => return self.make(),
            Part::Password(_) => {}
        }
        Action::Redraw
    }

    fn leave_new(&mut self) {
        if let State::Locked(l) = &mut self.state {
            l.new = None;
            l.error = None;
        }
    }

    /// Everything is right: ask where it shall be.
    fn make(&mut self) -> Action {
        let State::Locked(l) = &mut self.state else {
            return Action::None;
        };
        let Some(new) = &l.new else {
            return Action::None;
        };
        l.error = new.wrong().map(Into::into);
        match l.error {
            Some(_) => Action::Redraw,
            None => Action::PickPlace,
        }
    }

    pub(super) fn key_new(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        if self.making().is_none() {
            return Action::None;
        }
        match key {
            Key::Enter => return self.make(),
            Key::Escape => {
                self.leave_new();
                return Action::Redraw;
            }
            _ => {}
        }
        let Some(new) = self.making() else {
            return Action::None;
        };
        let field = &mut new.passwords[new.focus];
        match key {
            Key::Tab => new.focus = 1 - new.focus,
            Key::BackSpace if mods.ctrl => password::clear(field),
            Key::BackSpace => password::backspace(field),
            _ if mods.ctrl || mods.alt => return Action::None,
            _ => {
                for ch in text.chars().filter(|c| !c.is_control()) {
                    password::push(field, ch);
                }
            }
        }
        if let State::Locked(l) = &mut self.state {
            l.error = None;
        }
        Action::Redraw
    }
}
