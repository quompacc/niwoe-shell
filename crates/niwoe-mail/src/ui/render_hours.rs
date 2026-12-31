//! Drawing what the calendar is beside its month: the hours of a day or a
//! week, the year, and the left column.

use chrono::{Datelike, NaiveDate, Timelike};
use niwoe_i18n::t;
use niwoe_mail::cal::View;
use niwoe_scene::draw::{line_height, text, text_centered};
use niwoe_scene::input::{strong, top_in, wrap};
use niwoe_scene::kit::{
    capsule_fill, clipped, hairline, rim, round_fill, scroll_handle, sign_in, state_fill, text_fit,
    Rect,
};
use niwoe_scene::{scroll, segments};
use niwoe_sys::local_time;
use niwoe_tokens::color::contrast_text;
use niwoe_tokens::{FileDialog, Palette};
use niwoe_ui::effect::Symbol;
use tiny_skia::{Pixmap, PixmapMut};

use super::app::{App, Target, M};
use super::dates::{cell_day, first, hours as span, month_title, title_of, When, CELLS, D};
use super::dates_place::small_cell;
use super::hours::{Block, Lies};
use super::render_dates::{color, event};

/// The choice of the view and the small month, over the calendars.
pub fn column(out: &mut PixmapMut, app: &App, p: Palette) {
    let (bar, views) = app.dates_views();
    let words = views.map(|(view, _)| match view {
        View::Day => t!("Day"),
        View::Week => t!("Week"),
        View::Month => t!("Month"),
        View::Year => t!("Year"),
    });
    let shown = views.iter().position(|v| v.0 == app.dates.view);
    let shown = shown.filter(|_| !app.dates.accounts);
    let touch = |i: usize| app.touch.on(Target::Date(When::View(views[i].0)));
    segments::paint(out, bar, &words, shown, touch, p);

    let (r, month) = (app.dates_small(), app.dates.small);
    let head = Rect::new(r.x, r.y, r.w, D.small_head as f32);
    let at = (r.x + M.row_pad as f32, top_in(head, M.text));
    strong(out, &month_title(month), M.text, at, r.w, p.text);
    for (what, r) in app.small_turners() {
        let sign = match what {
            When::SmallBack => Symbol::ChevronLeft,
            _ => Symbol::ChevronRight,
        };
        ground(out, app, what, r, p);
        sign_in(out, sign, p.text_dim, M.icon, r);
    }
    small(out, app, (r, month), |i| Some(When::Small(i)), |_| false, p);
}

fn ground(out: &mut PixmapMut, app: &App, what: When, r: Rect, p: Palette) {
    let touch = app.touch.on(Target::Date(what));
    if let Some(color) = state_fill(p, false, touch.0, touch.1) {
        round_fill(out, r, M.radius as f32, color);
    }
}

/// The names and the days of a month below its title. `what` tells what a
/// press on a day does: without that it does not show.
fn small(
    out: &mut PixmapMut,
    app: &App,
    (r, month): (Rect, NaiveDate),
    what: impl Fn(usize) -> Option<When>,
    busy: impl Fn(NaiveDate) -> bool,
    p: Palette,
) {
    let y = r.y + D.small_head as f32;
    for (i, word) in niwoe_i18n::week_words().into_iter().enumerate() {
        let cell = small_cell(r, i);
        let names = Rect::new(cell.x, y, cell.w, D.small_names as f32);
        let (x, y) = (cell.x + cell.w / 2.0, top_in(names, M.small));
        text_centered(out, word, M.small, x, y, p.text_dim);
    }
    for i in 0..CELLS {
        let Some(what) = what(i) else { continue };
        let (cell, day) = (small_cell(r, i), cell_day(month, i));
        let side = D.small_number as f32;
        let (x, y) = (cell.x + (cell.w - side) / 2.0, cell.middle() - side / 2.0);
        let ring = Rect::new(x.round(), y.round(), side, side);
        let touch = app.touch.on(Target::Date(what));
        let ink = match day {
            _ if day == app.dates.today() => {
                capsule_fill(out, ring, p.accent);
                p.on_accent()
            }
            _ if first(day) == month => p.text,
            _ => p.text_dim,
        };
        if let Some(color) = state_fill(p, day == app.dates.day, touch.0, touch.1) {
            capsule_fill(out, ring, color);
        }
        let middle = ring.x + side / 2.0;
        let word = day.day().to_string();
        text_centered(out, &word, M.small, middle, top_in(ring, M.small), ink);
        if busy(day) {
            let dot = D.small_dot as f32;
            let dot = Rect::new(middle - dot / 2.0, ring.bottom() - dot, dot, dot);
            let own = day == app.dates.today();
            capsule_fill(out, dot, if own { p.on_accent() } else { p.accent });
        }
    }
}

