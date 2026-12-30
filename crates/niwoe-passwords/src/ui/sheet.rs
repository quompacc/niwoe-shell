//! What stands before the window and wants an answer: making a password,
//! and the question before something goes for ever.

use niwoe_i18n::t;
use niwoe_scene::draw::line_height;
use niwoe_scene::kit::Rect;
use niwoe_vault::generate::{self, Letters};
use niwoe_vault::{EntryId, GroupId};
use zeroize::Zeroizing;

use super::app::M;
use super::folders::{name_field, Naming};
use super::form::Spot;
use super::rekey::{self, Rekey};
use super::setup::Setup;

const SHORTEST: usize = generate::SHORTEST;
/// Longer ones many pages do not take.
const LONGEST: usize = 64;

pub enum Sheet {
    Make(Recipe),
    Forget(EntryId),
    ForgetFolder(GroupId),
    /// Another name for a folder.
    Name(Naming),
    /// To the encryption NIWOE recommends now.
    Renew,
    /// Another master password or key file.
    Key(Rekey),
    /// A YubiKey gets a secret.
    SetUp(Box<Setup>),
}

/// How passwords are made, kept while the window is there.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Taste {
    pub length: usize,
    pub letters: Letters,
}

impl Default for Taste {
    fn default() -> Self {
        Taste {
            length: 20,
            letters: Letters::default(),
        }
    }
}

pub struct Recipe {
    pub taste: Taste,
    pub made: Zeroizing<String>,
}

pub const KINDS: [&str; 4] = ["A–Z", "a–z", "0–9", "!#%"];

/// How good a password is, by the bits of chance in it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Grade {
    Weak,
    Good,
    Strong,
}

impl Recipe {
    pub fn new(taste: Taste) -> Recipe {
        let mut recipe = Recipe {
            taste,
            made: Zeroizing::default(),
        };
        recipe.again();
        recipe
    }

    pub fn again(&mut self) {
        let Taste { length, letters } = self.taste;
        self.made = generate::password(length, letters).unwrap_or_default();
    }

    pub fn kinds(&self) -> [bool; 4] {
        let l = self.taste.letters;
        [l.upper, l.lower, l.digits, l.signs]
    }

    /// Take a kind of letters or leave it out; one always stays.
    pub fn toggle(&mut self, i: usize) {
        let mut kinds = self.kinds();
        kinds[i] = !kinds[i];
        if kinds == [false; 4] {
            return;
        }
        let [upper, lower, digits, signs] = kinds;
        self.taste.letters = Letters {
            upper,
            lower,
            digits,
            signs,
        };
        self.again();
    }

    pub fn share(&self) -> f32 {
        (self.taste.length - SHORTEST) as f32 / (LONGEST - SHORTEST) as f32
    }

    pub fn set_length(&mut self, length: usize) {
        let length = length.clamp(SHORTEST, LONGEST);
        if length != self.taste.length {
            self.taste.length = length;
            self.again();
        }
    }

    pub fn slide(&mut self, share: f32) {
        let more = share.clamp(0.0, 1.0) * (LONGEST - SHORTEST) as f32;
        self.set_length(SHORTEST + more.round() as usize);
    }

    pub fn bits(&self) -> f64 {
        generate::bits(self.taste.length, self.taste.letters)
    }

    pub fn grade(&self) -> Grade {
        match self.bits() {
            b if b < 60.0 => Grade::Weak,
            b if b < 100.0 => Grade::Good,
            _ => Grade::Strong,
        }
    }
}

/// Where the parts of a sheet are.
pub struct Places {
    pub sheet: Rect,
    pub title: Rect,
    /// The password, or what is asked.
    pub text: Rect,
    /// How good it is, in words and as a bar below.
    pub grade: Rect,
    pub spots: Vec<(Spot, Rect)>,
}

