//! The buttons in the head.

use niwoe_i18n::t;
use niwoe_scene::kit::Rect;
use niwoe_vault::folders::{in_bin, is_fixed};

use super::app::{App, State, Target, View, M};
use super::edit;
use super::form::Spot;

impl App {
    /// The buttons in the head, from the right.
    pub fn tools(&self) -> Vec<(Target, Rect)> {
        let State::Open(o) = &self.state else {
            return Vec::new();
        };
        let gap = M.row_pad as f32;
        let mut end = self.frame.start(self.width) as f32 - gap;
        let mut out = Vec::new();
        let mut put = |target, w: f32, h: f32, gap: f32| {
            let r = Rect::new(end - w, (M.head as f32 - h) / 2.0, w, h);
            out.push((target, r));
            end = r.x - gap;
        };
        if o.form.is_some() {
            for (spot, word) in [
                (Spot::Save, edit::save_word(o)),
                (Spot::Discard, t!("Discard")),
            ] {
                let w = niwoe_ui::measure_text(word, M.text).0 as f32;
                put(
                    Target::Form(spot),
                    w + 2.0 * M.ok_pad as f32,
                    M.input as f32,
                    gap,
                );
            }
            return out;
        }
        if o.busy {
            return out;
        }
        let size = M.button as f32;
        let (changes, back) = match o.view {
            View::Entry(_) => (true, false),
            View::Folder(id) => {
                let db = o.vault.db();
                (!is_fixed(db, id), in_bin(db, id))
            }
            _ => (false, false),
        };
        if changes {
            put(Target::Delete, size, size, 0.0);
            put(Target::Edit, size, size, 0.0);
        }
        if changes && back {
            put(Target::Restore, size, size, 0.0);
        }
        put(Target::New, size, size, 0.0);
        if o.view == View::All {
            let word = niwoe_ui::measure_text(edit::rekey_word(), M.text).0 as f32;
            // Where there is little room a sign has to do.
            match self.width > M.rekey_from {
                true => put(
                    Target::Rekey,
                    word + 2.0 * M.ok_pad as f32,
                    M.input as f32,
                    0.0,
                ),
                false => put(Target::Rekey, size, size, 0.0),
            }
        }
        out
    }
}
