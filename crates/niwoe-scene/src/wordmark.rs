//! The wordmark NIWOE (`niwoe_tokens::Brand::WORDMARK`, the user's
//! originals of 20.12.2026). It stands large in the middle of the boot
//! picture and small at the top of the login. It is drawn once per size
//! into its own picture, cut to the ink, so it can be placed by its
//! visible edges and scaled while it moves.

use niwoe_tokens::{Brand, BrandColors};
use tiny_skia::{FilterQuality, Pixmap, PixmapMut, PixmapPaint, Transform};

/// The wordmark with its ink `height` pixels high in `colors`, cut to its
/// ink.
pub fn render(height: f32, colors: BrandColors) -> Option<Pixmap> {
    niwoe_ui::brand::render_mark(&Brand::WORDMARK, height, colors)
}

/// Draw `mark` with its ink centred on `(cx, cy)` in canvas pixels, scaled by `scale`, at
/// `opacity`.
pub fn place(out: &mut PixmapMut, mark: &Pixmap, cx: f32, cy: f32, scale: f32, opacity: f32) {
    if opacity <= 0.0 {
        return;
    }
    let (w, h) = (mark.width() as f32 * scale, mark.height() as f32 * scale);
    let paint = PixmapPaint {
        opacity: opacity.min(1.0),
        quality: if scale == 1.0 {
            FilterQuality::Nearest
        } else {
            FilterQuality::Bicubic
        },
        ..PixmapPaint::default()
    };
    if scale == 1.0 {
        // Unscaled on whole pixels: as sharp as it was drawn. Rounded down
        // like Plymouth's `Math.Int`, so the boot picture and the login's
        // first picture agree to the pixel for odd widths too.
        let (x, y) = ((cx - w / 2.0).floor() as i32, (cy - h / 2.0).floor() as i32);
        out.draw_pixmap(x, y, mark.as_ref(), &paint, Transform::identity(), None);
        return;
    }
    let transform = Transform::from_row(scale, 0.0, 0.0, scale, cx - w / 2.0, cy - h / 2.0);
    out.draw_pixmap(0, 0, mark.as_ref(), &paint, transform, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_tokens::{Boot, Login};

    #[test]
    fn the_wordmark_is_cut_to_its_ink_and_wider_with_size() {
        let boot = Boot::DEFAULT;
        let big = render(boot.wordmark_height, boot.wordmark_colors()).unwrap();
        let small = render(Login::DEFAULT.wordmark_height, BrandColors::LIGHT).unwrap();
        assert!(big.width() > small.width() * 2);
        assert_eq!(big.height(), boot.wordmark_height.ceil() as u32);
        // Cut to the ink: the first and last column carry ink.
        let column_has_ink = |p: &Pixmap, x: u32| {
            (0..p.height()).any(|y| p.pixel(x, y).is_some_and(|c| c.alpha() > 0))
        };
        assert!(column_has_ink(&big, 0) && column_has_ink(&big, big.width() - 1));
    }

    #[test]
    fn placing_centres_the_ink() {
        let mark = render(18.0, BrandColors::DARK).unwrap();
        let mut out = Pixmap::new(200, 100).unwrap();
        place(&mut out.as_mut(), &mark, 100.0, 50.0, 1.0, 1.0);
        let inked: Vec<u32> = (0..200)
            .filter(|&x| (0..100).any(|y| out.pixel(x, y).is_some_and(|c| c.alpha() > 0)))
            .collect();
        let (first, last) = (inked[0], *inked.last().unwrap());
        assert!(((first + last) as i32 - 200).abs() <= 2, "{first}..{last}");
    }
}
