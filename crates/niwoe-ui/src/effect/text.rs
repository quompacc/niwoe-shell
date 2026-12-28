//! Text rendering for NIWOE UI surfaces.
//!
//! FreeType is the primary rasterizer because it applies TrueType hinting for
//! small UI text. Fontdue remains as the pure-Rust fallback and metrics parser.

use std::sync::{Mutex, OnceLock};

use fontdue::{Font, FontSettings};
use niwoe_freetype::Font as FreeTypeFont;
use tiny_skia::PixmapMut;

use crate::paint::Rect;
use crate::style::Color;

const UI_FONT_DATA: &[u8] = niwoe_tokens::font::ADWAITA_SANS_REGULAR;

// Keep glyph coverage unmodified. FreeType already applies grayscale coverage
// and TrueType hinting; extra stem darkening makes dark text on light themes
// look ragged on translucent surfaces.
const COVERAGE_GAMMA: f32 = 1.0;

#[inline]
fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

#[inline]
fn linear_to_srgb(c: f32) -> f32 {
    if c <= 0.003_130_8 {
        c * 12.92
    } else {
        1.055 * c.powf(1.0 / 2.4) - 0.055
    }
}

/// Pre-tonemapped text colour, computed once per run and reused for each glyph
/// pixel by [`blend_text_sample`].
#[derive(Clone, Copy)]
pub struct TextInk {
    src_lin: [f32; 3],
    alpha: f32,
}

impl TextInk {
    pub fn new(color: Color) -> Self {
        Self {
            src_lin: [
                srgb_to_linear(color.r as f32 / 255.0),
                srgb_to_linear(color.g as f32 / 255.0),
                srgb_to_linear(color.b as f32 / 255.0),
            ],
            alpha: color.a as f32 / 255.0,
        }
    }
}

/// Blend one glyph coverage sample into a premultiplied 4-byte pixel, using the
/// UI text gamma + stem-darkening and a gamma-correct linear "over". `rgb` gives
/// the byte positions of the R, G, B channels (alpha is byte 3): `[0, 1, 2]` for
/// RGBA, `[2, 1, 0]` for BGRA. The single home of the text blend, shared by the
/// fontdue `paint_text` (tiny-skia RGBA) and the shell `Painter` glyph path
/// (premultiplied BGRA).
pub fn blend_text_sample(px: &mut [u8], ink: TextInk, coverage: u8, rgb: [usize; 3]) {
    if coverage == 0 {
        return;
    }
    let cov = (coverage as f32 / 255.0).powf(COVERAGE_GAMMA) * ink.alpha;
    let dst_a = px[3] as f32 / 255.0;
    let dst_lin = if dst_a <= 0.0 {
        [0.0f32; 3]
    } else {
        [
            srgb_to_linear(((px[rgb[0]] as f32 / 255.0) / dst_a).min(1.0)),
            srgb_to_linear(((px[rgb[1]] as f32 / 255.0) / dst_a).min(1.0)),
            srgb_to_linear(((px[rgb[2]] as f32 / 255.0) / dst_a).min(1.0)),
        ]
    };
    let keep = dst_a * (1.0 - cov);
    let out_a = cov + keep;
    if out_a <= 0.0 {
        return;
    }
    for i in 0..3 {
        let lin = (ink.src_lin[i] * cov + dst_lin[i] * keep) / out_a;
        px[rgb[i]] = (linear_to_srgb(lin).clamp(0.0, 1.0) * out_a * 255.0).round() as u8;
    }
    px[3] = (out_a.clamp(0.0, 1.0) * 255.0).round() as u8;
}

struct BlendSampleCache {
    keys: [u32; 256],
    values: [[u8; 4]; 256],
    valid: [bool; 256],
}

impl BlendSampleCache {
    fn new() -> Self {
        Self {
            keys: [0; 256],
            values: [[0; 4]; 256],
            valid: [false; 256],
        }
    }

    fn blend(&mut self, px: &mut [u8], ink: TextInk, coverage: u8) {
        let idx = coverage as usize;
        let key = u32::from_ne_bytes([px[0], px[1], px[2], px[3]]);
        if self.valid[idx] && self.keys[idx] == key {
            px[..4].copy_from_slice(&self.values[idx]);
            return;
        }
        blend_text_sample(px, ink, coverage, [0, 1, 2]);
        self.keys[idx] = key;
        self.values[idx].copy_from_slice(&px[..4]);
        self.valid[idx] = true;
    }
}

static UI_FONT_DEFAULT: OnceLock<Font> = OnceLock::new();
static FREETYPE_FONT: OnceLock<Mutex<Option<FreeTypeFont>>> = OnceLock::new();

