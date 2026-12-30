//! The sheet for another master password or key file: what is typed, where
//! its parts are, and what they do.

use std::path::PathBuf;

use niwoe_i18n::t;
use niwoe_scene::draw::line_height;
use niwoe_scene::keys::{Key, Mods};
use niwoe_scene::kit::Rect;
use niwoe_sys::password;
use zeroize::Zeroizing;

use super::app::{Action, App, State, M};
use super::edit::{Job, Saved};
use super::form::Spot;
use super::new::{pair_wrong, short};
use super::sheet::{Places, Sheet};
use crate::settings::Yubikey;

/// The password so far, the new one, and that once more.
const FIELDS: usize = 3;

pub struct Rekey {
    pub typed: [Zeroizing<String>; FIELDS],
    pub focus: usize,
    /// With the new password from then on.
    pub key_file: Option<PathBuf>,
    pub yubikey: Option<Yubikey>,
    pub error: Option<String>,
}

/// What the thread needs for it.
pub struct NewKey {
    pub current: Zeroizing<String>,
    pub password: Zeroizing<String>,
    pub key_file: Option<PathBuf>,
    pub yubikey: Option<Yubikey>,
}

/// The line below the fields.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Plain,
    Warning,
    Error,
}

impl Rekey {
    pub fn new(key_file: Option<PathBuf>, yubikey: Option<Yubikey>) -> Rekey {
        Rekey {
            typed: std::array::from_fn(|_| password::new()),
            focus: 0,
            key_file,
            yubikey,
            error: None,
        }
    }

    pub fn hint(&self) -> (&str, Tone) {
        match &self.error {
            Some(error) => (error, Tone::Error),
            None if short(&self.typed[1]) => (
                t!("Short. Four or five random words are better."),
                Tone::Warning,
            ),
            None if self.yubikey.is_some() => (
                t!("If the YubiKey is lost, only one with the same secret opens it."),
                Tone::Warning,
            ),
            None if self.key_file.is_some() => {
                let said = t!("Without the key file nobody can open it. Keep a copy.");
                (said, Tone::Plain)
            }
            None => (
                t!("Your other devices ask for the new password then."),
                Tone::Plain,
            ),
        }
    }

    /// The buttons at the key file: another, or none.
    pub fn choices(&self) -> &'static [Spot] {
        match self.key_file {
            Some(_) => &[Spot::KeyNone],
            None => &[Spot::KeyPick, Spot::KeyNew],
        }
    }

    pub fn places(&self, width: i32, height: i32) -> Places {
        let f = |v: i32| v as f32;
        let (pad, gap, small) = (f(M.pad), f(M.gap), f(M.row_pad));
        let w = f(M.make);
        let (title, line) = (line_height(M.title), line_height(M.text));
        let field = f(M.caption + M.field);
        let inside =
            title + 2.0 * field + line + 2.0 * f(M.choice) + f(M.ok) + 4.0 * gap + 2.0 * small;
        let h = inside + 2.0 * pad;
        let x = ((f(width) - w) / 2.0).round();
        let sheet = Rect::new(x, ((f(height) - h) / 2.0).round(), w, h);
        let (x, w) = (x + pad, w - 2.0 * pad);
        let mut y = sheet.y + pad;
        let mut down = |h: f32, gap: f32| {
            let r = Rect::new(x, y, w, h);
            y = r.bottom() + gap;
            r
        };
        let below = |r: Rect| Rect {
            y: r.y + f(M.caption),
            h: f(M.field),
            ..r
        };
        let title = down(title, gap);
        let current = below(down(field, gap));
        let both = below(down(field, small));
        let half = (both.w - small) / 2.0;
        let again = Rect {
            x: both.right() - half,
            w: half,
            ..both
        };
        let mut spots = vec![
            (Spot::Secret(0), current),
            (Spot::Secret(1), Rect { w: half, ..both }),
            (Spot::Secret(2), again),
        ];
        let text = down(line, gap);
        let grade = down(f(M.choice), small);
        let stick = down(f(M.choice), gap);
        let wide = |s: &str| niwoe_ui::measure_text(s, M.text).0 as f32 + 2.0 * f(M.ok_pad);
        // The buttons of a row, from its right end.
        let mut put = |row: Rect, h: f32, inset: f32, all: &[Spot]| {
            let mut end = row.right() - inset;
            for spot in all {
                let w = wide(word(*spot));
                spots.push((*spot, Rect::new(end - w, row.middle() - h / 2.0, w, h)));
                end -= w + small;
            }
        };
        put(grade, f(M.input), f(M.card_pad), self.choices());
        // Beside its switch, and found before the row below it.
        let switch = niwoe_tokens::FileDialog::DEFAULT.toggle_width;
        let inset = f(2 * M.card_pad + switch);
        put(stick, f(M.input), inset, &[Spot::SetUp]);
        put(down(f(M.ok), 0.0), f(M.ok), 0.0, &[Spot::Do, Spot::Back]);
        spots.push((Spot::Stick, stick));
        Places {
            sheet,
            title,
            text,
            grade,
            spots,
        }
    }

    fn write(&mut self, text: &str) {
        for ch in text.chars().filter(|c| !c.is_control()) {
            password::push(&mut self.typed[self.focus], ch);
        }
        self.error = None;
    }
}