// ---- the year ----

pub fn year(out: &mut PixmapMut, app: &App, p: Palette, scratch: &mut Option<Pixmap>) {
    let (area, height) = app.dates_grid();
    let busy = app.dates.busy();
    clipped(out, scratch, area, |out| {
        for i in 0..12 {
            let (mut r, month) = (app.year_month(i), app.dates.month(i));
            (r.x, r.y) = (r.x - area.x, r.y - area.y);
            if r.bottom() < 0.0 || r.y > area.h {
                continue;
            }
            let head = Rect::new(r.x, r.y, r.w, D.small_head as f32);
            ground(out, app, When::Month(i), head, p);
            let word = niwoe_scene::clock::month_word(i);
            let at = (r.x + M.row_pad as f32, top_in(head, M.text));
            strong(out, word, M.text, at, r.w, p.text);
            let inside = |c| (first(cell_day(month, c)) == month).then_some(When::Inside(i, c));
            small(out, app, (r, month), inside, |d| busy.contains(&d), p);
        }
    });
    bar(out, area, height, app, p);
}

fn bar(out: &mut PixmapMut, area: Rect, height: f32, app: &App, p: Palette) {
    let pad = M.side_pad as f32;
    let lane = Rect::new(area.right() - pad, area.y, pad, area.h);
    if let Some(r) = scroll::handle(lane, area.h, height, app.dates.grid.0) {
        scroll_handle(out, p, r, false);
    }
}

// ---- the hours ----

pub fn hours(out: &mut PixmapMut, app: &App, p: Palette, scratch: &mut Option<Pixmap>) {
    let (area, height) = app.dates_grid();
    let days = app.dates.columns();
    for (i, day) in days.iter().enumerate() {
        head(out, app, i, *day, p);
    }
    for (i, block) in app.dates.blocks.iter().enumerate() {
        let all = app.dates.all.get(block.which);
        if let (Lies::Over(_), Some(h)) = (&block.lies, all) {
            let r = app.block(block);
            event(out, h, r, days[block.column], color(app, h.calendar, p), p);
            ground(out, app, When::Block(i), r, p);
        }
    }
    hairline(out, p, Rect::new(area.x, area.y - 1.0, area.w, 1.0));
    clipped(out, scratch, area, |out| {
        let (hour, x) = (D.hour as f32, D.times as f32);
        for h in 0..24 {
            let y = (h as f32 * hour - app.dates.grid.0).round();
            if h > 0 {
                hairline(out, p, Rect::new(x, y, area.w - x, 1.0));
                let word = local_time::clock(h, 0);
                let w = niwoe_ui::measure_text(&word, M.small).0 as f32;
                let y = y - line_height(M.small) / 2.0;
                let x = x - w - M.gap_small as f32;
                text(out, &word, M.small, x, y, p.text_dim);
            }
        }
        for i in 1..days.len() {
            let x = app.column(i).x - area.x;
            hairline(out, p, Rect::new(x - 1.0, 0.0, 1.0, area.h));
        }
        for (i, block) in app.dates.blocks.iter().enumerate() {
            if matches!(block.lies, Lies::Hours { .. }) {
                timed(out, app, (i, block), area, p);
            }
        }
        let today = days.iter().position(|d| *d == app.dates.today());
        if let Some(i) = today {
            let (r, now) = (app.column(i), app.dates.now);
            let at = now.hour() as f32 + now.minute() as f32 / 60.0;
            let (x, y) = (r.x - area.x, (at * hour - app.dates.grid.0).round());
            let (thick, dot) = (D.now as f32, M.dot as f32);
            capsule_fill(
                out,
                Rect::new(x, y - thick / 2.0, r.w - 2.0, thick),
                p.error,
            );
            capsule_fill(
                out,
                Rect::new(x - dot / 2.0, y - dot / 2.0, dot, dot),
                p.error,
            );
        }
    });
    bar(out, area, height, app, p);
}