fn freetype_font() -> &'static Mutex<Option<FreeTypeFont>> {
    FREETYPE_FONT.get_or_init(|| Mutex::new(FreeTypeFont::from_static_bytes(UI_FONT_DATA)))
}

/// The heavier cut of the UI face, for titles and small figures. Without
/// one they are drawn in the UI face.
static STRONG_FONT: Mutex<Option<FreeTypeFont>> = Mutex::new(None);

/// Set the heavier cut; `None` or bytes that do not parse remove it.
pub fn set_strong_font(bytes: Option<Vec<u8>>) {
    if let Ok(mut strong) = STRONG_FONT.lock() {
        *strong = bytes.and_then(FreeTypeFont::from_bytes);
    }
}

/// [`measure_text`] for text drawn by [`paint_strong`].
pub fn measure_strong(text: &str, size_px: f32) -> (i32, i32) {
    let scale = crate::scale::current();
    let measured = STRONG_FONT
        .lock()
        .ok()
        .and_then(|mut face| face.as_mut()?.measure_text(text, size_px * scale.factor()));
    match measured {
        Some((width, height)) => (scale.logical_ceil(width), scale.logical_round(height)),
        None => measure_text(text, size_px),
    }
}

/// [`paint_text`] in the heavier cut.
pub fn paint_strong(
    canvas: &mut PixmapMut<'_>,
    text: &str,
    x: i32,
    baseline: i32,
    size_px: f32,
    color: Color,
) {
    let scale = crate::scale::current();
    let drawn = STRONG_FONT.lock().is_ok_and(|mut face| {
        face.as_mut().is_some_and(|font| {
            let at = (scale.px(x), scale.px(baseline));
            paint_with_face(canvas, font, text, at, size_px * scale.factor(), color)
        })
    });
    if !drawn {
        paint_text(canvas, text, x, baseline, size_px, color);
    }
}

/// Run `f` with the active UI face (FreeType). `None` if there is none.
pub fn with_ui_face<R>(f: impl FnOnce(&mut FreeTypeFont) -> R) -> Option<R> {
    let mut guard = freetype_font().lock().ok()?;
    guard.as_mut().map(f)
}

/// The embedded Adwaita Sans through fontdue. Only the fallback for when
/// FreeType cannot render: fontdue parses every outline up front (about
/// 9 MB for this face), so it is built on first use, not at startup.
fn embedded_ui_font() -> &'static Font {
    UI_FONT_DEFAULT.get_or_init(|| {
        Font::from_bytes(UI_FONT_DATA, FontSettings::default())
            .expect("embedded Adwaita Sans Regular parses")
    })
}

/// Validate coverage while loading a font, never from the paint loop.
/// Missing characters are not treated as the font's visible `.notdef` glyph.
pub fn font_supports_text(bytes: &[u8], text: &str) -> bool {
    FreeTypeFont::from_bytes(bytes.to_vec()).is_some_and(|font| font.has_glyphs(text))
}

/// The fontdue fallback face, the embedded Adwaita Sans. Text is drawn
/// and measured with the active FreeType face; this is used only when
/// FreeType fails.
pub fn ui_font() -> &'static Font {
    embedded_ui_font()
}

/// Set the active UI font from raw TTF/OTF bytes (a fontconfig-resolved
/// `theme.fonts.ui` family). Returns false (keeping the current font) if the
/// bytes do not parse. The face owns its copy of the bytes.
pub fn set_ui_font(bytes: &[u8]) -> bool {
    let Some(font) = FreeTypeFont::from_bytes(bytes.to_vec()) else {
        return false;
    };
    if let Ok(mut active) = freetype_font().lock() {
        *active = Some(font);
    }
    true
}

/// Drop any override, reverting to the embedded Adwaita Sans.
pub fn clear_ui_font() {
    if let Ok(mut active) = freetype_font().lock() {
        *active = FreeTypeFont::from_static_bytes(UI_FONT_DATA);
    }
}

/// Width and height of `text` in logical pixels, as [`paint_text`] sets it
/// at the current scale. The width is rounded up, so nothing laid out with
/// it is cut.
pub fn measure_text(text: &str, size_px: f32) -> (i32, i32) {
    if text.is_empty() {
        return (0, 0);
    }
    let scale = crate::scale::current();
    let (width, height) = measure_text_px(text, size_px * scale.factor());
    (scale.logical_ceil(width), scale.logical_round(height))
}

