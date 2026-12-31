//! The card of the weather: now, the next days, and where it comes from.

use std::cell::Cell;

use niwoe_config::ThemeConfig;
use niwoe_i18n::t;
use niwoe_tokens::{QuickSettings, Typography, WeatherCard};
use niwoe_ui::effect::{measure_text, truncate_to_fit};

use super::{degrees, Report};
use crate::card_parts::{heading, hit, rect, two_lines, CAPTION};
use crate::glass_kit::{draw_symbol, fill, text_at, Ink};
use crate::{popup_card::draw_card_body, wayland::calendar::weekday_label, Painter, Rect};

const Q: QuickSettings = QuickSettings::DEFAULT;
const W: WeatherCard = WeatherCard::DEFAULT;
/// As every card is asked for.
pub(crate) const SIZE: (u32, u32) = (W.width as u32, W.height() as u32);
const LARGE: f32 = Typography::DEFAULT.display_size as f32;

thread_local! {
    static LINK: Cell<Rect> = const { Cell::new(Rect { x: 0, y: 0, w: 0, h: 0 }) };
}

/// `place` and `at` in words; without a report the card says why.
pub(crate) fn draw(
    painter: &mut Painter<'_>,
    theme: &ThemeConfig,
    place: &str,
    shown: Option<(&Report, &str)>,
) {
    draw_card_body(painter, theme);
    let glass = crate::ui::tokens::glass_theme_from_config(theme);
    let ink = crate::glass_kit::bgra(crate::glass_kit::ink(&glass, theme));
    let Some(mut pm) = painter.pixmap() else {
        return;
    };
    let pm = &mut pm;
    let (x, w) = (Q.padding, W.width - 2 * Q.padding);
    let at = shown.map(|(_, at)| t!("As of {time}", time = at));
    let detail = at.as_deref().map(|at| (at, ink.dim));
    let y = heading(pm, &ink, (x, Q.padding, w), place, detail);
    match shown {
        Some((report, _)) => {
            now(pm, &ink, (x, y, w), report);
            days(pm, &ink, (x, y + W.now_height + Q.label_gap, w), report);
        }
        None => {
            let row = rect(x, y, w, W.now_height);
            let words = (t!("No report yet"), t!("The service was not reached."));
            two_lines(pm, &ink, x, row, w, words);
        }
    }
    let source = t!("Weather data by Open-Meteo.com (CC BY 4.0)");
    let source = truncate_to_fit(source, w, CAPTION);
    let line = rect(
        x,
        W.height() - Q.padding - Q.label_height,
        w,
        Q.label_height,
    );
    text_at(pm, &source, x, line, CAPTION, ink.accent);
    LINK.set(hit(line));
}

fn now(pm: &mut tiny_skia::PixmapMut<'_>, ink: &Ink, (x, y, w): (i32, i32, i32), report: &Report) {
    let row = rect(x, y, w, W.now_height);
    let size = W.now_symbol;
    let symbol = report.sky.symbol(report.night);
    draw_symbol(pm, symbol, x, y + (row.height - size) / 2, size, ink.accent);
    let x = x + size + Q.tile_padding;
    let text = degrees(report.temperature);
    text_at(pm, &text, x, row, LARGE, ink.text);
    let x = x + measure_text(&text, LARGE).0 + Q.section_gap;
    let detail = report.days.first().map(|day| {
        let (high, low) = (degrees(day.high), degrees(day.low));
        match day.wet {
            Some(wet) => t!(
                "{low} to {high}, rain {wet} %",
                low = low,
                high = high,
                wet = wet
            ),
            None => t!("{low} to {high}", low = low, high = high),
        }
    });
    let words = (report.sky.words(), detail.as_deref().unwrap_or_default());
    two_lines(pm, ink, x, row, w - (x - row.x), words);
}

/// One field for each day: its name, its sky, the highest and the lowest.
fn days(pm: &mut tiny_skia::PixmapMut<'_>, ink: &Ink, (x, y, w): (i32, i32, i32), report: &Report) {
    let count = report.days.len() as i32;
    if count == 0 {
        return;
    }
    // The fields end where the lines above do.
    let edge = |i: i32| x + i * (w + Q.tile_gap) / count;
    for (i, day) in report.days.iter().enumerate() {
        let left = edge(i as i32);
        let width = edge(i as i32 + 1) - Q.tile_gap - left;
        let field = rect(left, y, width, W.day_height());
        fill(pm, field, ink.control, crate::card_parts::TILE_RADIUS);
        let mut middle = |text: &str, top: i32, color| {
            let x = left + (width - measure_text(text, CAPTION).0) / 2;
            let line = rect(left, top, width, Q.label_height);
            text_at(pm, text, x, line, CAPTION, color);
        };
        let line = Q.label_height + Q.tile_gap / 2;
        let top = y + Q.tile_padding;
        let name = match i {
            0 => t!("Today"),
            _ => weekday_label(day.date).unwrap_or_default(),
        };
        middle(name, top, ink.dim);
        let below = top + line + Q.icon_size + Q.tile_gap / 2;
        middle(&degrees(day.high), below, ink.text);
        middle(&degrees(day.low), below + line, ink.dim);
        let x = left + (width - Q.icon_size) / 2;
        let symbol = day.sky.symbol(false);
        draw_symbol(pm, symbol, x, top + line, Q.icon_size, ink.text);
    }
}

/// Whether the line that names the source is at a place of the card.
pub(crate) fn on_source(x: f64, y: f64) -> bool {
    LINK.get().contains(x, y)
}
