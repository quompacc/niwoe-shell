//! Drawing the card that makes a new database.

use niwoe_i18n::t;
use niwoe_scene::draw::{line_height, symbol, text};
use niwoe_scene::kit::{rim, round_fill, state_fill, text_fit, Rect};
use niwoe_tokens::{FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::PixmapMut;

use super::app::{App, Locked, Target, M};
use super::new::{Draft, Part, ROWS};
use super::render::touched;
use niwoe_scene::input::{button, password, strong, top_in};

pub fn card(out: &mut PixmapMut, app: &App, locked: &Locked, new: &Draft, p: Palette) {
    let places = new.places(app.width, app.height);
    let t = places.title;
    strong(out, t!("New database"), M.title, (t.x, t.y), t.w, p.text);
    let r = places.hint;
    let (hint, short) = new.hint();
    let (said, ink) = match &locked.error {
        Some(error) => (error.as_str(), p.error),
        None if locked.busy => (t!("Creating …"), p.text),
        None if short => (hint, p.warning),
        None => (hint, p.text_dim),
    };
    text_fit(out, said, M.text, r.x, r.y, r.w, ink);
    let above = |r: Rect| r.y - M.caption as f32;
    for (part, r) in &places.parts {
        let touch = touched(app, Target::Make(*part));
        match *part {
            Part::Password(i) => {
                let label = [t!("Master password"), t!("Once more")][i];
                let on = new.focus == i && !locked.busy;
                password(out, label, &new.passwords[i], (on, locked.busy), *r, p);
            }
            Part::Recommended => {
                text(out, t!("Encryption"), M.text, r.x, above(*r), p.text_dim);
                let said = (t!("Recommended"), t!("The strongest phones open too"));
                choice(out, *r, said, new.manual.is_none(), touch, p);
            }
            Part::Manual => {
                let said = (t!("Manual"), t!("Set every value yourself"));
                choice(out, *r, said, new.manual.is_some(), touch, p);
            }
            Part::Back => button(out, *r, t!("Cancel"), (false, true), touch, p),
            Part::Make => {
                let on = !locked.busy;
                button(out, *r, t!("Create"), (true, on), touch, p);
            }
            _ => {}
        }
    }
    let list = places.list;
    let radius = M.card_radius as f32;
    if new.manual.is_none() {
        let line = line_height(M.text);
        let pad = M.card_pad as f32;
        let r = Rect {
            h: 2.0 * line + 2.0 * pad,
            ..list
        };
        round_fill(out, r, radius, FileDialog::fill(p));
        symbol(
            out,
            Symbol::Lock,
            p.success,
            M.icon,
            r.x + pad,
            r.y + pad + line / 2.0,
        );
        let x = r.x + 2.0 * pad + M.icon as f32;
        let said = [
            t!("There is nothing more to set."),
            t!("If something better comes, NIWOE offers it."),
        ];
        for (i, s) in said.into_iter().enumerate() {
            let y = r.y + pad + i as f32 * line;
            text_fit(out, s, M.text, x, y, r.right() - pad - x, p.text);
        }
        return;
    }
    round_fill(out, list, radius, FileDialog::fill(p));
    for (i, (name, value)) in new.rows().iter().enumerate() {
        let r = Draft::row(list, i);
        let pad = M.card_pad as f32;
        if i > 0 {
            let line = Rect::new(r.x + pad, r.y, r.w - pad, 1.0);
            round_fill(out, line, 0.0, FileDialog::selected(p));
        }
        let top = top_in(r, M.text);
        let middle = M.value as f32 - 2.0 * r.h;
        let x = r.right() - M.value as f32 + r.h;
        text_fit(
            out,
            name,
            M.text,
            r.x + pad,
            top,
            x - r.x - pad - r.h,
            p.text_dim,
        );
        let w = (niwoe_ui::measure_text(value, M.text).0 as f32).min(middle);
        text_fit(
            out,
            value,
            M.text,
            x + (middle - w) / 2.0,
            top,
            middle,
            p.text,
        );
    }
    let last = ROWS - 1;
    for (part, r) in &places.parts {
        let (i, more) = match *part {
            Part::Less(i) => (i, false),
            Part::More(i) => (i, true),
            _ => continue,
        };
        let can = new.can(i, more);
        let (hover, pressed) = touched(app, Target::Make(*part));
        if let Some(color) = state_fill(p, false, hover && can, pressed && can) {
            round_fill(out, *r, M.radius as f32, color);
        }
        let sign = match (i == last, more) {
            (true, true) => Symbol::Folder,
            (true, false) if new.key_file.is_none() => Symbol::Plus,
            (true, false) => Symbol::Close,
            (false, true) => Symbol::ChevronRight,
            (false, false) => Symbol::ChevronLeft,
        };
        let ink = if can { p.text } else { FileDialog::selected(p) };
        let x = r.x + (r.w - M.icon as f32) / 2.0;
        symbol(out, sign, ink, M.icon, x, r.middle());
    }
}

fn choice(
    out: &mut PixmapMut,
    r: Rect,
    (name, about): (&str, &str),
    on: bool,
    (hover, pressed): (bool, bool),
    p: Palette,
) {
    let radius = M.card_radius as f32;
    round_fill(out, r, radius, FileDialog::fill(p));
    if let Some(over) = state_fill(p, false, hover, pressed) {
        round_fill(out, r, radius, over);
    }
    if on {
        rim(out, r, radius, p.accent);
    }
    let pad = M.card_pad as f32;
    let (a, b) = (line_height(M.text), line_height(M.small));
    let top = (r.middle() - (a + b) / 2.0).round();
    let room = r.w - 2.0 * pad;
    strong(out, name, M.text, (r.x + pad, top), room, p.text);
    text_fit(out, about, M.small, r.x + pad, top + a, room, p.text_dim);
}