/// [`measure_text`] in physical pixels.
fn measure_text_px(text: &str, size_px: f32) -> (i32, i32) {
    if let Ok(mut guard) = freetype_font().lock() {
        if let Some(font) = guard.as_mut() {
            if let Some(measured) = font.measure_text(text, size_px) {
                return measured;
            }
        }
    }

    let font = ui_font();
    let mut width: f32 = 0.0;
    let mut max_above: i32 = 0;
    let mut max_below: i32 = 0;
    for c in text.chars() {
        let metrics = font.metrics(c, size_px);
        width += metrics.advance_width;
        let above = (metrics.height as i32 + metrics.ymin).max(0);
        let below = (-metrics.ymin).max(0);
        max_above = max_above.max(above);
        max_below = max_below.max(below);
    }
    (width.round() as i32, max_above + max_below)
}

/// (ascent, descent) of the active UI font at `size_px`, in logical pixels. Descent is
/// negative (below the baseline), per the usual font-metrics convention. Used
/// by client-drawn surfaces (lock screen, polkit) that lay text out by hand.
pub fn ui_line_metrics(size_px: f32) -> (f32, f32) {
    with_ui_face(|font| font.line_metrics(size_px))
        .flatten()
        .unwrap_or((size_px * 0.8, -size_px * 0.2))
}

/// The baseline of a line of text in the middle of `area`. It follows from
/// the font alone, so texts beside each other stand on one line, whatever
/// letters they have.
pub fn centered_baseline(area: Rect, size_px: f32) -> i32 {
    let (ascent, descent) = ui_line_metrics(size_px);
    (area.y as f32 + (area.height as f32 + ascent + descent) / 2.0).round() as i32
}

/// Paint `text` from the logical position `x` on `baseline`. The glyphs are
/// rasterized at the current scale.
pub fn paint_text(
    canvas: &mut PixmapMut<'_>,
    text: &str,
    x: i32,
    baseline: i32,
    size_px: f32,
    color: Color,
) {
    if text.is_empty() {
        return;
    }
    let scale = crate::scale::current();
    let (x, baseline) = (scale.px(x), scale.px(baseline));
    let size_px = size_px * scale.factor();
    if paint_text_freetype(canvas, text, x, baseline, size_px, color) {
        return;
    }

    let font = ui_font();
    let canvas_w = canvas.width() as i32;
    let canvas_h = canvas.height() as i32;
    let stride = canvas_w as usize * 4;
    let data = canvas.data_mut();

    let ink = TextInk::new(color);
    let mut blend_cache = BlendSampleCache::new();

    let mut pen_x = x as f32;
    for c in text.chars() {
        let (metrics, bitmap) = font.rasterize(c, size_px);
        let left = pen_x.round() as i32 + metrics.xmin;
        let top = baseline - metrics.height as i32 - metrics.ymin;

        let gw = metrics.width;
        let gh = metrics.height;
        for gy in 0..gh {
            let dy = top + gy as i32;
            if dy < 0 || dy >= canvas_h {
                continue;
            }
            for gx in 0..gw {
                let dx = left + gx as i32;
                if dx < 0 || dx >= canvas_w {
                    continue;
                }
                let alpha = bitmap[gy * gw + gx];
                if alpha == 0 {
                    continue;
                }
                let idx = dy as usize * stride + dx as usize * 4;
                blend_cache.blend(&mut data[idx..idx + 4], ink, alpha);
            }
        }

        pen_x += metrics.advance_width;
    }
}

/// [`paint_text`] in physical pixels; false when FreeType cannot draw it.
fn paint_text_freetype(
    canvas: &mut PixmapMut<'_>,
    text: &str,
    x: i32,
    baseline: i32,
    size_px: f32,
    color: Color,
) -> bool {
    let Ok(mut guard) = freetype_font().lock() else {
        return false;
    };
    let Some(font) = guard.as_mut() else {
        return false;
    };
    paint_with_face(canvas, font, text, (x, baseline), size_px, color)
}

/// Draw with `font` in physical pixels; false when it cannot.
pub fn paint_with_face(
    canvas: &mut PixmapMut<'_>,
    font: &mut FreeTypeFont,
    text: &str,
    (x, baseline): (i32, i32),
    size_px: f32,
    color: Color,
) -> bool {
    let canvas_w = canvas.width() as i32;
    let canvas_h = canvas.height() as i32;
    let stride = canvas_w as usize * 4;
    let data = canvas.data_mut();
    let ink = TextInk::new(color);
    let mut blend_cache = BlendSampleCache::new();
    let mut pen_x = x as f32;
    let mut drew = false;

    for ch in text.chars() {
        let Some(glyph) = font.rasterize(ch, size_px) else {
            return false;
        };
        let left = pen_x.round() as i32 + glyph.left;
        let top = baseline - glyph.top;
        // A glyph clipped by the canvas still counts as drawn: falling back
        // to fontdue would only build its 9 MB face to draw nothing.
        drew |= glyph.width > 0 && glyph.height > 0;
        for gy in 0..glyph.height {
            let dy = top + gy as i32;
            if dy < 0 || dy >= canvas_h {
                continue;
            }
            for gx in 0..glyph.width {
                let dx = left + gx as i32;
                if dx < 0 || dx >= canvas_w {
                    continue;
                }
                let alpha = glyph.bitmap[gy * glyph.width + gx];
                if alpha == 0 {
                    continue;
                }
                let idx = dy as usize * stride + dx as usize * 4;
                blend_cache.blend(&mut data[idx..idx + 4], ink, alpha);
            }
        }
        pen_x += glyph.advance_x;
    }

    drew || text.chars().all(char::is_whitespace)
}

