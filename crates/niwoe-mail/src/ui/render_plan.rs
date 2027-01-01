//! Drawing the page an appointment is written down on.

use niwoe_i18n::t;
use niwoe_scene::area;
use niwoe_scene::draw::text;
use niwoe_scene::input::{button, ground, inner, strong, top_in, typed};
use niwoe_scene::kit::{
    button_ground, capsule_fill, clipped, scroll_handle, switch, text_fit, Rect,
};
use niwoe_scene::scroll;
use niwoe_tokens::{FileDialog, Input, Palette};
use tiny_skia::{Pixmap, PixmapMut};

use super::app::{App, Target, M};
use super::dates::When;
use super::plan::{Bit, Planning};
use super::plan_words::{every_word, word};
use super::render_dates::color;
use super::render_writing::warning;

pub fn plan(
    out: &mut PixmapMut,
    app: &App,
    form: &Planning,
    page: Rect,
    (p, scratch): (Palette, &mut Option<Pixmap>),
) {
    let pad = M.pad as f32;
    let title = match form.is_new() {
        true => t!("New appointment"),
        false => t!("Change the appointment"),
    };
    let at = (page.x + pad, page.y + M.gap_small as f32);
    strong(out, title, M.text, at, page.w - 2.0 * pad, p.text);
    let view = app.plan_area();
    clipped(out, scratch, view, |out| {
        let up = form.scroll.0;
        warning(out, &form.warning, up, p);
        for (bit, r) in &form.places {
            let r = Rect { y: r.y - up, ..*r };
            part(out, app, form, (*bit, r), view.h, p);
        }
    });
    let lane = Rect::new(view.right() - pad, view.y, pad, view.h);
    if let Some(r) = scroll::handle(lane, view.h, form.height, form.scroll.0) {
        scroll_handle(out, p, r, false);
    }
    let free = form.sends.is_none();
    for (bit, r) in app.plan_buttons() {
        let touch = app.touch.on(Target::Date(When::Bit(bit)));
        button(out, r, word(bit), (bit == Bit::Save, free), touch, p);
    }
}

fn part(
    out: &mut PixmapMut,
    app: &App,
    form: &Planning,
    (bit, r): (Bit, Rect),
    view: f32,
    p: Palette,
) {
    let touch = app.touch.on(Target::Date(When::Bit(bit)));
    let free = form.is_free(bit);
    let on = form.focus == bit && form.sends.is_none();
    // What cannot be changed looks like that.
    let p = match free {
        true => p,
        false => Palette {
            text: p.text_dim,
            ..p
        },
    };
    let x = M.pad as f32;
    let choice = |out: &mut PixmapMut| {
        text(out, word(bit), M.text, x, top_in(r, M.text), p.text_dim);
        button_ground(out, p, r, Input::DEFAULT.radius as f32, touch);
        inner(r)
    };
    match bit {
        Bit::Notes => {
            let y = r.y - Input::DEFAULT.caption as f32;
            text(out, word(bit), M.text, r.x, y, p.text_dim);
            if let Some(field) = form.field(bit) {
                area::paint(out, field, form.lines(), r, (on, view), p);
            }
        }
        Bit::WholeDay => {
            text(out, word(bit), M.text, r.x, top_in(r, M.text), p.text_dim);
            let x = r.right() - FileDialog::DEFAULT.toggle_width as f32;
            switch(out, p, x, r.middle(), form.whole_day);
        }
        Bit::Every => {
            let i = choice(out);
            let word = every_word(form.every);
            text_fit(out, word, M.text, i.x, top_in(r, M.text), i.w, p.text);
        }
        Bit::Calendar => {
            let i = choice(out);
            let dot = M.dot as f32;
            let at = Rect::new(i.x, r.middle() - dot / 2.0, dot, dot);
            capsule_fill(out, at, color(app, form.calendar, p));
            let name = app.dates.calendar(form.calendar);
            let name = name.map_or("", |c| c.name.as_str());
            let x = i.x + dot + M.row_pad as f32;
            text_fit(
                out,
                name,
                M.text,
                x,
                top_in(r, M.text),
                i.right() - x,
                p.text,
            );
        }
        _ => {
            let beside = matches!(bit, Bit::FromDay | Bit::ToDay);
            if beside {
                text(out, word(bit), M.text, x, top_in(r, M.text), p.text_dim);
            }
            ground(out, "", r, on, p);
            if let Some(field) = form.field(bit) {
                let hint = if beside { "" } else { word(bit) };
                typed(out, field, inner(r), on, hint, p);
            }
        }
    }
}
