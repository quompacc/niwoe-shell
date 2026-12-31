//! The files and pictures of the open mail.

use niwoe_i18n::t;
use niwoe_mail::letter::file_name;
use niwoe_mail::post::Taken;
use niwoe_scene::kit::Rect;

use super::app::App;
use super::mails::{Mails, Open, Want};
use super::page::Look;

impl Mails {
    /// The file under this point of the window, and whether at its button.
    pub fn file_at(&self, x: f64, y: f64, pane: Rect) -> Option<(usize, bool)> {
        match &self.open {
            Some(Open::Here(_, page)) if pane.contains(x, y) => {
                page.file_at(x as f32 - pane.x, y as f32 - pane.y + self.read.0)
            }
            _ => None,
        }
    }

    /// Whether the button `look` of the mail is here.
    pub fn button_at(&self, look: Look, x: f64, y: f64, pane: Rect) -> bool {
        let load = match &self.open {
            Some(Open::Here(_, page)) => page.button(look),
            _ => None,
        };
        let y_in = y - f64::from(pane.y) + f64::from(self.read.0);
        pane.contains(x, y) && load.is_some_and(|r| r.contains(x - f64::from(pane.x), y_in))
    }

    pub fn take_file(&mut self, i: usize, keep: bool) {
        let Some(Open::Here(mail, _)) = &self.open else {
            return;
        };
        let Some(file) = mail.attachments.get(i) else {
            return;
        };
        self.wants.push(match keep {
            true => Want::Keep(mail.id, file.part, file_name(&file.name)),
            false => Want::Show(mail.id, file.part),
        });
    }
}

impl App {
    pub fn taken(&mut self, taken: Taken) {
        match taken {
            Taken::Shown(path) => self.mails.wants.push(Want::Start(path)),
            Taken::OnlyKept(mail, part, name) => {
                self.mails.wants.push(Want::Keep(mail, part, name));
            }
            Taken::Kept => {}
            Taken::Away => self.note = Some(t!("The mail could not be fetched.")),
            Taken::NoRoom => self.note = Some(t!("The file could not be saved.")),
        }
    }
}
