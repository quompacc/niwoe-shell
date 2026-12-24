//! Drawing primitives of the lock screen and the login: text laid out by
//! its line box, symbols centred on a line, rounded shapes, fills and
//! strokes on a tiny-skia pixmap. Sizes and positions are logical, drawn at
//! the current scale (`niwoe_ui::scale`).

use niwoe_freetype::Font;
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

/// The clock's digits in `face`, centred on `cx`, its line box starting
/// at `top`: every digit takes the width of the widest one, so the time
/// does not shift from minute to minute, and `tracking` (in em) is added
/// between the characters. Glyphs come from the face's cache after the
/// first picture; nothing is allocated then.
#[allow(clippy::too_many_arguments)]
pub fn clock_text(
    out: &mut PixmapMut,
    face: &mut Font,
    s: &str,
    size: f32,
    tracking: f32,
    cx: f32,
    top: f32,
    color: Color,
) {
    let scale = niwoe_ui::scale::current().factor();
    let (size, cx, top) = (size * scale, cx * scale, top * scale);
    let Some((ascent, _)) = face.line_metrics(size) else {
        return;
    };
    let gap = tracking * size;
    let cell = digit_cell(face, size);
    let width = clock_width(face, s, size, cell, gap);
    let baseline = (top + ascent).round() as i32;
    let (w, h) = (out.width() as i32, out.height() as i32);
    let data = out.data_mut();
    let ink = niwoe_ui::TextInk::new(color);
    let mut pen = cx - width / 2.0;
    for ch in s.chars() {
        let Some(glyph) = face.rasterize(ch, size) else {
            continue;
        };
        let advance = advance_of(ch, glyph.advance_x, cell);
        // A digit sits in the middle of its cell.
        let left = (pen + (advance - glyph.advance_x) / 2.0).round() as i32 + glyph.left;
        let glyph_top = baseline - glyph.top;
        for gy in 0..glyph.height {
            let y = glyph_top + gy as i32;
            if y < 0 || y >= h {
                continue;
            }
            for gx in 0..glyph.width {
                let x = left + gx as i32;
                let coverage = glyph.bitmap[gy * glyph.width + gx];
                if coverage == 0 || x < 0 || x >= w {
                    continue;
                }
                let i = (y as usize * w as usize + x as usize) * 4;
                niwoe_ui::blend_text_sample(&mut data[i..i + 4], ink, coverage, [0, 1, 2]);
            }
        }
        pen += advance + gap;
    }
}

/// The widest digit's advance at `size`.
fn digit_cell(face: &mut Font, size: f32) -> f32 {
    ('0'..='9')
        .filter_map(|d| face.rasterize(d, size).map(|g| g.advance_x))
        .fold(0.0, f32::max)
}

fn advance_of(ch: char, advance: f32, cell: f32) -> f32 {
    if ch.is_ascii_digit() {
        cell
    } else {
        advance
    }
}

/// The clock's width as [`clock_text`] sets it.
pub fn clock_width(face: &mut Font, s: &str, size: f32, cell: f32, gap: f32) -> f32 {
    let count = s.chars().count();
    let advances: f32 = s
        .chars()
        .map(|ch| {
            face.rasterize(ch, size)
                .map_or(0.0, |g| advance_of(ch, g.advance_x, cell))
        })
        .sum();
    advances + gap * count.saturating_sub(1) as f32
}

/// A symbol `size` px square, left edge at `x`, centred on `middle`.
pub fn symbol(out: &mut PixmapMut, symbol: Symbol, color: Color, size: u32, x: f32, middle: f32) {
    if let Some(icon) = symbol_icon(symbol, color, size) {
        out.draw_pixmap(
            niwoe_ui::scale::px(x.round() as i32),
            niwoe_ui::scale::px((middle - size as f32 / 2.0).round() as i32),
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
/// side), its edges on whole pixels of a scaled canvas; `None` for an
/// empty one. The compact layout makes it square.
pub fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    shape(x, y, w, h, niwoe_tokens::corners::radius_f(r))
}

/// A shape with fully round ends (a circle, if it is as wide as high) in
/// every layout: switches, knobs, choice marks, dots, avatars.
pub fn capsule(x: f32, y: f32, w: f32, h: f32) -> Option<Path> {
    shape(x, y, w, h, w.min(h))
}

fn shape(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<Path> {
    let (x, w) = on_pixels(x, w);
    let (y, h) = on_pixels(y, h);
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

/// A logical span whose ends lie on physical pixels when they lie on
/// logical ones. At scale 1 the span stays as it is.
fn on_pixels(start: f32, extent: f32) -> (f32, f32) {
    let scale = niwoe_ui::scale::current();
    if scale == niwoe_ui::Scale::ONE || start.fract() != 0.0 || extent.fract() != 0.0 {
        return (start, extent);
    }
    let factor = scale.factor();
    let from = (start * factor).round();
    let to = ((start + extent) * factor).round().max(from + 1.0);
    (from / factor, (to - from) / factor)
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
        niwoe_ui::scale::transform(),
        None,
    );
}

pub fn stroke(out: &mut PixmapMut, path: &Path, color: Color, width: f32) {
    let stroke = Stroke {
        width,
        ..Stroke::default()
    };
    out.stroke_path(
        path,
        &paint_of(color),
        &stroke,
        niwoe_ui::scale::transform(),
        None,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    fn face() -> Font {
        Font::from_static_bytes(niwoe_tokens::font::ADWAITA_SANS_REGULAR).unwrap()
    }

    #[test]
    fn the_clock_does_not_change_width_with_its_digits() {
        let mut face = face();
        let cell = digit_cell(&mut face, 112.0);
        let ones = clock_width(&mut face, "11:11", 112.0, cell, -2.24);
        let zeros = clock_width(&mut face, "00:00", 112.0, cell, -2.24);
        assert_eq!(ones, zeros);
        assert!(ones > 0.0);
    }

    #[test]
    fn the_clock_is_drawn_inside_the_picture() {
        let mut face = face();
        let mut picture = tiny_skia::Pixmap::new(400, 160).unwrap();
        let white = Color::rgba(255, 255, 255, 255);
        clock_text(
            &mut picture.as_mut(),
            &mut face,
            "09:41",
            112.0,
            -0.02,
            200.0,
            0.0,
            white,
        );
        let inked = picture.data().chunks(4).filter(|px| px[3] > 0).count();
        assert!(inked > 1000, "{inked}");
        // Nothing at the left and right edges: centred, not clipped.
        let edge = |x: usize| (0..160).all(|y| picture.data()[(y * 400 + x) * 4 + 3] == 0);
        assert!(edge(0) && edge(399));
    }
}
