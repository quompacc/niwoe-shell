//! Drawing helpers shared by every Control Center page (settings and the
//! Leiste). Pure geometry and paint calls, no state.
use niwoe_tokens::Color;
use niwoe_ui::{
    effect::{measure_text, paint_fill, paint_text, rounded_rect_path, ui_line_metrics},
    paint::Rect,
};
use tiny_skia::PixmapMut;

pub(crate) fn fill(pm: &mut PixmapMut<'_>, rect: Rect, color: Color, radius: i32) {
    if let Some(path) = rounded_rect_path(rect, radius) {
        paint_fill(pm, &path, color);
    }
}

pub(crate) fn centered_baseline(rect: Rect, size: f32) -> i32 {
    let (ascent, descent) = ui_line_metrics(size);
    (rect.y as f32 + (rect.height as f32 + ascent + descent) / 2.0).round() as i32
}

pub(crate) fn paint_text_left_centered(
    pm: &mut PixmapMut<'_>,
    text: &str,
    x: i32,
    rect: Rect,
    size: f32,
    color: Color,
) {
    paint_text(pm, text, x, centered_baseline(rect, size), size, color);
}

pub(crate) fn paint_text_centered(
    pm: &mut PixmapMut<'_>,
    text: &str,
    rect: Rect,
    size: f32,
    color: Color,
) {
    let width = measure_text(text, size).0;
    paint_text_left_centered(
        pm,
        text,
        rect.x + (rect.width - width) / 2,
        rect,
        size,
        color,
    );
}

/// The settings card's glass, as the Hub's: one tint, rim and radius for
/// every page of the card.
pub(crate) fn paint_card(
    pm: &mut PixmapMut<'_>,
    width: u32,
    height: u32,
    config: &niwoe_config::ThemeConfig,
) {
    let surface = niwoe_config::ThemeSurface::Launcher;
    crate::glass_card::paint_glass(
        pm,
        Rect {
            x: 0,
            y: 0,
            width: width as i32,
            height: height as i32,
        },
        crate::ui::tokens::surface_radius_from_config(config, surface),
        config,
        surface,
    );
}
