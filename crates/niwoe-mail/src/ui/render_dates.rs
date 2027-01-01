//! Drawing the calendar: the month and the day. The hours and the year are
//! in `render_hours.rs`.

use chrono::{Datelike, NaiveDate, Timelike};
use niwoe_i18n::t;
use niwoe_mail::cal::{Happening, View};
use niwoe_scene::draw::{line_height, text, text_centered};
use niwoe_scene::input::{button, strong, top_in};
use niwoe_scene::kit::{
    capsule_fill, clipped, hairline, round_fill, scroll_handle, sign_in, state_fill, text_fit, Rect,
};
use niwoe_scene::scroll;
use niwoe_sys::local_time;
use niwoe_tokens::color::contrast_text;
use niwoe_tokens::{Color, FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use super::app::{App, Target, M};
use super::dates::{hours, title_of, When, CELLS, D};
use super::render_plan::plan;
use super::render_writing::warning;
use super::{render_hours, render_links};

pub fn dates(out: &mut PixmapMut, app: &App, p: Palette, scratch: &mut Option<Pixmap>) {
    if app.links.on {
        return render_links::links(out, app, p);
    }
    head(out, app, p);
    // In a narrow window the page for one has all the room.
    let form = app.dates.form.as_ref();
    let whole = form.is_some() && !app.sheet().beside;
    match app.dates.view {
        _ if whole => {}
        View::Day | View::Week => render_hours::hours(out, app, p, scratch),
        View::Month => month(out, app, p),
        View::Year => render_hours::year(out, app, p, scratch),
    }
    day(out, app, p, scratch);
}

fn month(out: &mut PixmapMut, app: &App, p: Palette) {
    let names = app.names();
    for (i, word) in niwoe_i18n::week_words().into_iter().enumerate() {
        let r = app.cell(i);
        let x = r.x + r.w / 2.0;
        text_centered(out, word, M.small, x, top_in(names, M.small), p.text_dim);
    }
    for i in 0..CELLS {
        cell(out, app, i, p);
    }
    for row in 0..CELLS / 7 {
        let r = app.week(row);
        let touch = app.touch.on(Target::Date(When::Week(row)));
        if let Some(color) = state_fill(p, false, touch.0, touch.1) {
            round_fill(out, r, M.radius as f32, color);
        }
        let number = app.dates.cell_day(row * 7).iso_week().week().to_string();
        let line = Rect::new(r.x, r.y + D.cell_pad as f32, r.w, D.number as f32);
        let (x, y) = (r.x + r.w / 2.0, top_in(line, M.small));
        text_centered(out, &number, M.small, x, y, p.text_dim);
    }
}

/// The colour of a calendar; the accent for one without.
pub fn color(app: &App, calendar: i64, p: Palette) -> Color {
    let own = app.dates.calendar(calendar).and_then(|c| c.color);
    own.map_or(p.accent, |[r, g, b]| Color::rgb(r, g, b))
}

fn head(out: &mut PixmapMut, app: &App, p: Palette) {
    for (what, r) in app.turners() {
        let touch = app.touch.on(Target::Date(what));
        let sign = match what {
            When::Previous => Symbol::ChevronLeft,
            When::Next => Symbol::ChevronRight,
            _ => {
                button(out, r, t!("Today"), (false, true), touch, p);
                continue;
            }
        };
        if let Some(color) = state_fill(p, false, touch.0, touch.1) {
            round_fill(out, r, M.radius as f32, color);
        }
        sign_in(out, sign, p.text, M.icon, r);
    }
    let r = app.dates_title();
    let at = (r.x, top_in(r, M.text));
    strong(out, &app.dates.title(), M.text, at, r.w, p.text);
}

fn cell(out: &mut PixmapMut, app: &App, i: usize, p: Palette) {
    let (r, day) = (app.cell(i), app.dates.cell_day(i));
    let inside = day.month() == app.dates.day.month();
    let chosen = day == app.dates.day;
    let touch = app.touch.on(Target::Date(When::Day(i)));
    let ground = Rect::new(r.x + 1.0, r.y + 1.0, r.w - 2.0, r.h - 2.0);
    if let Some(color) = state_fill(p, chosen, touch.0, touch.1) {
        round_fill(out, ground, M.radius as f32, color);
    }
    if i >= 7 {
        hairline(out, p, Rect::new(r.x, r.y, r.w, 1.0));
    }
    let (pad, number) = (D.cell_pad as f32, D.number as f32);
    let top = Rect::new(r.x + (r.w - number) / 2.0, r.y + pad, number, number);
    let ink = match (day == app.dates.today(), inside) {
        (true, _) => {
            capsule_fill(out, top, p.accent);
            p.on_accent()
        }
        (false, true) => p.text,
        (false, false) => p.text_dim,
    };
    let middle = top.x + number / 2.0;
    let word = day.day().to_string();
    text_centered(out, &word, M.small, middle, top_in(top, M.small), ink);

    let below = Rect::new(
        r.x + pad,
        top.bottom() + D.event_gap as f32,
        r.w - 2.0 * pad,
        0.0,
    );
    let step = (D.event + D.event_gap) as f32;
    let room = ((r.bottom() - pad - below.y) / step).floor() as usize;
    let all: Vec<&Happening> = app.dates.on_day(day).map(|(_, h)| h).collect();
    if !app.sheet().beside {
        return dots(out, app, &all, (middle, below.y), p);
    }
    // The last line says how many there is no room for.
    let shown = match all.len() > room {
        true => room.saturating_sub(1),
        false => all.len(),
    };
    for (n, h) in all.iter().take(shown).enumerate() {
        let y = below.y + n as f32 * step;
        let line = Rect::new(below.x, y, below.w, D.event as f32);
        event(out, h, line, day, color(app, h.calendar, p), p);
    }
    if shown < all.len() && room > 0 {
        let y = below.y + shown as f32 * step;
        let line = Rect::new(below.x, y, below.w, D.event as f32);
        let word = t!("{count} more", count = all.len() - shown);
        text_fit(
            out,
            &word,
            M.small,
            line.x,
            top_in(line, M.small),
            line.w,
            p.text_dim,
        );
    }
}

/// Where a day has no room for words.
fn dots(out: &mut PixmapMut, app: &App, all: &[&Happening], (x, y): (f32, f32), p: Palette) {
    let mut colors: Vec<Color> = Vec::new();
    for h in all {
        let color = color(app, h.calendar, p);
        if colors.len() < 4 && !colors.contains(&color) {
            colors.push(color);
        }
    }
    let dot = M.dot as f32;
    let step = dot * 1.25;
    let mut x = x - (colors.len() as f32 * step - dot / 4.0) / 2.0;
    for color in colors {
        capsule_fill(out, Rect::new(x, y, dot, dot), color);
        x += step;
    }
}

/// A line that stands for an appointment.
pub fn event(out: &mut PixmapMut, h: &Happening, r: Rect, day: NaiveDate, own: Color, p: Palette) {
    let title = title_of(h);
    let (pad, y) = (D.cell_pad as f32, top_in(r, M.small));
    if h.whole_day || h.start.date() != day {
        let (ground, ink) = match h.cancelled {
            true => (FileDialog::fill(p), p.text_dim),
            false => (own, contrast_text(own)),
        };
        round_fill(out, r, D.event_radius as f32, ground);
        return text_fit(out, title, M.small, r.x + pad, y, r.w - 2.0 * pad, ink);
    }
    let dot = M.dot as f32;
    capsule_fill(out, Rect::new(r.x, r.middle() - dot / 2.0, dot, dot), own);
    let x = r.x + dot + pad;
    let when = local_time::clock(h.start.hour(), h.start.minute());
    let wide = niwoe_ui::measure_text(&when, M.small).0 as f32;
    text(out, &when, M.small, x, y, p.text_dim);
    let ink = if h.cancelled { p.text_dim } else { p.text };
    let x = x + wide + pad;
    text_fit(out, title, M.small, x, y, r.right() - x, ink);
}

fn day(out: &mut PixmapMut, app: &App, p: Palette, scratch: &mut Option<Pixmap>) {
    let (sheet, list) = (app.sheet(), app.day_list());
    let Some(page) = sheet.day else { return };
    let edge = match sheet.beside {
        true => Rect::new(page.x, 0.0, 1.0, app.height as f32),
        false => Rect::new(page.x, page.y, page.w, 1.0),
    };
    if let Some(form) = &app.dates.form {
        if sheet.beside {
            hairline(out, p, edge);
        }
        return plan(out, app, form, page, (p, scratch));
    }
    hairline(out, p, edge);
    let at = (list.x, page.y + M.gap_small as f32);
    strong(out, &app.dates.day_title(), M.text, at, list.w, p.text);
    if app.dates.entries.is_empty() && app.dates.said.is_none() {
        let said = t!("Nothing on this day");
        return text_fit(out, said, M.text, list.x, list.y, list.w, p.text_dim);
    }
    clipped(out, scratch, list, |out| {
        warning(out, &app.dates.warning, app.dates.scroll.0, p);
        for (i, entry) in app.dates.entries.iter().enumerate() {
            let y = entry.top - app.dates.scroll.0;
            let r = Rect::new(0.0, y, list.w, entry.height);
            if r.bottom() < 0.0 || r.y > list.h {
                continue;
            }
            let Some(h) = app.dates.all.get(entry.which) else {
                continue;
            };
            round_fill(out, r, M.radius as f32, FileDialog::fill(p));
            let touch = app.touch.on(Target::Date(When::Event(i)));
            if let Some(color) = state_fill(p, false, touch.0, touch.1) {
                round_fill(out, r, M.radius as f32, color);
            }
            let (pad, gap) = (M.card_pad as f32, M.gap_small as f32);
            let stripe = Rect::new(gap, r.y + gap, D.stripe as f32, r.h - 2.0 * gap);
            capsule_fill(out, stripe, color(app, h.calendar, p));
            let (x, mut y) = (pad + D.stripe as f32, r.y + gap);
            let room = r.w - x - pad;
            let ink = if h.cancelled { p.text_dim } else { p.text };
            for line in &entry.title {
                text(out, line, M.text, x, y, ink);
                y += line_height(M.text);
            }
            let mut low = |line: &str, ink| {
                text_fit(out, line, M.small, x, y, room, ink);
                y += line_height(M.small);
            };
            low(&hours(h), p.text_dim);
            if !h.place.is_empty() {
                low(&h.place, p.text_dim);
            }
            y += gap;
            for line in &entry.more {
                text_fit(out, line, M.small, x, y, room, p.text);
                y += line_height(M.small);
            }
            let free = app.dates.going.is_none();
            for (what, word, r) in &entry.tools {
                let r = Rect::new(r.x, r.y - app.dates.scroll.0, r.w, r.h);
                let touch = app.touch.on(Target::Date(*what));
                button(out, r, word, (false, free), touch, p);
            }
        }
    });
    let pad = M.pad as f32;
    let lane = Rect::new(list.right(), list.y, pad, list.h);
    if let Some(r) = scroll::handle(lane, list.h, app.dates.height, app.dates.scroll.0) {
        scroll_handle(out, p, r, false);
    }
}
