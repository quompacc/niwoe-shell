//! Drawing the brand (`niwoe_tokens::brand`): the wordmark and the mark
//! "OE", scaled to any size, with round caps and joins as in the SVG
//! originals. One painter for the bar, the boot, the login and the
//! settings, so they cannot drift apart.

use niwoe_tokens::brand::{BrandColors, Mark, Shape};
use tiny_skia::{
    FillRule, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapMut, Rect, Stroke, Transform,
};

/// Draw `mark` in `colors`; `transform` maps the mark's SVG units to the
/// canvas.
pub fn paint_mark(
    canvas: &mut PixmapMut<'_>,
    mark: &Mark,
    colors: BrandColors,
    transform: Transform,
) {
    let stroke = Stroke {
        width: mark.stroke,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    let on_canvas = transform.post_concat(crate::scale::transform());
    for shape in mark.shapes {
        let (path, role, filled) = match *shape {
            Shape::Line { points, role } => {
                let mut pb = PathBuilder::new();
                for (i, &(x, y)) in points.iter().enumerate() {
                    if i == 0 {
                        pb.move_to(x, y);
                    } else {
                        pb.line_to(x, y);
                    }
                }
                (pb.finish(), role, false)
            }
            Shape::Ring { cx, cy, r, role } => (circle(cx, cy, r), role, false),
            Shape::Bar {
                x,
                y,
                w,
                h,
                radius,
                role,
            } => (rounded(x, y, w, h, radius), role, true),
        };
        let Some(path) = path else {
            continue;
        };
        let c = colors.of(role);
        let mut paint = Paint {
            anti_alias: true,
            ..Paint::default()
        };
        paint.set_color_rgba8(c.r, c.g, c.b, c.a);
        if filled {
            canvas.fill_path(&path, &paint, FillRule::Winding, on_canvas, None);
        } else {
            canvas.stroke_path(&path, &paint, &stroke, on_canvas, None);
        }
    }
}

/// The transform that draws `mark`'s ink `ink_height` pixels high with
/// its centre on `(cx, cy)`.
pub fn ink_transform(mark: &Mark, cx: f32, cy: f32, ink_height: f32) -> Transform {
    let [x0, y0, x1, y1] = mark.ink();
    let s = ink_height / (y1 - y0);
    Transform::from_row(
        s,
        0.0,
        0.0,
        s,
        cx - (x0 + x1) / 2.0 * s,
        cy - (y0 + y1) / 2.0 * s,
    )
}

/// The transform that draws `mark`'s view box as a square `size` pixels
/// wide with its top left corner on `(x, y)`, as an SVG viewer would.
pub fn box_transform(mark: &Mark, x: f32, y: f32, size: f32) -> Transform {
    let [vx, vy, vw, _] = mark.view_box;
    let s = size / vw;
    Transform::from_row(s, 0.0, 0.0, s, x - vx * s, y - vy * s)
}

/// `mark` with its ink `ink_height` pixels high, on a picture cut to the
/// ink (rounded up to whole pixels, the ink at the top left), rasterized
/// for the current scale.
pub fn render_mark(mark: &Mark, ink_height: f32, colors: BrandColors) -> Option<Pixmap> {
    let s = ink_height / mark.ink_height();
    let (w, h) = (mark.ink_width() * s, ink_height);
    let factor = crate::scale::current().factor();
    let mut out = Pixmap::new((w * factor).ceil() as u32, (h * factor).ceil() as u32)?;
    paint_mark(
        &mut out.as_mut(),
        mark,
        colors,
        ink_transform(mark, w / 2.0, h / 2.0, ink_height),
    );
    Some(out)
}

/// A circle as four cubic quarter arcs, the way SVG renderers build it,
/// starting on the right.
fn circle(cx: f32, cy: f32, r: f32) -> Option<tiny_skia::Path> {
    let k = r * KAPPA;
    let mut pb = PathBuilder::new();
    pb.move_to(cx + r, cy);
    pb.cubic_to(cx + r, cy + k, cx + k, cy + r, cx, cy + r);
    pb.cubic_to(cx - k, cy + r, cx - r, cy + k, cx - r, cy);
    pb.cubic_to(cx - r, cy - k, cx - k, cy - r, cx, cy - r);
    pb.cubic_to(cx + k, cy - r, cx + r, cy - k, cx + r, cy);
    pb.close();
    pb.finish()
}

/// Control point distance of a cubic quarter circle of radius 1,
/// 4/3 · tan(π/8).
const KAPPA: f32 = 0.552_284_8;

fn rounded(x: f32, y: f32, w: f32, h: f32, r: f32) -> Option<tiny_skia::Path> {
    let r = r.min(w / 2.0).min(h / 2.0);
    if r <= 0.0 {
        return Some(PathBuilder::from_rect(Rect::from_xywh(x, y, w, h)?));
    }
    // Circular corners as cubic curves (kappa for a quarter circle).
    let k = r * KAPPA;
    let mut pb = PathBuilder::new();
    pb.move_to(x + r, y);
    pb.line_to(x + w - r, y);
    pb.cubic_to(x + w - r + k, y, x + w, y + r - k, x + w, y + r);
    pb.line_to(x + w, y + h - r);
    pb.cubic_to(x + w, y + h - r + k, x + w - r + k, y + h, x + w - r, y + h);
    pb.line_to(x + r, y + h);
    pb.cubic_to(x + r - k, y + h, x, y + h - r + k, x, y + h - r);
    pb.line_to(x, y + r);
    pb.cubic_to(x, y + r - k, x + r - k, y, x + r, y);
    pb.close();
    pb.finish()
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_tokens::brand::Brand;

    fn inked(p: &Pixmap) -> (u32, u32, u32, u32) {
        let (mut x0, mut y0, mut x1, mut y1) = (u32::MAX, u32::MAX, 0, 0);
        for y in 0..p.height() {
            for x in 0..p.width() {
                if p.pixel(x, y).is_some_and(|c| c.alpha() > 0) {
                    (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
                }
            }
        }
        (x0, y0, x1, y1)
    }

    #[test]
    fn the_wordmark_is_cut_to_its_ink() {
        let mark = render_mark(&Brand::WORDMARK, 40.0, BrandColors::DARK).unwrap();
        assert_eq!(mark.height(), 40);
        // 633 by 139 units.
        assert_eq!(mark.width(), (633.0f32 * 40.0 / 139.0).ceil() as u32);
        let (x0, y0, x1, y1) = inked(&mark);
        assert_eq!((x0, y0), (0, 0));
        assert_eq!((x1, y1), (mark.width() - 1, 39));
    }

    #[test]
    fn every_part_takes_its_colour() {
        let colors = BrandColors::LIGHT;
        let s = 2.0;
        let mut out = Pixmap::new(32, 32).unwrap();
        paint_mark(
            &mut out.as_mut(),
            &Brand::SYMBOL_SMALL,
            colors,
            Transform::from_scale(s, s),
        );
        let at = |x: f32, y: f32| {
            let c = out
                .pixel((x * s) as u32, (y * s) as u32)
                .unwrap()
                .demultiply();
            (c.red(), c.green(), c.blue(), c.alpha())
        };
        let want = |c: niwoe_tokens::Color| (c.r, c.g, c.b, 255);
        // The ring's left side, the top bar, the middle and the lower bar.
        assert_eq!(at(1.5, 8.0), want(colors.ring));
        assert_eq!(at(13.0, 4.0), want(colors.top));
        assert_eq!(at(13.0, 8.0), want(colors.ink));
        assert_eq!(at(13.0, 12.0), want(colors.ink));
        // Inside the ring nothing.
        assert_eq!(at(5.0, 8.0).3, 0);
    }

    #[test]
    fn the_ink_centre_lands_where_asked() {
        let mut out = Pixmap::new(100, 60).unwrap();
        let t = ink_transform(&Brand::SYMBOL, 50.0, 30.0, 40.0);
        paint_mark(&mut out.as_mut(), &Brand::SYMBOL, BrandColors::DARK, t);
        let (x0, y0, x1, y1) = inked(&out);
        assert!(((x0 + x1) as i32 - 99).abs() <= 1, "{x0}..{x1}");
        assert!(((y0 + y1) as i32 - 59).abs() <= 1, "{y0}..{y1}");
        assert_eq!(y1 - y0 + 1, 40);
    }
}
