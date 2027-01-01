//! Drawing the page a mail is written on.

use niwoe_i18n::t;
use niwoe_scene::area;
use niwoe_scene::draw::{line_height, symbol, text};
use niwoe_scene::format;
use niwoe_scene::input::{button, ground, inner, strong, top_in, typed};
use niwoe_scene::kit::{
    button_ground, clipped, file_fit, round_fill, scroll_handle, sign_in, state_fill, text_fit,
    Rect,
};
use niwoe_scene::scroll;
use niwoe_tokens::{Input, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use super::app::{App, Target, M};
use super::writing::{word, Spot, Writing};

pub fn writing(
    out: &mut PixmapMut,
    app: &App,
    writing: &Writing,
    p: Palette,
    scratch: &mut Option<Pixmap>,
) {
    let pane = app.writing_pane();
    head(out, app, p);
    clipped(out, scratch, pane, |out| {
        let up = writing.scroll.0;
        warning(out, &writing.note, up, p);
        for (spot, r) in &writing.places {
            let r = Rect { y: r.y - up, ..*r };
            part(out, app, writing, (*spot, r), pane.h, p);
        }
    });
    let pad = M.pad as f32;
    let lane = Rect::new(pane.right() - pad, pane.y, pad, pane.h);
    if let Some(r) = scroll::handle(lane, pane.h, writing.height, writing.scroll.0) {
        scroll_handle(out, p, r, false);
    }
}

/// Why it did not go out, or is not kept; `up`: so far it is scrolled.
pub fn warning(out: &mut PixmapMut, (r, lines): &(Rect, Vec<String>), up: f32, p: Palette) {
    let line = line_height(M.text);
    for (i, s) in lines.iter().enumerate() {
        let y = r.y - up + i as f32 * line;
        if i == 0 {
            let middle = y + line / 2.0;
            symbol(out, Symbol::Warning, p.warning, M.icon, r.x, middle);
        }
        text(out, s, M.text, r.x + sign_room(), y, p.warning);
    }
}

/// The sign before it.
pub fn sign_room() -> f32 {
    M.icon as f32 + M.row_pad as f32
}

fn head(out: &mut PixmapMut, app: &App, p: Palette) {
    let tools = app.letter_tools();
    let ends = tools.iter().filter(|t| t.0 != Spot::Back).map(|t| t.1.x);
    let end = ends.fold(f32::MAX, f32::min);
    for (spot, r) in tools {
        let touch = app.touch.on(Target::Write(spot));
        let sign = match spot {
            Spot::Send => {
                button(out, r, word(spot), (true, true), touch, p);
                continue;
            }
            Spot::Attach => Symbol::Paperclip,
            Spot::Discard => Symbol::Trash,
            _ => Symbol::ChevronLeft,
        };
        if let Some(color) = state_fill(p, false, touch.0, touch.1) {
            round_fill(out, r, M.radius as f32, color);
        }
        sign_in(out, sign, p.text, M.icon, r);
        if spot == Spot::Back {
            let x = r.right() + M.gap_small as f32;
            let place = (x, top_in(r, M.text));
            let title = t!("Write a mail");
            // Cut it says nothing; the left column says it too.
            if niwoe_ui::measure_strong(title, M.text).0 as f32 <= end - x {
                strong(out, title, M.text, place, end - x, p.text);
            }
        }
    }
}

fn part(
    out: &mut PixmapMut,
    app: &App,
    w: &Writing,
    (spot, r): (Spot, Rect),
    view: f32,
    p: Palette,
) {
    let touch = app.touch.on(Target::Write(spot));
    let on = w.focus == spot;
    let label = |out: &mut PixmapMut| {
        let x = M.pad as f32;
        text(out, word(spot), M.text, x, top_in(r, M.text), p.text_dim);
    };
    match spot {
        Spot::Text => area::paint(out, &w.text, w.lines(), r, (on, view), p),
        Spot::Copies => button(out, r, word(spot), (false, true), touch, p),
        Spot::From => {
            label(out);
            button_ground(out, p, r, Input::DEFAULT.radius as f32, touch);
            let account = app.accounts.all.iter().find(|a| a.id == w.account);
            let address = account.map_or("", |a| a.address.as_str());
            let i = inner(r);
            text_fit(out, address, M.text, i.x, top_in(r, M.text), i.w, p.text);
        }
        Spot::File(id) => {
            let Some(file) = w.files.iter().find(|f| f.id == id) else {
                return;
            };
            let x = M.pad as f32;
            symbol(out, Symbol::Paperclip, p.text_dim, M.icon, x, r.middle());
            let x = x + M.icon as f32 + M.row_pad as f32;
            let size = format!(" · {}", format::size(file.size));
            let at = (x, top_in(r, M.text));
            file_fit(out, &file.name, &size, M.text, at, r.x - x, p.text);
            if let Some(color) = state_fill(p, false, touch.0, touch.1) {
                round_fill(out, r, M.radius as f32, color);
            }
            sign_in(out, Symbol::Close, p.text_dim, M.icon, r);
        }
        _ => {
            label(out);
            ground(out, "", r, on, p);
            if let Some(field) = w.field(spot) {
                typed(out, field, inner(r), on, "", p);
            }
        }
    }
}