/// The words on the buttons: to leave, and to do it.
pub fn words(sheet: &Sheet) -> (&'static str, &'static str) {
    match sheet {
        Sheet::Make(_) => (t!("Cancel"), t!("Use##password")),
        Sheet::Forget(_) | Sheet::ForgetFolder(_) => (t!("Cancel"), t!("Delete")),
        Sheet::Name(_) => (t!("Cancel"), t!("Rename")),
        Sheet::Renew => (t!("Cancel"), t!("Renew")),
        // These two draw their own.
        Sheet::Key(_) | Sheet::SetUp(_) => (rekey::word(Spot::Back), rekey::word(Spot::Do)),
    }
}

impl Sheet {
    pub fn places(&self, width: i32, height: i32) -> Places {
        if let Sheet::Key(rekey) = self {
            return rekey.places(width, height);
        }
        if let Sheet::SetUp(setup) = self {
            return setup.places(width, height);
        }
        let f = |v: i32| v as f32;
        let (pad, gap) = (f(M.pad), f(M.gap));
        let w = f(M.sheet);
        let (title, line) = (line_height(M.title), line_height(M.text));
        let makes = matches!(self, Sheet::Make(_));
        let text = match self {
            Sheet::Make(_) => f(M.choice),
            Sheet::Name(_) => f(M.input) + f(M.row_pad) + line,
            _ => 2.0 * line,
        };
        let grade = 2.0 * line;
        let slider = line + f(M.input);
        let inside = match makes {
            true => title + text + grade + slider + f(M.field) + f(M.ok) + 5.0 * gap,
            false => title + text + f(M.ok) + 2.0 * gap,
        };
        let h = inside + 2.0 * pad;
        let x = ((f(width) - w) / 2.0).round();
        let sheet = Rect::new(x, ((f(height) - h) / 2.0).round(), w, h);
        let (x, w) = (x + pad, w - 2.0 * pad);
        let mut y = sheet.y + pad;
        let mut next = |h: f32| {
            let r = Rect::new(x, y, w, h);
            y = r.bottom() + gap;
            r
        };
        let mut spots = Vec::new();
        let (title, text) = (next(title), next(text));
        let mut grade_at = Rect::default();
        if let Sheet::Name(_) = self {
            spots.push((Spot::NewName, name_field(text)));
        }
        if makes {
            let size = f(M.button);
            let again = Rect::new(
                text.right() - f(M.side_pad) - size,
                text.middle() - size / 2.0,
                size,
                size,
            );
            spots.push((Spot::Again, again));
            grade_at = next(grade);
            let r = next(slider);
            spots.push((
                Spot::Length,
                Rect {
                    y: r.y + line,
                    h: r.h - line,
                    ..r
                },
            ));
            let r = next(f(M.field));
            let gap = f(M.side_pad);
            let w = (r.w - 3.0 * gap) / 4.0;
            for i in 0..4 {
                let x = r.x + i as f32 * (w + gap);
                spots.push((Spot::Letters(i), Rect { x, w, ..r }));
            }
        }
        let r = next(f(M.ok));
        let (back, does) = words(self);
        let wide = |s: &str| niwoe_ui::measure_text(s, M.text).0 as f32 + 2.0 * f(M.ok_pad);
        let does = Rect {
            x: r.right() - wide(does),
            w: wide(does),
            ..r
        };
        let w = wide(back);
        let back = Rect {
            x: does.x - f(M.row_pad) - w,
            w,
            ..r
        };
        let spot = if makes { Spot::Take } else { Spot::Do };
        spots.extend([(spot, does), (Spot::Back, back)]);
        Places {
            sheet,
            title,
            text,
            grade: grade_at,
            spots,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn one_kind_of_letters_always_stays() {
        let mut r = Recipe::new(Taste::default());
        assert_eq!((r.made.len(), r.grade()), (20, Grade::Strong));
        for i in 0..4 {
            r.toggle(i);
        }
        assert_eq!(r.kinds(), [false, false, false, true]);
        assert!(r.made.chars().all(|c| !c.is_alphanumeric()));
        r.slide(-1.0);
        assert_eq!((r.made.len(), r.grade()), (SHORTEST, Grade::Weak));
        r.slide(1.0);
        assert_eq!((r.made.len(), r.share()), (LONGEST, 1.0));
    }
}
