//! Drawing helpers shared by every Control Center page (settings, Leiste and
//! the remaining room pages). Pure geometry and paint calls, no state.
use niwoe_tokens::{Color, Radius};
use niwoe_ui::{
    effect::{
        measure_text, paint_border, paint_fill, paint_text, rounded_rect_path, ui_line_metrics,
    },
    paint::Rect,
};
use tiny_skia::PixmapMut;

pub(crate) fn alpha(color: Color, value: u8) -> Color {
    Color { a: value, ..color }
}

pub(crate) fn fill(pm: &mut PixmapMut<'_>, rect: Rect, color: Color, radius: i32) {
    if let Some(path) = rounded_rect_path(rect, radius) {
        paint_fill(pm, &path, color);
    }
}

pub(crate) fn outline(pm: &mut PixmapMut<'_>, rect: Rect, color: Color, width: i32) {
    if let Some(path) = rounded_rect_path(rect, Radius::DEFAULT.sm) {
        paint_border(pm, &path, color, width as f32);
    }
}

pub(crate) fn contains(rect: Rect, x: i32, y: i32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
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

/// Sidebar for pages that only hold the theme configuration.
pub(crate) fn draw_sidebar(
    pm: &mut PixmapMut<'_>,
    height: u32,
    active: super::Page,
    configuring: bool,
    config: &niwoe_config::ThemeConfig,
) {
    super::draw_sidebar(
        pm,
        height,
        active,
        configuring,
        &crate::ui::tokens::theme_from_config(config),
    );
}
