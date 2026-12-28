//! Drawing helpers shared by every Control Center page (settings and the
//! Leiste). Pure geometry and paint calls, no state.
use niwoe_tokens::{Color, FileDialog};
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

/// The window's ground: the glass of every program window, and the
/// navigation's tint with its edge, as beside the file manager's folders.
pub(crate) fn paint_ground(
    pm: &mut PixmapMut<'_>,
    (width, height): (u32, u32),
    palette: niwoe_tokens::Palette,
    ground: Color,
) {
    let all = Rect {
        x: 0,
        y: 0,
        width: width as i32,
        height: height as i32,
    };
    fill(pm, all, ground, 0);
    let side = Rect {
        width: niwoe_tokens::ControlCenter::DEFAULT.sidebar_width,
        ..all
    };
    fill(pm, side, FileDialog::sidebar(palette), 0);
    let edge = Rect {
        x: side.width - 1,
        width: 1,
        ..all
    };
    fill(pm, edge, FileDialog::selected(palette), 0);
}
