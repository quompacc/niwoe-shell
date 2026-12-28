//! The parts the side panel and the session menu are made of: section
//! headings, tiles, the slider. They draw with the colours they are given,
//! in whatever channel order the canvas has.

use niwoe_tokens::QuickSettings;
use niwoe_ui::{
    effect::{measure_text, truncate_to_fit},
    paint::Rect as UiRect,
    style::Color,
};
use tiny_skia::PixmapMut;

use crate::{
    glass_kit::{fill, outline, section_label, text_at, Ink},
    panel_view::status_symbols::Symbol,
    Rect,
};

pub(crate) const BORDER: f32 = niwoe_tokens::Controls::BORDER as f32;
pub(crate) const BODY: f32 = niwoe_tokens::Typography::DEFAULT.body_size as f32;
pub(crate) const CAPTION: f32 = niwoe_tokens::Typography::DEFAULT.caption_size as f32;
pub(crate) const TILE_RADIUS: i32 = niwoe_tokens::Hub::DEFAULT.tile_radius;
const Q: QuickSettings = QuickSettings::DEFAULT;

pub(crate) fn rect(x: i32, y: i32, width: i32, height: i32) -> UiRect {
    UiRect {
        x,
        y,
        width,
        height,
    }
}

/// The click target of a drawn rectangle.
pub(crate) fn hit(r: UiRect) -> Rect {
    Rect {
        x: r.x,
        y: r.y,
        w: r.width,
        h: r.height,
    }
}

/// A section heading ("TON"), optionally with a detail on the right.
/// Returns where the section's content starts.
pub(crate) fn heading(
    pm: &mut PixmapMut<'_>,
    ink: &Ink,
    (x, y, w): (i32, i32, i32),
    title: &str,
    detail: Option<(&str, Color)>,
) -> i32 {
    let label = rect(x, y, w, Q.label_height);
    section_label(pm, label, title, ink);
    if let Some((detail, color)) = detail {
        let title_w = measure_text(&title.to_uppercase(), CAPTION).0 + Q.tile_padding;
        let shown = truncate_to_fit(detail, w - title_w, CAPTION);
        let detail_x = x + w - measure_text(&shown, CAPTION).0;
        text_at(pm, &shown, detail_x, label, CAPTION, color);
    }
    y + Q.label_height + Q.label_gap
}

/// A tile on the glass, a button: control fill and rim; marked tiles are
/// lit.
pub(crate) fn tile(pm: &mut PixmapMut<'_>, ink: &Ink, r: UiRect, marked: bool) {
    let ground = if marked { ink.accent_soft } else { ink.control };
    fill(pm, r, ground, TILE_RADIUS);
    outline(pm, r, ink.rim, TILE_RADIUS, BORDER);
}

/// The square behind a tile's symbol, at the tile's left; lit when on.
pub(crate) fn icon_box(pm: &mut PixmapMut<'_>, ink: &Ink, tile: UiRect, on: bool) -> UiRect {
    let size = Q.icon_box_size;
    let r = rect(
        tile.x + Q.tile_padding,
        tile.y + (tile.height - size) / 2,
        size,
        size,
    );
    let ground = if on { ink.accent_soft } else { ink.fill };
    fill(pm, r, ground, Q.icon_box_radius);
    r
}

/// Label over detail, the pair centred in `row`.
pub(crate) fn two_lines(
    pm: &mut PixmapMut<'_>,
    ink: &Ink,
    x: i32,
    row: UiRect,
    room: i32,
    (label, detail): (&str, &str),
) {
    let line = Q.label_height + niwoe_tokens::Spacing::DEFAULT.xs;
    let top = row.y + (row.height - 2 * line) / 2;
    let label = truncate_to_fit(label, room, BODY);
    let detail = truncate_to_fit(detail, room, CAPTION);
    text_at(pm, &label, x, rect(x, top, room, line), BODY, ink.text);
    let below = rect(x, top + line, room, line);
    text_at(pm, &detail, x, below, CAPTION, ink.dim);
}

/// A bar symbol (sound, network, power …) centred in `r`.
pub(crate) fn status_icon(pm: &mut PixmapMut<'_>, symbol: Symbol, r: UiRect, color: Color) {
    let Some(icon) = crate::panel_view::status_symbols::icon(symbol, color) else {
        return;
    };
    let size = niwoe_tokens::Panel::DEFAULT.status_icon_size as u32;
    niwoe_ui::effect::paint_icon(pm, &icon, r, size);
}

pub(crate) fn slider(pm: &mut PixmapMut<'_>, ink: &Ink, area: UiRect, volume: u8, muted: bool) {
    let track = rect(
        area.x,
        area.y + (area.height - Q.slider_height) / 2,
        area.width,
        Q.slider_height,
    );
    niwoe_ui::paint_capsule(pm, track, ink.border);
    let share = i32::from(volume.min(100));
    let thumb = Q.slider_thumb_size;
    // The knob never reaches over an end of the track
    let centre = track.x + thumb / 2 + (track.width - thumb) * share / 100;
    let done = rect(track.x, track.y, centre - track.x, track.height);
    if share > 0 {
        let color = if muted { ink.dim } else { ink.accent };
        niwoe_ui::paint_capsule(pm, done, color);
    }
    let knob = rect(
        centre - thumb / 2,
        area.y + (area.height - thumb) / 2,
        thumb,
        thumb,
    );
    niwoe_ui::paint_capsule(pm, knob, if muted { ink.dim } else { ink.text });
}

/// The slider's value under a pointer at `x`; beside the slider it stays
/// at its end.
pub(crate) fn slider_value(slider: Rect, x: f64) -> u8 {
    let thumb = Q.slider_thumb_size;
    let way = f64::from((slider.w - thumb).max(1));
    let fraction = ((x - f64::from(slider.x + thumb / 2)) / way).clamp(0.0, 1.0);
    (fraction * 100.0).round() as u8
}

/// Where an arrow key moves the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Direction {
    Left,
    Right,
    Up,
    Down,
}

/// The rectangle drawn next to `rects[from]` in `direction`: it must lie
/// wholly beyond `from` on that side; overlap across the direction counts
/// first, then the distance, then how far the middles are apart. Returns
/// its index.
pub(crate) fn neighbour(rects: &[Rect], from: usize, direction: Direction) -> Option<usize> {
    // The gap between two spans (0 when they overlap), and how far apart
    // their middles are.
    let gap =
        |a: i32, a_len: i32, b: i32, b_len: i32| (b - (a + a_len)).max(a - (b + b_len)).max(0);
    let off = |a: i32, a_len: i32, b: i32, b_len: i32| ((a + a_len / 2) - (b + b_len / 2)).abs();
    let (from_index, from) = (from, rects[from]);
    rects
        .iter()
        .enumerate()
        .filter(|&(i, _)| i != from_index)
        .filter_map(|(i, to)| {
            let ahead = match direction {
                Direction::Right => to.x - (from.x + from.w),
                Direction::Left => from.x - (to.x + to.w),
                Direction::Down => to.y - (from.y + from.h),
                Direction::Up => from.y - (to.y + to.h),
            };
            let across = match direction {
                Direction::Right | Direction::Left => (
                    gap(from.y, from.h, to.y, to.h),
                    off(from.y, from.h, to.y, to.h),
                ),
                Direction::Up | Direction::Down => (
                    gap(from.x, from.w, to.x, to.w),
                    off(from.x, from.w, to.x, to.w),
                ),
            };
            (ahead >= 0).then_some((i, (across.0, ahead, across.1)))
        })
        .min_by_key(|(_, score)| *score)
        .map(|(i, _)| i)
}
