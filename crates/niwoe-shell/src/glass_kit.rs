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
        Self::with_border(theme, crate::ui::tokens::glass_border_from_config(config))
    }

    /// The colours for a glass rim that was worked out already.
    pub(crate) fn with_border(theme: &niwoe_ui::Theme, border: Color) -> Self {
        let p = theme.palette;
        Self {
            text: p.text,
            dim: p.text_dim,
            accent: p.accent,
            fill: with_alpha(p.text, H.fill_alpha),
            selected: with_alpha(p.text, H.selected_alpha),
            accent_soft: with_alpha(p.accent, H.accent_alpha),
            border,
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
    let mut buf = [0u8; 64];
    text_at(pm, upper(text, &mut buf), rect.x, rect, CAPTION, ink.dim);
}

/// `text` in capitals, written into `buf` so a draw needs no heap; a text
/// too long for `buf` stays as it is.
pub(crate) fn upper<'a>(text: &'a str, buf: &'a mut [u8]) -> &'a str {
    let mut len = 0;
    for c in text.chars().flat_map(char::to_uppercase) {
        let Some(slot) = buf.get_mut(len..len + c.len_utf8()) else {
            return text;
        };
        c.encode_utf8(slot);
        len += c.len_utf8();
    }
    std::str::from_utf8(&buf[..len]).unwrap_or(text)
}

/// The search pill of the Hub and the settings: always focused (typing
/// anywhere searches), a still caret after the query, a hint on the right.
pub(crate) fn search_pill(
    pm: &mut PixmapMut<'_>,
    rect: Rect,
    ink: &Ink,
    query: &str,
    placeholder: &str,
    hint: &str,
) {
    use niwoe_tokens::Controls;
    use niwoe_ui::effect::{measure_text, truncate_to_fit};
    // The Hub's query size (approved round 4): a point above body text.
    let size = Typography::DEFAULT.body_size as f32 + 1.0;
    let gap = niwoe_tokens::Spacing::DEFAULT.md;
    let radius = rect.height / 2;
    fill(pm, rect, ink.fill, radius);
    outline(pm, rect, ink.border, radius, Controls::BORDER as f32);
    let ring = Controls::FOCUS_INSET + Controls::FOCUS_WIDTH;
    let focus = Rect {
        x: rect.x - ring,
        y: rect.y - ring,
        width: rect.width + 2 * ring,
        height: rect.height + 2 * ring,
    };
    outline(
        pm,
        focus,
        ink.accent,
        radius + ring,
        Controls::FOCUS_WIDTH as f32,
    );
    let icon = Controls::SYMBOL_SIZE as i32;
    let pad = niwoe_tokens::Spacing::DEFAULT.lg;
    draw_symbol(
        pm,
        Symbol::Search,
        rect.x + pad,
        rect.y + (rect.height - icon) / 2,
        icon,
        ink.dim,
    );
    let hint_w = measure_text(hint, CAPTION).0;
    let hint_x = rect.x + rect.width - pad - hint_w;
    text_at(pm, hint, hint_x, rect, CAPTION, ink.dim);
    let text_x = rect.x + pad + icon + gap;
    let room = hint_x - gap - text_x;
    if query.is_empty() {
        let shown = truncate_to_fit(placeholder, room, size);
        text_at(pm, &shown, text_x, rect, size, ink.dim);
    } else {
        let shown = truncate_to_fit(query, room, size);
        text_at(pm, &shown, text_x, rect, size, ink.text);
        let caret_x = text_x + measure_text(&shown, size).0 + 1;
        let small = niwoe_tokens::Spacing::DEFAULT.xs;
        fill(
            pm,
            Rect {
                x: caret_x,
                y: rect.y + (rect.height - size as i32 - small) / 2,
                width: Controls::FOCUS_WIDTH,
                height: size as i32 + small,
            },
            ink.text,
            0,
        );
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn capitals_without_the_heap_and_long_text_unchanged() {
        let mut buf = [0u8; 64];
        assert_eq!(super::upper("Geräte", &mut buf), "GERÄTE");
        let mut small = [0u8; 4];
        assert_eq!(super::upper("Oberfläche", &mut small), "Oberfläche");
    }
}
