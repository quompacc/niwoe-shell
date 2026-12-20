//! Drawing primitives of the lock screen and the login: text laid out by
//! its line box, symbols centred on a line, rounded shapes, fills and
//! strokes on a tiny-skia pixmap.

use niwoe_tokens::Color;
use niwoe_ui::effect::{symbol_icon, Symbol};
use tiny_skia::{
    FillRule, Paint, Path, PathBuilder, PixmapMut, PixmapPaint, Rect, Stroke, Transform,
};

/// Height of one line of UI text at `size`.
pub fn line_height(size: f32) -> f32 {
    let (ascent, descent) = niwoe_ui::ui_line_metrics(size);
    ascent - descent
}

/// Text whose line box starts at `top`.
pub fn text(out: &mut PixmapMut, s: &str, size: f32, x: f32, top: f32, color: Color) {
    let (ascent, _) = niwoe_ui::ui_line_metrics(size);
    niwoe_ui::paint_text(
        out,
        s,
        x.round() as i32,
        (top + ascent).round() as i32,
        size,
        color,
    );
}

/// Text centred on `cx`, its line box starting at `top`.
pub fn text_centered(out: &mut PixmapMut, s: &str, size: f32, cx: f32, top: f32, color: Color) {
    let (w, _) = niwoe_ui::measure_text(s, size);
    text(out, s, size, cx - w as f32 / 2.0, top, color);
}

/// A symbol `size` px square, left edge at `x`, centred on `middle`.
pub fn symbol(out: &mut PixmapMut, symbol: Symbol, color: Color, size: u32, x: f32, middle: f32) {
    if let Some(icon) = symbol_icon(symbol, color, size) {
        out.draw_pixmap(
            x.round() as i32,
            (middle - size as f32 / 2.0).round() as i32,
            icon.as_ref().as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

pub fn with_alpha(color: Color, alpha: u8) -> Color {
    Color::rgba(color.r, color.g, color.b, alpha)
}

/// A rectangle with corners of radius `r` (clamped to half the shorter
/// side); `None` for an empty one.
pub fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let r = r.min(w / 2.0).min(h / 2.0).max(0.0);
    let rect = Rect::from_xywh(x, y, w, h)?;
    if r <= 0.0 {
        return Some(PathBuilder::from_rect(rect));
    }
    // A circle's quarter as one cubic.
    let k = 0.552_284_8 * r;
    let (x1, y1) = (x + w, y + h);
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x1 - r, y);
    pb.cubic_to(x1 - r + k, y, x1, y + r - k, x1, y + r);
    pb.line_to(x1, y1 - r);
    pb.cubic_to(x1, y1 - r + k, x1 - r + k, y1, x1 - r, y1);
    pb.line_to(x + r, y1);
    pb.cubic_to(x + r - k, y1, x, y1 - r + k, x, y1 - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

fn paint_of(color: Color) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color_rgba8(color.r, color.g, color.b, color.a);
    paint.anti_alias = true;
    paint
}

pub fn fill(out: &mut PixmapMut, path: &Path, color: Color) {
    out.fill_path(
        path,
        &paint_of(color),
        FillRule::Winding,
        Transform::identity(),
        None,
    );
}

pub fn stroke(out: &mut PixmapMut, path: &Path, color: Color, width: f32) {
    let stroke = Stroke {
        width,
        ..Stroke::default()
    };
    out.stroke_path(path, &paint_of(color), &stroke, Transform::identity(), None);
}
