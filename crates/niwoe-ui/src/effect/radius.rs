use niwoe_tokens::{corners, Color, Controls};
use tiny_skia::{Path, PathBuilder, PixmapMut};

use crate::paint::Rect;

/// Build a closed rounded-rectangle path for the given pixel rect. The
/// compact layout makes it square ([`corners`]).
///
/// Returns `None` for degenerate rectangles (`width <= 0` or `height <= 0`)
/// or if path finalization fails.
pub fn rounded_rect_path(rect: Rect, radius: i32) -> Option<Path> {
    path_of(rect, corners::radius(radius))
}

/// A shape with fully round ends (a circle, if `rect` is a square) in every
/// layout: switches, slider knobs, radio marks, dots, avatars.
pub fn capsule_path(rect: Rect) -> Option<Path> {
    path_of(rect, rect.width.min(rect.height))
}

fn path_of(rect: Rect, radius: i32) -> Option<Path> {
    if rect.width <= 0 || rect.height <= 0 {
        return None;
    }

    // The path stays logical, its edges come to lie on physical pixels.
    let on_canvas = crate::scale::rect(rect);
    let factor = crate::scale::current().factor();
    let x = on_canvas.x as f32 / factor;
    let y = on_canvas.y as f32 / factor;
    let w = on_canvas.width as f32 / factor;
    let h = on_canvas.height as f32 / factor;
    rounded(x, y, w, h, radius.max(0) as f32)
}

/// How far the control points of a quarter circle lie from its ends, as a
/// share of the radius.
const ARC: f32 = 0.552_284_8;

fn rounded(x: f32, y: f32, w: f32, h: f32, radius: f32) -> Option<Path> {
    if w <= 0.0 || h <= 0.0 {
        return None;
    }
    let (right, bottom) = (x + w, y + h);
    let r = radius.min(w * 0.5).min(h * 0.5);
    let mut pb = PathBuilder::new();
    if r <= 0.0 {
        pb.move_to(x, y);
        pb.line_to(right, y);
        pb.line_to(right, bottom);
        pb.line_to(x, bottom);
        pb.close();
        return pb.finish();
    }
    // From the corner to the control point.
    let c = r * (1.0 - ARC);
    pb.move_to(x + r, y);
    pb.line_to(right - r, y);
    pb.cubic_to(right - c, y, right, y + c, right, y + r);
    pb.line_to(right, bottom - r);
    pb.cubic_to(right, bottom - c, right - c, bottom, right - r, bottom);
    pb.line_to(x + r, bottom);
    pb.cubic_to(x + c, bottom, x, bottom - c, x, bottom - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + c, x + c, y, x + r, y);
    pb.close();
    pb.finish()
}

/// A line `width` wide along the inside of `rect`. It lies on whole pixels,
/// where a stroke along the edge itself would blur over two.
pub fn paint_edge(canvas: &mut PixmapMut<'_>, rect: Rect, radius: i32, color: Color, width: f32) {
    edge(canvas, rect, corners::radius(radius), color, width);
}

/// [`paint_edge`] of a [`capsule_path`].
pub fn paint_capsule_edge(canvas: &mut PixmapMut<'_>, rect: Rect, color: Color, width: f32) {
    edge(canvas, rect, rect.width.min(rect.height), color, width);
}

/// The fill of a [`capsule_path`].
pub fn paint_capsule(canvas: &mut PixmapMut<'_>, rect: Rect, color: Color) {
    if let Some(path) = capsule_path(rect) {
        super::paint_fill(canvas, &path, color);
    }
}

fn edge(canvas: &mut PixmapMut<'_>, rect: Rect, radius: i32, color: Color, width: f32) {
    let factor = crate::scale::current().factor();
    let on_canvas = crate::scale::rect(rect);
    let width = (width * factor).round().max(1.0) / factor;
    let path = rounded(
        on_canvas.x as f32 / factor + width / 2.0,
        on_canvas.y as f32 / factor + width / 2.0,
        on_canvas.width as f32 / factor - width,
        on_canvas.height as f32 / factor - width,
        (radius as f32 - width / 2.0).max(0.0),
    );
    if let Some(path) = path {
        super::paint_border(canvas, &path, color, width);
    }
}