pub fn truncate_to_fit(text: &str, max_w: i32, font_size: f32) -> String {
    if max_w <= 0 {
        return String::new();
    }
    let (w, _) = measure_text(text, font_size);
    if w <= max_w {
        return text.to_owned();
    }
    let ellipsis = "…";
    let ew = measure_text(ellipsis, font_size).0;
    let budget = max_w - ew;
    if budget <= 0 {
        return ellipsis.to_owned();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut lo = 0usize;
    let mut hi = chars.len();
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid].iter().collect();
        if measure_text(&s, font_size).0 <= budget {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    let mut result: String = chars[..lo].iter().collect();
    result.push_str(ellipsis);
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use tiny_skia::Pixmap;

    #[test]
    fn font_parses_with_line_metrics() {
        let font = ui_font();
        assert!(font.horizontal_line_metrics(14.0).is_some());
    }

    #[test]
    fn freetype_line_metrics_equal_fontdue_for_the_embedded_faces() {
        // ui_line_metrics moved from fontdue to FreeType; layout must not
        // move by a single pixel.
        for bytes in [UI_FONT_DATA] {
            let fontdue = Font::from_bytes(bytes, FontSettings::default()).expect("fontdue");
            let freetype = FreeTypeFont::from_static_bytes(bytes).expect("freetype");
            for size in [9.0, 11.0, 12.0, 13.0, 14.0, 16.0, 18.5, 24.0, 32.0, 48.0] {
                let m = fontdue.horizontal_line_metrics(size).expect("metrics");
                assert_eq!(freetype.line_metrics(size), Some((m.ascent, m.descent)));
            }
        }
    }

    #[test]
    fn coverage_check_matches_fontdue() {
        let fontdue = Font::from_bytes(UI_FONT_DATA, FontSettings::default()).expect("fontdue");
        let required = niwoe_tokens::font::REQUIRED_UI_GLYPHS;
        let by_fontdue = |text: &str| {
            text.chars()
                .filter(|ch| !ch.is_whitespace())
                .all(|ch| fontdue.lookup_glyph_index(ch) != 0)
        };
        for text in [required, "Grüße", "\u{10FFFD}", "日本"] {
            assert_eq!(
                font_supports_text(UI_FONT_DATA, text),
                by_fontdue(text),
                "{text:?}"
            );
        }
    }

    #[test]
    fn measure_text_returns_positive_for_non_empty() {
        let (w, h) = measure_text("Hello", 14.0);
        assert!(w > 0);
        assert!(h > 0);
    }

    #[test]
    fn measure_text_empty_is_zero() {
        let (w, h) = measure_text("", 14.0);
        assert_eq!(w, 0);
        assert_eq!(h, 0);
    }

    #[test]
    fn paint_text_writes_pixels() {
        let mut pixmap = Pixmap::new(64, 32).expect("pixmap");
        let mut canvas = pixmap.as_mut();
        let color = Color::rgb(0xff, 0xff, 0xff);
        paint_text(&mut canvas, "X", 8, 22, 14.0, color);
        let any_drawn = (0..32)
            .any(|y| (0..64).any(|x| pixmap.pixel(x, y).map(|p| p.alpha() > 0).unwrap_or(false)));
        assert!(any_drawn, "paint_text must touch at least one pixel");
    }

    #[test]
    fn text_outside_the_canvas_does_not_fall_back_to_fontdue() {
        let mut pixmap = Pixmap::new(16, 16).expect("pixmap");
        let mut canvas = pixmap.as_mut();
        let color = Color::rgb(0xff, 0xff, 0xff);
        assert!(paint_text_freetype(
            &mut canvas,
            "Hidden",
            200,
            300,
            14.0,
            color
        ));
    }

    #[test]
    fn paint_text_empty_string_is_noop() {
        let mut pixmap = Pixmap::new(32, 16).expect("pixmap");
        let before = pixmap.data().to_vec();
        let mut canvas = pixmap.as_mut();
        paint_text(&mut canvas, "", 0, 12, 14.0, Color::rgb(0xff, 0xff, 0xff));
        assert_eq!(pixmap.data(), before.as_slice());
    }
}
