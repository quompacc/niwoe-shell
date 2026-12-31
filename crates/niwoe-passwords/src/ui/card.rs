//! The card that opens a database: where its parts are and what its
//! buttons say.

use std::path::{Path, PathBuf};

use niwoe_i18n::t;
use niwoe_scene::kit::Rect;

use super::app::{App, State, Target, M};
use super::stick;

/// The card that opens a database, in the middle of the window.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Card {
    pub title: Rect,
    pub password: Rect,
    pub key_file: Rect,
    pub stick: Rect,
    pub reopen: Rect,
    pub error: Rect,
    pub other: Rect,
    /// To make one, at the other end.
    pub new: Rect,
    pub unlock: Rect,
}

pub fn file_name(path: &Path) -> String {
    let name = path.file_name().unwrap_or(path.as_os_str());
    name.to_string_lossy().into_owned()
}

/// The words on the buttons of the card.
pub fn card_words(database: Option<&PathBuf>, busy: bool) -> (&'static str, &'static str) {
    match database {
        None => ("", t!("Choose file")),
        Some(_) if busy => (t!("Other file"), t!("Opening …")),
        Some(_) => (t!("Other file"), t!("Unlock")),
    }
}

impl Card {
    pub fn new(app: &App) -> Card {
        let f = |v: i32| v as f32;
        let (w, gap) = (f(M.unlock), f(M.gap));
        let title_h = niwoe_scene::draw::line_height(M.title)
            + niwoe_scene::draw::line_height(M.text)
            + f(M.row_pad);
        let some = app.settings.database.is_some();
        let label = if some { f(M.caption) } else { 0.0 };
        let field = if some { f(M.field) } else { 0.0 };
        let choice = if some { f(M.choice) } else { 0.0 };
        let error = f(M.caption + M.row_pad);
        let small = if some { f(M.row_pad) } else { 0.0 };
        let choices = 3.0 * choice + 2.0 * small;
        let parts = [title_h, label + field, choices, error, f(M.ok)];
        let height: f32 = parts.iter().sum::<f32>() + gap * 3.0;
        let x = ((f(app.width) - w) / 2.0).round();
        let mut y = ((f(app.height) - height) / 2.0).round().max(f(M.head));
        let title = Rect::new(x, y, w, title_h);
        y += title_h + gap;
        let password = Rect::new(x, y + label, w, field);
        y += label + field + if some { gap } else { 0.0 };
        let key_file = Rect::new(x, y, w, choice);
        let stick = Rect {
            y: y + choice + small,
            ..key_file
        };
        let reopen = Rect {
            y: stick.y + choice + small,
            ..key_file
        };
        y += choices;
        let error = Rect::new(x, y, w, error);
        y += error.h + gap;
        let busy = matches!(&app.state, State::Locked(l) if l.busy);
        let (other, open) = card_words(app.settings.database.as_ref(), busy);
        let wide = |s: &str| niwoe_ui::measure_text(s, M.text).0 as f32 + 2.0 * f(M.ok_pad);
        let open_w = wide(open);
        let unlock = Rect::new(x + w - open_w, y, open_w, f(M.ok));
        let other_w = if other.is_empty() { 0.0 } else { wide(other) };
        let other = Rect::new(unlock.x - f(M.row_pad) - other_w, y, other_w, f(M.ok));
        Card {
            title,
            password,
            key_file,
            stick,
            reopen,
            error,
            other,
            new: Rect::new(x, y, wide(t!("New database")), f(M.ok)),
            unlock: if some { unlock } else { Rect::default() },
        }
        .without(some, unlock)
    }

    /// With no database yet the one button chooses it.
    fn without(self, some: bool, only: Rect) -> Card {
        match some {
            true => self,
            false => Card {
                other: only,
                ..self
            },
        }
    }

    pub fn at(&self, x: f64, y: f64) -> Target {
        let parts = [
            (self.password, Target::Password),
            (self.key_file, Target::KeyFile),
            (self.stick, Target::Stick),
            (self.reopen, Target::Reopen),
            (self.other, Target::Other),
            (self.new, Target::New),
            (self.unlock, Target::Unlock),
        ];
        let hit = parts.into_iter().find(|(r, _)| r.contains(x, y));
        hit.map_or(Target::Ground, |(_, target)| target)
    }
}

impl App {
    /// The database could not be opened.
    pub fn failed(&mut self, error: &niwoe_vault::Error) {
        use niwoe_vault::Error as E;
        let State::Locked(locked) = &mut self.state else {
            return;
        };
        locked.busy = false;
        locked.error = Some(match error {
            E::WrongKey => match (&self.settings.key_file, self.settings.yubikey) {
                (None, None) => t!("The password is wrong"),
                (Some(_), None) => t!("Password or key file is wrong"),
                (None, Some(_)) => t!("Password or YubiKey is wrong"),
                _ => t!("Password, key file or YubiKey is wrong"),
            }
            .into(),
            E::Stick(e) => stick::trouble(e).into(),
            E::OldFormat => t!("Its format is too old for a YubiKey").into(),
            E::Io(e) if e.kind() == std::io::ErrorKind::NotFound => {
                t!("The file is not there").into()
            }
            E::Io(e) => t!("The file cannot be read: {error}", error = e),
            E::TooMuch => t!("Opening it would overload the computer").into(),
            _ => t!("This is no KeePass database, or it is damaged").into(),
        });
    }
}
