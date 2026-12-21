//! The dialog as "Öffnen mit": pointer, keys and wheel go to the
//! [`Chooser`](super::chooser::Chooser) instead of the files.

use super::dialog::{Action, Dialog, DOUBLE_CLICK_MS};
use super::dialog_keys::Key;
use super::layout::Target;
use crate::portal::Answer;

impl Dialog {
    pub(super) fn chooser_hit(&self, x: f64, y: f64) -> Target {
        let Some(c) = self.chooser.as_deref() else {
            return Target::None;
        };
        let l = &self.layout;
        if l.close.contains(x, y) {
            Target::Close
        } else if c.cancel.contains(x, y) {
            Target::Cancel
        } else if c.accept.contains(x, y) {
            Target::Accept
        } else if (y as f32) < l.title.h {
            Target::TitleBar
        } else {
            c.hit(x, y)
        }
    }

    pub(super) fn chooser_press(&mut self, x: f64, y: f64, time: u32) -> Action {
        let target = self.chooser_hit(x, y);
        let last = self.last_click;
        let Some(c) = self.chooser.as_deref_mut() else {
            return Action::None;
        };
        match target {
            Target::TitleBar => Action::Move,
            Target::App(i) => {
                let double =
                    last.is_some_and(|(at, t)| at == i && time.wrapping_sub(t) < DOUBLE_CLICK_MS);
                c.selected = Some(i);
                // "Trotzdem öffnen mit" has no "Öffnen": one click opens.
                let direct = c.data.as_ref().is_some_and(|d| !d.any());
                if double || direct {
                    self.last_click = None;
                    return c.answer().map_or(Action::Redraw, Action::Answer);
                }
                self.last_click = Some((i, time));
                Action::Redraw
            }
            Target::None => Action::None,
            other => {
                self.pressed = other;
                Action::Redraw
            }
        }
    }

    pub(super) fn chooser_activate(&mut self, target: Target) -> Action {
        let Some(c) = self.chooser.as_deref_mut() else {
            return Action::None;
        };
        match target {
            Target::Close | Target::Cancel => Action::Answer(Answer::Cancelled),
            Target::Accept => c.answer().map_or(Action::None, Action::Answer),
            Target::Always => {
                c.always = !c.always;
                Action::Redraw
            }
            Target::ShowAll => {
                c.show_all = true;
                let (w, h) = (self.layout.width, self.layout.height);
                c.place(w, h);
                Action::Redraw
            }
            Target::Offer(i) => c.install(i),
            Target::StoreLink => {
                let query = c.store_query();
                Action::Store(niwoe_ctl::Command::StoreSearch(query))
            }
            _ => Action::None,
        }
    }

    pub(super) fn chooser_key(&mut self, key: Key) -> Action {
        match self.chooser.as_deref_mut() {
            Some(c) => c.key(key),
            None => Action::None,
        }
    }
}
