//! Drawing the sheet for another master password or key file.

use niwoe_i18n::t;
use niwoe_scene::draw::{line_height, symbol};
use niwoe_scene::kit::{round_fill, text_fit};
use niwoe_tokens::{FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use super::app::{App, State, Target, M};
use super::card::file_name;
use super::form::Spot;
use super::rekey::{word, Rekey, Tone};
use super::render::{extra, touched};
use super::sheet::Places;
use niwoe_scene::input::{button, password, strong};

pub fn parts(out: &mut PixmapMut, app: &App, rekey: &Rekey, places: &Places, p: Palette) {
    let busy = matches!(&app.state, State::Open(o) if o.busy);
    let r = places.text;
    let (said, tone) = match busy {
        true if app.touch => (t!("Touch the YubiKey now"), Tone::Plain),
        true => (t!("Saving …"), Tone::Plain),
        false => rekey.hint(),
    };
    let ink = match tone {
        Tone::Plain => p.text_dim,
        Tone::Warning => p.warning,
        Tone::Error => p.error,
    };
    text_fit(out, said, M.text, r.x, r.y, r.w, ink);

    // The key file: its name, and the buttons beside that.
    let r = places.grade;
    round_fill(out, r, M.card_radius as f32, FileDialog::fill(p));
    let pad = M.card_pad as f32;
    symbol(
        out,
        Symbol::Document,
        p.text_dim,
        M.icon,
        r.x + pad,
        r.middle(),
    );
    let x = r.x + 2.0 * pad + M.icon as f32;
    let keys = [Spot::KeyNew, Spot::KeyPick, Spot::KeyNone];
    let buttons = places.spots.iter().filter(|(s, _)| keys.contains(s));
    let end = buttons.map(|(_, r)| r.x).fold(r.right(), f32::min);
    let room = end - M.row_pad as f32 - x;
    let (a, b) = (line_height(M.text), line_height(M.small));
    let top = (r.middle() - (a + b) / 2.0).round();
    let name = rekey.key_file.as_deref().map(file_name);
    let name = name.as_deref().unwrap_or(t!("None##file"));
    strong(out, t!("Key file"), M.text, (x, top), room, p.text);
    text_fit(out, name, M.small, x, top + a, room, p.text_dim);

    // From the last: a button in a row is drawn over that.
    for (spot, r) in places.spots.iter().rev() {
        let touch = touched(app, Target::Form(*spot));
        match *spot {
            Spot::Secret(i) => {
                let label = [
                    t!("Current master password"),
                    t!("New master password"),
                    t!("Once more"),
                ][i];
                let on = rekey.focus == i && !busy;
                password(out, label, &rekey.typed[i], (on, busy), *r, p);
            }
            Spot::Stick => {
                let below = match (rekey.yubikey, app.finding) {
                    (None, false) => t!("None##file").into(),
                    (chosen, _) => app.stick_words(chosen),
                };
                let words = (Symbol::Shield, "YubiKey", below.as_str());
                extra(out, *r, words, rekey.yubikey.is_some(), touch, p);
            }
            spot => {
                let main = spot == Spot::Do;
                button(out, *r, word(spot), (main, !main || !busy), touch, p);
            }
        }
    }
}
