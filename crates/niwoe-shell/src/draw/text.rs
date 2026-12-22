//! Shell text rendering. Glyphs are rasterized through FreeType so small UI
//! text gets TrueType hinting before being blended into the premultiplied BGRA
//! `Painter` buffer through `niwoe_ui::blend_text_sample`.
//!
//! The face is the one UI face of `niwoe_ui` (`with_ui_face`): the theme
//! family resolved through fontconfig by `font_resolve::apply_theme_ui_font`,
//! else the embedded Adwaita Sans. One face and one glyph cache per process.

use niwoe_config::Color;
use niwoe_ui::{blend_text_sample, with_ui_face, TextInk};

use super::painter::Painter;

pub struct TextRenderer {
    size_px: f32,
}

impl TextRenderer {
    /// Text at `pixels` in the UI face.
    pub fn new(pixels: u32) -> Option<Self> {
        Some(Self {
            size_px: pixels as f32,
        })
    }

    pub fn draw_text(
        &mut self,
        painter: &mut Painter<'_>,
        text: &str,
        x: i32,
        baseline: i32,
        max_w: i32,
        color: Color,
    ) -> bool {
        with_ui_face(|font| self.draw_with(font, painter, text, x, baseline, max_w, color))
            .unwrap_or(false)
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_with(
        &self,
        font: &mut niwoe_freetype::Font,
        painter: &mut Painter<'_>,
        text: &str,
        x: i32,
        baseline: i32,
        max_w: i32,
        color: Color,
    ) -> bool {
        let ink = TextInk::new(color);
        let (w, h) = (painter.px_w, painter.px_h);
        let scale = niwoe_ui::scale::current();
        let size_px = self.size_px * scale.factor();
        let end_x = scale.px(x + max_w);
        let (x, baseline) = (scale.px(x), scale.px(baseline));
        let mut pen_x = x as f32;
        let mut drew = false;

        for ch in text.chars() {
            if pen_x.round() as i32 >= end_x {
                break;
            }
            let Some(glyph) = font.rasterize(ch, size_px) else {
                return false;
            };
            let left = pen_x.round() as i32 + glyph.left;
            let top = baseline - glyph.top;
            for gy in 0..glyph.height {
                let dy = top + gy as i32;
                if dy < 0 || dy >= h {
                    continue;
                }
                for gx in 0..glyph.width {
                    let dx = left + gx as i32;
                    if dx < 0 || dx >= w {
                        continue;
                    }
                    let alpha = glyph.bitmap[gy * glyph.width + gx];
                    if alpha == 0 {
                        continue;
                    }
                    let idx = (dy as usize * w as usize + dx as usize) * 4;
                    // BGRA byte order: R, G, B live at offsets 2, 1, 0.
                    blend_text_sample(&mut painter.data[idx..idx + 4], ink, alpha, [2, 1, 0]);
                    drew = true;
                }
            }
            pen_x += glyph.advance_x;
        }

        drew
    }

    pub fn measure_text(&mut self, text: &str) -> i32 {
        niwoe_ui::measure_text(text, self.size_px).0
    }
}

#[cfg(test)]
mod tests {
    use super::TextRenderer;

    #[test]
    fn test_renderer_creates_from_embedded_font() {
        assert!(TextRenderer::new(12).is_some());
    }

    #[test]
    fn measure_text_is_monotonic_for_longer_strings() {
        let Some(mut renderer) = TextRenderer::new(13) else {
            return;
        };
        let short = renderer.measure_text("A");
        let long = renderer.measure_text("AA");
        assert!(long >= short);
    }

    #[test]
    fn measure_text_empty_is_zero() {
        let mut renderer = TextRenderer::new(13).expect("renderer");
        assert_eq!(renderer.measure_text(""), 0);
    }
}
