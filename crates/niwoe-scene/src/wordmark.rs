//! The wordmark NIWOE (approved draft "NIWOE Boot und Login"): Inter
//! semibold in capitals with wide letter spacing. It stands large in the
//! middle of the boot picture and small at the top of the login. It is
//! drawn once per size into its own picture, cut to the ink, so it can be
//! placed by its visible edges and scaled while it moves.

use niwoe_freetype::Font;
use niwoe_tokens::{Boot, Color};
use tiny_skia::{FilterQuality, Pixmap, PixmapMut, PixmapPaint, Transform};

/// The wordmark's face: Inter semibold through fontconfig, or `None` for
/// the built-in UI face when fontconfig finds nothing usable.
pub fn load_face() -> Option<Font> {
    let boot = Boot::DEFAULT;
    let path = niwoe_freetype::fontconfig::resolve(boot.wordmark_family)?;
    let font = std::fs::read(&path).ok().and_then(Font::from_bytes)?;
    if !font.has_glyphs(boot.wordmark) {
        tracing::warn!(?path, "wordmark face lacks letters; using the UI face");
        return None;
    }
    tracing::info!(?path, "wordmark face");
    Some(font)
}

/// The wordmark at `size` in `color`, cut to its ink. `face` is the face
/// from [`load_face`]; without one the UI face draws it.
pub fn render(face: Option<&mut Font>, size: f32, color: Color) -> Option<Pixmap> {
    match face {
        Some(font) => render_with(font, size, color),
        None => niwoe_ui::with_ui_face(|font| render_with(font, size, color)).flatten(),
    }
}

fn render_with(font: &mut Font, size: f32, color: Color) -> Option<Pixmap> {
    let boot = Boot::DEFAULT;
    let tracking = boot.wordmark_tracking * size;
    let count = boot.wordmark.chars().count();
    // First the ink's extent around a baseline at 0, then the glyphs.
    let (mut x0, mut y0, mut x1, mut y1) = (i32::MAX, i32::MAX, i32::MIN, i32::MIN);
    let mut pen = 0.0f32;
    for (i, ch) in boot.wordmark.chars().enumerate() {
        let glyph = font.rasterize(ch, size)?;
        if glyph.width > 0 && glyph.height > 0 {
            let left = pen.round() as i32 + glyph.left;
            x0 = x0.min(left);
            x1 = x1.max(left + glyph.width as i32);
            y0 = y0.min(-glyph.top);
            y1 = y1.max(-glyph.top + glyph.height as i32);
        }
        pen += glyph.advance_x + if i + 1 < count { tracking } else { 0.0 };
    }
    if x0 >= x1 || y0 >= y1 {
        return None;
    }
    let (w, h) = ((x1 - x0) as u32, (y1 - y0) as u32);
    let mut out = Pixmap::new(w, h)?;
    let data = out.data_mut();
    let ink = niwoe_ui::TextInk::new(color);
    let mut pen = 0.0f32;
    for ch in boot.wordmark.chars() {
        let glyph = font.rasterize(ch, size)?;
        let left = pen.round() as i32 + glyph.left - x0;
        let top = -glyph.top - y0;
        for gy in 0..glyph.height {
            for gx in 0..glyph.width {
                let coverage = glyph.bitmap[gy * glyph.width + gx];
                let (x, y) = (left + gx as i32, top + gy as i32);
                if coverage == 0 || x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                    continue;
                }
                let i = (y as usize * w as usize + x as usize) * 4;
                niwoe_ui::blend_text_sample(&mut data[i..i + 4], ink, coverage, [0, 1, 2]);
            }
        }
        pen += glyph.advance_x + tracking;
    }
    Some(out)
}

/// Draw `mark` with its ink centred on `(cx, cy)`, scaled by `scale`, at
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
        // Unscaled on whole pixels: as sharp as it was drawn.
        let (x, y) = ((cx - w / 2.0).round() as i32, (cy - h / 2.0).round() as i32);
        out.draw_pixmap(x, y, mark.as_ref(), &paint, Transform::identity(), None);
        return;
    }
    let transform = Transform::from_row(scale, 0.0, 0.0, scale, cx - w / 2.0, cy - h / 2.0);
    out.draw_pixmap(0, 0, mark.as_ref(), &paint, transform, None);
}

#[cfg(test)]
mod tests {
    use super::*;
    use niwoe_tokens::{Login, Palette};

    #[test]
    fn the_wordmark_is_cut_to_its_ink_and_wider_with_size() {
        let boot = Boot::DEFAULT;
        let big = render(None, boot.wordmark_size, Palette::DARK.text).unwrap();
        let small = render(None, Login::DEFAULT.wordmark_size, Palette::DARK.text).unwrap();
        assert!(big.width() > small.width() * 2);
        // Capitals: the ink is about as high as the cap height.
        assert!(big.height() < boot.wordmark_size as u32);
        // Cut to the ink: the first and last column carry ink.
        let column_has_ink = |p: &Pixmap, x: u32| {
            (0..p.height()).any(|y| p.pixel(x, y).is_some_and(|c| c.alpha() > 0))
        };
        assert!(column_has_ink(&big, 0) && column_has_ink(&big, big.width() - 1));
    }

    #[test]
    fn placing_centres_the_ink() {
        let mark = render(None, 18.0, Palette::DARK.text).unwrap();
        let mut out = Pixmap::new(200, 100).unwrap();
        place(&mut out.as_mut(), &mark, 100.0, 50.0, 1.0, 1.0);
        let inked: Vec<u32> = (0..200)
            .filter(|&x| (0..100).any(|y| out.pixel(x, y).is_some_and(|c| c.alpha() > 0)))
            .collect();
        let (first, last) = (inked[0], *inked.last().unwrap());
        assert!(((first + last) as i32 - 200).abs() <= 2, "{first}..{last}");
    }
}