/// The name and the number of a day, and what there is no room for.
fn head(out: &mut PixmapMut, app: &App, i: usize, day: NaiveDate, p: Palette) {
    let over = app.over(day);
    if over > D.strip {
        let r = app.strip_row(i, D.strip - 1);
        let word = t!("{count} more", count = over + 1 - D.strip);
        text_fit(
            out,
            &word,
            M.small,
            r.x,
            top_in(r, M.small),
            r.w,
            p.text_dim,
        );
    }
    if app.dates.view == View::Day {
        return;
    }
    let (r, number) = (app.column(i), D.number as f32);
    let place = Rect::new(r.x, r.y, r.w - 2.0, (D.heads - M.line_gap) as f32);
    let touch = app.touch.on(Target::Date(When::Column(i)));
    if let Some(color) = state_fill(p, day == app.dates.day, touch.0, touch.1) {
        round_fill(out, place, M.radius as f32, color);
    }
    let middle = (r.x + r.w / 2.0).round();
    let word = niwoe_i18n::week_words()[day.weekday().num_days_from_monday() as usize];
    text_centered(out, word, M.small, middle, r.y, p.text_dim);
    let y = place.bottom() - number;
    let ring = Rect::new(middle - number / 2.0, y, number, number);
    let ink = match day == app.dates.today() {
        true => {
            capsule_fill(out, ring, p.accent);
            p.on_accent()
        }
        false => p.text,
    };
    let word = day.day().to_string();
    text_centered(out, &word, M.text, middle, top_in(ring, M.text), ink);
}

fn timed(out: &mut PixmapMut, app: &App, (i, block): (usize, &Block), area: Rect, p: Palette) {
    let mut r = app.block(block);
    (r.x, r.y) = (r.x - area.x, r.y - area.y);
    let Some(h) = app.dates.all.get(block.which) else {
        return;
    };
    if r.bottom() < 0.0 || r.y > area.h {
        return;
    }
    let own = color(app, h.calendar, p);
    let (fill, ink) = match h.cancelled {
        true => (FileDialog::fill(p), p.text_dim),
        false => (own, contrast_text(own)),
    };
    let radius = D.event_radius as f32;
    round_fill(out, r, radius, fill);
    let touch = app.touch.on(Target::Date(When::Block(i)));
    if let Some(color) = state_fill(p, false, touch.0, touch.1) {
        round_fill(out, r, radius, color);
    }
    if app.dates.open == Some((h.event, h.start)) {
        rim(out, r, radius, p.text);
    }
    let (pad, line) = (D.cell_pad as f32, line_height(M.small));
    let room = r.w - 2.0 * pad;
    if room < D.words as f32 {
        return;
    }
    let rows = (((r.h - 2.0) / line) as usize).max(1);
    // The title first, then when it is, then where.
    let mut lines = wrap(title_of(h), M.small, room);
    if lines.len() > rows {
        lines = vec![title_of(h).to_owned()];
    }
    lines.push(span(h));
    lines.extend((!h.place.is_empty()).then(|| h.place.clone()));
    let mut y = match rows {
        1 => top_in(r, M.small),
        _ => r.y + 2.0,
    };
    for said in lines.iter().take(rows) {
        text_fit(out, said, M.small, r.x + pad, y, room, ink);
        y += line;
    }
}