/// The ground of a button: its fill and the rim that sets it apart from a
/// plain surface.
pub fn paint_button_ground(
    canvas: &mut PixmapMut<'_>,
    rect: Rect,
    radius: i32,
    fill: Color,
    rim: Color,
) {
    if let Some(path) = rounded_rect_path(rect, radius) {
        super::paint_fill(canvas, &path, fill);
    }
    paint_edge(canvas, rect, radius, rim, Controls::BORDER as f32);
}

#[cfg(test)]
mod tests {
    use super::rounded_rect_path;
    use crate::paint::Rect;

    fn assert_bounds_eq(bounds: tiny_skia::Rect, rect: Rect) {
        let eps = 0.001_f32;
        assert!((bounds.left() - rect.x as f32).abs() < eps);
        assert!((bounds.top() - rect.y as f32).abs() < eps);
        assert!((bounds.width() - rect.width as f32).abs() < eps);
        assert!((bounds.height() - rect.height as f32).abs() < eps);
    }

    #[test]
    fn radius_zero_matches_rect_bounds() {
        let rect = Rect {
            x: 4,
            y: 6,
            width: 40,
            height: 20,
        };
        let path = rounded_rect_path(rect, 0).expect("path");
        assert_bounds_eq(path.bounds(), rect);
    }

    #[test]
    fn positive_radius_produces_non_empty_path() {
        let rect = Rect {
            x: 10,
            y: 12,
            width: 80,
            height: 32,
        };
        let path = rounded_rect_path(rect, 8).expect("path");
        assert!(!path.is_empty());
        assert_bounds_eq(path.bounds(), rect);
    }

    #[test]
    fn a_full_radius_draws_a_circle() {
        let side = 40;
        let rect = Rect {
            x: 0,
            y: 0,
            width: side,
            height: side,
        };
        let mut picture = tiny_skia::Pixmap::new(side as u32, side as u32).unwrap();
        let path = rounded_rect_path(rect, side / 2).unwrap();
        crate::effect::paint_fill(
            &mut picture.as_mut(),
            &path,
            niwoe_tokens::Color::rgb(255, 255, 255),
        );
        let covered: f32 = picture
            .pixels()
            .iter()
            .map(|p| f32::from(p.alpha()) / 255.0)
            .sum();
        let circle = std::f32::consts::PI * 20.0 * 20.0;
        assert!((covered - circle).abs() < circle * 0.01, "{covered}");
    }

    #[test]
    fn the_compact_layout_squares_a_rectangle_but_no_capsule() {
        let rect = Rect {
            x: 0,
            y: 0,
            width: 20,
            height: 20,
        };
        let corner = |path: tiny_skia::Path| {
            let mut picture = tiny_skia::Pixmap::new(20, 20).unwrap();
            let white = niwoe_tokens::Color::rgb(255, 255, 255);
            crate::effect::paint_fill(&mut picture.as_mut(), &path, white);
            picture.pixel(0, 0).unwrap().alpha()
        };
        assert_eq!(corner(rounded_rect_path(rect, 8).unwrap()), 0);
        niwoe_tokens::corners::with_square(true, || {
            assert_eq!(corner(rounded_rect_path(rect, 8).unwrap()), 255);
            assert_eq!(corner(super::capsule_path(rect).unwrap()), 0);
        });
    }

    #[test]
    fn an_edge_is_one_sharp_pixel_inside() {
        let mut picture = tiny_skia::Pixmap::new(20, 20).unwrap();
        let rect = Rect {
            x: 2,
            y: 2,
            width: 16,
            height: 16,
        };
        let white = niwoe_tokens::Color::rgb(255, 255, 255);
        super::paint_edge(&mut picture.as_mut(), rect, 0, white, 1.0);
        let row: Vec<u8> = (0..5)
            .map(|x| picture.pixel(x, 10).unwrap().alpha())
            .collect();
        assert_eq!(row, [0, 0, 255, 0, 0]);
    }

    #[test]
    fn radius_is_clamped_to_half_extent() {
        let rect = Rect {
            x: 2,
            y: 2,
            width: 12,
            height: 8,
        };
        let path = rounded_rect_path(rect, 100).expect("path");
        assert!(!path.is_empty());
        assert_bounds_eq(path.bounds(), rect);
    }

    #[test]
    fn degenerate_rect_returns_none() {
        assert!(rounded_rect_path(
            Rect {
                x: 0,
                y: 0,
                width: 0,
                height: 8
            },
            4
        )
        .is_none());
        assert!(rounded_rect_path(
            Rect {
                x: 0,
                y: 0,
                width: 8,
                height: -1
            },
            4
        )
        .is_none());
    }
}