pub fn word(spot: Spot) -> &'static str {
    match spot {
        Spot::KeyNew => t!("Create"),
        Spot::KeyPick => t!("Choose"),
        Spot::KeyNone => t!("Remove"),
        Spot::Back => t!("Cancel"),
        Spot::SetUp => t!("Set up"),
        _ => t!("Change"),
    }
}

impl App {
    fn rekeying(&mut self) -> Option<&mut Rekey> {
        match &mut self.state {
            State::Open(o) if !o.busy => match &mut o.sheet {
                Some(Sheet::Key(rekey)) => Some(rekey),
                _ => None,
            },
            _ => None,
        }
    }

    pub fn start_rekey(&mut self) -> Action {
        let key_file = self.settings.key_file.clone();
        let yubikey = self.settings.yubikey;
        if let State::Open(o) = &mut self.state {
            if !o.busy && o.form.is_none() {
                o.sheet = Some(Sheet::Key(Rekey::new(key_file, yubikey)));
            }
        }
        Action::Redraw
    }

    pub(super) fn rekey_spot(&mut self, spot: Spot) -> Action {
        let Some(rekey) = self.rekeying() else {
            return Action::Redraw;
        };
        match spot {
            Spot::Secret(i) => rekey.focus = i,
            Spot::KeyNew => return Action::MakeKey,
            Spot::KeyPick => return Action::PickKey,
            Spot::KeyNone => rekey.key_file = None,
            Spot::Stick => return self.turn_stick(),
            Spot::SetUp => return self.start_setup(),
            Spot::Do => return self.rekey(),
            Spot::Back => self.close_sheet(),
            _ => {}
        }
        Action::Redraw
    }

    /// Everything is right: change it. The sheet stays until that is done.
    fn rekey(&mut self) -> Action {
        let Some(rekey) = self.rekeying() else {
            return Action::None;
        };
        let [current, new, again] = &rekey.typed;
        rekey.error = pair_wrong(new, again).map(Into::into);
        if rekey.error.is_some() {
            return Action::Redraw;
        }
        Action::Save(Job::Key(NewKey {
            current: current.clone(),
            password: new.clone(),
            key_file: rekey.key_file.clone(),
            yubikey: rekey.yubikey,
        }))
    }

    pub(super) fn key_rekey(&mut self, key: Key, mods: Mods, text: &str) -> Action {
        let Some(rekey) = self.rekeying() else {
            return Action::None;
        };
        match key {
            Key::Enter => return self.rekey(),
            Key::Escape => self.close_sheet(),
            Key::Tab => {
                let by = if mods.shift { FIELDS - 1 } else { 1 };
                rekey.focus = (rekey.focus + by) % FIELDS;
            }
            Key::BackSpace => {
                let field = &mut rekey.typed[rekey.focus];
                match mods.ctrl {
                    true => password::clear(field),
                    false => password::backspace(field),
                }
                rekey.error = None;
            }
            _ if mods.ctrl || mods.alt => return Action::None,
            _ => rekey.write(text),
        }
        Action::Redraw
    }

    pub(super) fn paste_rekey(&mut self, line: &str) {
        if let Some(rekey) = self.rekeying() {
            rekey.write(line);
        }
    }

    fn close_sheet(&mut self) {
        if let State::Open(o) = &mut self.state {
            o.sheet = None;
        }
    }

    /// The key file that was chosen or made, for what is asking for one.
    pub fn new_key(&mut self, path: Option<PathBuf>) {
        let Some(path) = path else { return };
        if let Some(rekey) = self.rekeying() {
            rekey.key_file = Some(path);
            rekey.error = None;
        } else if let State::Locked(l) = &mut self.state {
            if let Some(new) = l.new.as_mut().filter(|_| !l.busy) {
                new.key_file = Some(path);
                l.error = None;
            }
        }
    }

    /// The file opens with another key file now, or with none: that is to
    /// be remembered, unless another database was chosen meanwhile.
    pub fn rekeyed(&mut self, saved: &Saved) -> bool {
        let Some((key_file, yubikey)) = &saved.key else {
            return false;
        };
        let same = self.settings.database.as_deref() == Some(saved.vault.path());
        if same {
            self.settings.key_file.clone_from(key_file);
            self.settings.yubikey = *yubikey;
        }
        same
    }

    /// Say what went wrong where a file was asked for.
    pub fn file_trouble(&mut self, said: String) {
        if let Some(rekey) = self.rekeying() {
            rekey.error = Some(said);
        } else if let State::Locked(l) = &mut self.state {
            l.error = Some(said);
        }
    }
}
