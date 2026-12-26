//! Building blocks shared by the shell's glass cards (Hub, status menu):
//! one set of colours and the fills, outlines, text and symbols drawn with
//! them. Fills and cushions follow the Hub's tokens (approved round 4).
use niwoe_i18n::t;
use niwoe_tokens::{Hub, Typography};
use niwoe_ui::{
    effect::{
        paint_edge, paint_fill, paint_icon, paint_strong, paint_text, rounded_rect_path,
        symbol_icon, Symbol,
    },
    paint::Rect,
    style::Color,
};
use tiny_skia::PixmapMut;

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
    /// What can be pressed: its fill at rest and its rim.
    pub(crate) control: Color,
    pub(crate) rim: Color,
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
            control: p.control().rest,
            rim: p.control().rim,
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
            control: swap(self.control),
            rim: swap(self.rim),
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
    paint_edge(pm, rect, radius, color, width);
}

/// A finished picture into the shell's shm order.
pub(crate) fn copy_to_bgra(picture: &[u8], canvas: &mut [u8]) {
    let from = picture.as_chunks::<4>().0.iter();
    for (rgba, bgra) in from.zip(canvas.as_chunks_mut::<4>().0) {
        bgra.copy_from_slice(&[rgba[2], rgba[1], rgba[0], rgba[3]]);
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
        let area = Rect {
            x,
            y,
            width: size,
            height: size,
        };
        paint_icon(pm, &icon, area, size as u32);
    }
}

pub(crate) fn section_label(pm: &mut PixmapMut<'_>, rect: Rect, text: &str, ink: &Ink) {
    let mut buf = [0u8; 64];
    text_at(pm, upper(text, &mut buf), rect.x, rect, CAPTION, ink.dim);
}

/// The head of a wide Hub page (Round 6 draft) in `area`, the page column:
/// "‹ Hub" (see [`page_back_rect`]), the search pill, the place line and
/// the title.
pub(crate) fn page_head(
    pm: &mut PixmapMut<'_>,
    area: Rect,
    (place, title): (&str, &str),
    (query, placeholder): (&str, &str),
    ink: &Ink,
) {
    let c = niwoe_tokens::Settings::DEFAULT;
    let back = page_back_rect(area);
    let pill_x = back.x + back.width + niwoe_tokens::Spacing::DEFAULT.md;
    let pill = Rect {
        x: pill_x,
        width: area.x + area.width - c.header_pad - pill_x,
        ..back
    };
    search_pill(pm, pill, ink, query, placeholder, "");
    let place_row = Rect {
        x: back.x,
        y: back.y + back.height + c.header_gap,
        width: area.width - 2 * c.header_pad,
        height: CAPTION as i32 + niwoe_tokens::Spacing::DEFAULT.xs,
    };
    text_at(pm, place, place_row.x, place_row, CAPTION, ink.dim);
    let title_row = Rect {
        y: place_row.y + place_row.height,
        height: c.heading_height,
        ..place_row
    };
    let size = Typography::DEFAULT.display_size as f32;
    let (ascent, descent) = niwoe_ui::effect::ui_line_metrics(size);
    let baseline = title_row.y as f32 + (title_row.height as f32 + ascent + descent) / 2.0;
    let baseline = baseline.round() as i32;
    paint_strong(pm, title, title_row.x, baseline, size, ink.text);
}

/// Where "‹ Hub" sits in a page column `area`.
pub(crate) fn page_back_rect(area: Rect) -> Rect {
    let c = niwoe_tokens::Settings::DEFAULT;
    Rect {
        x: area.x + c.header_pad,
        y: area.y + c.header_pad,
        width: c.back_width,
        height: c.search_height,
    }
}

/// "‹ Hub": back to the Hub's start page, in the search pill's style.
pub(crate) fn back_button(pm: &mut PixmapMut<'_>, rect: Rect, ink: &Ink, marked: bool) {
    let radius = rect.height / 2;
    fill(
        pm,
        rect,
        if marked { ink.selected } else { ink.control },
        radius,
    );
    outline(
        pm,
        rect,
        ink.rim,
        radius,
        niwoe_tokens::Controls::BORDER as f32,
    );
    let icon = niwoe_tokens::Controls::SYMBOL_SIZE as i32;
    let pad = niwoe_tokens::Spacing::DEFAULT.md;
    draw_symbol(
        pm,
        Symbol::ChevronLeft,
        rect.x + pad,
        rect.y + (rect.height - icon) / 2,
        icon,
        ink.text,
    );
    let x = rect.x + pad + icon + niwoe_tokens::Spacing::DEFAULT.xs;
    text_at(
        pm,
        t!("Hub"),
        x,
        rect,
        Typography::DEFAULT.body_size as f32,
        ink.text,
    );
}

/// The Hub's glass as a theme for the settings' controls: see-through
/// fills and the glass rim (Round 6 draft).
pub(crate) fn glass_theme(config: &niwoe_config::ThemeConfig) -> niwoe_ui::Theme {
    let mut theme = crate::ui::tokens::theme_from_config(config);
    let ink = Ink::new(&theme, config);
    theme.palette.surface = ink.fill;
    theme.palette.surface_alt = ink.fill;
    theme.palette.border = ink.border;
    theme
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

thread_local! {
    /// Ctrl+A was pressed: the whole query is marked. All search fields are
    /// drawn by the loop's thread, and one of them has the keyboard.
    pub(crate) static QUERY_MARKED: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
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
    let size = Typography::DEFAULT.body_size as f32;
    let gap = niwoe_tokens::Spacing::DEFAULT.md;
    let radius = rect.height / 2;
    fill(pm, rect, ink.fill, radius);
    // It always has the focus, so a thin line says so; the heavy ring is
    // for what the keyboard walks through.
    outline(pm, rect, ink.accent, radius, Controls::BORDER as f32);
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
        let width = measure_text(&shown, size).0;
        let small = niwoe_tokens::Spacing::DEFAULT.xs;
        if QUERY_MARKED.get() {
            let marked = Rect {
                x: text_x - small / 2,
                y: rect.y + (rect.height - size as i32) / 2 - small,
                width: width + small,
                height: size as i32 + 2 * small,
            };
            fill(pm, marked, ink.selected, small);
        }
        text_at(pm, &shown, text_x, rect, size, ink.text);
        let caret_x = text_x + width + 1;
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
