//! Building blocks shared by the shell's glass cards (Hub, status menu):
//! one set of colours and the fills, outlines, text and symbols drawn with
//! them. Fills and cushions follow the Hub's tokens (approved round 4).
use niwoe_tokens::{Hub, Typography};
use niwoe_ui::{
    effect::{paint_border, paint_fill, paint_text, rounded_rect_path, symbol_icon, Symbol},
    paint::Rect,
    style::Color,
};
use tiny_skia::{PixmapMut, PixmapPaint, Transform};

const H: Hub = Hub::DEFAULT;
const CAPTION: f32 = Typography::DEFAULT.caption_size as f32;

/// The colors of one draw.
pub(crate) struct Ink {
    pub(crate) text: Color,
    pub(crate) dim: Color,
    pub(crate) accent: Color,
    pub(crate) fill: Color,
    pub(crate) selected: Color,
    pub(crate) accent_soft: Color,
    pub(crate) border: Color,
    pub(crate) error: Color,
}

impl Ink {
    pub(crate) fn new(theme: &niwoe_ui::Theme, config: &niwoe_config::ThemeConfig) -> Self {
        let p = theme.palette;
        Self {
            text: p.text,
            dim: p.text_dim,
            accent: p.accent,
            fill: with_alpha(p.text, H.fill_alpha),
            selected: with_alpha(p.text, H.selected_alpha),
            accent_soft: with_alpha(p.accent, H.accent_alpha),
            border: crate::ui::tokens::glass_border_from_config(config),
            error: p.error,
        }
    }

    /// The same colours for a BGRA canvas (the shell's shm buffers).
    pub(crate) fn bgra(self) -> Self {
        let swap = crate::ui::tokens::bgra_color;
        Self {
            text: swap(self.text),
            dim: swap(self.dim),
            accent: swap(self.accent),
            fill: swap(self.fill),
            selected: swap(self.selected),
            accent_soft: swap(self.accent_soft),
            border: swap(self.border),
            error: swap(self.error),
        }
    }
}

pub(crate) fn with_alpha(color: Color, a: u8) -> Color {
    Color { a, ..color }
}

pub(crate) fn fill(pm: &mut PixmapMut<'_>, rect: Rect, color: Color, radius: i32) {
    if let Some(path) = rounded_rect_path(rect, radius) {
        paint_fill(pm, &path, color);
    }
}

pub(crate) fn outline(pm: &mut PixmapMut<'_>, rect: Rect, color: Color, radius: i32, width: f32) {
    if let Some(path) = rounded_rect_path(rect, radius) {
        paint_border(pm, &path, color, width);
    }
}

/// Text vertically centered in `rect`, starting at `x`.
pub(crate) fn text_at(
    pm: &mut PixmapMut<'_>,
    text: &str,
    x: i32,
    rect: Rect,
    size: f32,
    color: Color,
) {
    let (ascent, descent) = niwoe_ui::effect::ui_line_metrics(size);
    let baseline = (rect.y as f32 + (rect.height as f32 + ascent + descent) / 2.0).round();
    paint_text(pm, text, x, baseline as i32, size, color);
}

pub(crate) fn draw_symbol(
    pm: &mut PixmapMut<'_>,
    symbol: Symbol,
    x: i32,
    y: i32,
    size: i32,
    color: Color,
) {
    if let Some(icon) = symbol_icon(symbol, color, size as u32) {
        pm.draw_pixmap(
            x,
            y,
            icon.as_ref().as_ref(),
            &PixmapPaint::default(),
            Transform::identity(),
            None,
        );
    }
}

pub(crate) fn section_label(pm: &mut PixmapMut<'_>, rect: Rect, text: &str, ink: &Ink) {
    text_at(pm, &text.to_uppercase(), rect.x, rect, CAPTION, ink.dim);
}
