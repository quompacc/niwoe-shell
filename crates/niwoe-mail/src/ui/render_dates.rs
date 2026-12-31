//! Drawing the calendar.

use chrono::{Datelike, NaiveDate, Timelike};
use niwoe_i18n::t;
use niwoe_mail::cal::place::Place;
use niwoe_mail::cal::{Happening, State};
use niwoe_mail::net::Trouble;
use niwoe_scene::draw::{line_height, symbol, text, text_centered};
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
use super::dates::{hours, When, CELLS, D};

pub fn dates(out: &mut PixmapMut, app: &App, p: Palette, scratch: &mut Option<Pixmap>) {
    if app.dates.accounts {
        return accounts(out, app, p);
    }
    head(out, app, p);
    let names = app.names();
    for (i, word) in niwoe_i18n::week_words().into_iter().enumerate() {
        let r = app.cell(i);
        let x = r.x + r.w / 2.0;
        text_centered(out, word, M.small, x, top_in(names, M.small), p.text_dim);
    }
    for i in 0..CELLS {
        cell(out, app, i, p);
    }
    day(out, app, p, scratch);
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
    let inside = day.month() == app.dates.month.month();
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
    let ink = match (day == app.dates.today, inside) {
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

fn event(out: &mut PixmapMut, h: &Happening, r: Rect, day: NaiveDate, own: Color, p: Palette) {
    let title = match h.title.is_empty() {
        true => t!("(no title)"),
        false => &h.title,
    };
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
    let edge = match sheet.beside {
        true => Rect::new(sheet.day.x, 0.0, 1.0, app.height as f32),
        false => Rect::new(sheet.day.x, sheet.day.y, sheet.day.w, 1.0),
    };
    hairline(out, p, edge);
    let at = (list.x, sheet.day.y + M.gap_small as f32);
    strong(out, &app.dates.day_title(), M.text, at, list.w, p.text);
    if app.dates.entries.is_empty() {
        let said = t!("Nothing on this day");
        return text_fit(out, said, M.text, list.x, list.y, list.w, p.text_dim);
    }
    clipped(out, scratch, list, |out| {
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
        }
    });
    let pad = M.pad as f32;
    let lane = Rect::new(list.right(), list.y, pad, list.h);
    if let Some(r) = scroll::handle(lane, list.h, app.dates.height, app.dates.scroll.0) {
        scroll_handle(out, p, r, false);
    }
}

// ---- the accounts ----

fn accounts(out: &mut PixmapMut, app: &App, p: Palette) {
    let body = app.body();
    let at = (body.x, body.y);
    strong(out, t!("Calendar"), M.title, at, body.w, p.text);
    let (r, lines) = app.dates_note();
    for (i, line) in lines.iter().enumerate() {
        let y = r.y + i as f32 * line_height(M.text);
        text(out, line, M.text, r.x, y, p.text_dim);
    }
    let first = app.dates_account(0);
    let all = app.accounts.all.len();
    let card = Rect::new(first.x, first.y, first.w, first.h * all as f32);
    round_fill(out, card, M.card_radius as f32, FileDialog::fill(p));
    let pad = M.card_pad as f32;
    for (i, account) in app.accounts.all.iter().enumerate() {
        let r = app.dates_account(i);
        if i > 0 {
            let line = Rect::new(r.x + pad, r.y, r.w - 2.0 * pad, 1.0);
            round_fill(out, line, 0.0, FileDialog::selected(p));
        }
        let state = app.dates.states.get(&account.id);
        let connected = account.calendar.is_some();
        let (said, wrong) = doing(connected, state, app.dates.places.get(&account.id));
        let (sign, ink) = match (wrong, connected) {
            (true, _) => (Symbol::Warning, p.warning),
            (false, true) => (Symbol::Calendar, p.accent),
            (false, false) => (Symbol::Calendar, p.text_dim),
        };
        symbol(out, sign, ink, M.icon, r.x + pad, r.middle());
        let x = r.x + 2.0 * pad + M.icon as f32;
        let mut room = r.right() - pad - x;
        if let Some((what, word, at)) = app.dates_button(i) {
            let main = matches!(what, When::Connect(_));
            let touch = app.touch.on(Target::Date(what));
            button(out, at, word, (main, true), touch, p);
            room = at.x - pad - x;
        }
        let (a, b) = (line_height(M.text), line_height(M.small));
        let top = (r.middle() - (a + b) / 2.0).round();
        text_fit(out, &account.address, M.text, x, top, room, p.text);
        text_fit(out, &said, M.small, x, top + a, room, p.text_dim);
    }
    if let Some(r) = app.dates_again() {
        let touch = app.touch.on(Target::Date(When::Again));
        button(out, r, t!("Try again"), (false, true), touch, p);
    }
}

/// How the calendars of an account are doing, and whether that is wrong.
fn doing(connected: bool, state: Option<&State>, place: Option<&Option<Place>>) -> (String, bool) {
    let said = match (connected, state, place) {
        (true, Some(State::Fresh), _) => t!("Up to date"),
        (true, Some(State::Stuck(why)), _) => {
            let why = match why {
                Trouble::Rejected => t!("The calendar server refuses the password"),
                Trouble::Unsafe => t!("No safe connection to the server"),
                Trouble::Network | Trouble::Timeout => t!("Not connected"),
                _ => t!("The calendar server gives no answer that makes sense"),
            };
            return (why.into(), true);
        }
        (true, _, _) => t!("Fetching the appointments …"),
        (false, _, Some(Some(Place::At(url)))) => {
            return (url.host_str().unwrap_or_default().into(), false);
        }
        (false, _, Some(Some(Place::Browser))) => {
            t!("Only with the login in the browser, which NIWOE cannot do yet")
        }
        (false, _, Some(Some(Place::Nowhere))) => t!("The provider names no calendar server"),
        (false, _, _) => t!("Looking for the calendar server …"),
    };
    (said.into(), false)
}
