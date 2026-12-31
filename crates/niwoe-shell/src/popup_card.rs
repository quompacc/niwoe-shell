//! Shared rendering primitives for tray popups.
//!
//! Unified visual language across Audio, Network, Workspaces and Calendar:
//! rounded dark-navy card with a German title, a short cyan accent rule
//! beneath the title, key/value rows, status dots, optional volume bar,
//! and an optional cyan footer link with a chevron.

use std::cell::RefCell;

use niwoe_config::{Color, ThemeConfig, ThemeSurface};

use crate::{
    ui::tokens::{glass_dim_from_config, glass_foreground_from_config},
    Painter, Rect, TextRenderer,
};

const T: niwoe_tokens::Popup = niwoe_tokens::Popup::DEFAULT;
pub const PAD_X: i32 = T.pad_x;
pub const PAD_BOTTOM: i32 = T.pad_bottom;
pub const TITLE_BASELINE: i32 = T.pad_top + T.title_baseline;
pub const TITLE_RULE_Y: i32 = T.pad_top + T.title_rule;
pub const TITLE_RULE_HEIGHT: i32 = niwoe_tokens::Controls::BORDER;
/// Y position where popup body content (rows) begins.
pub const BODY_TOP: i32 = T.pad_top + T.body;
pub const ROW_HEIGHT: i32 = T.row_height;

/// The baseline of the text of a row that starts at `y`.
fn row_line(y: i32) -> i32 {
    crate::draw::line_in(Rect {
        x: 0,
        y,
        w: 0,
        h: ROW_HEIGHT,
    })
}

/// The ground of a small card: the glass of all cards.
pub fn draw_card_body(painter: &mut Painter<'_>, theme: &ThemeConfig) {
    painter.clear(Color::rgba(0, 0, 0, 0));
    let area = niwoe_ui::Rect {
        x: 0,
        y: 0,
        width: painter.width,
        height: painter.height,
    };
    if let Some(mut canvas) = painter.pixmap() {
        crate::glass_card::paint_glass_bgra(&mut canvas, area, theme, ThemeSurface::Popup);
    }
}

/// Composite an already-rendered `card_buf` (a BGRA canvas of card_w × card_h)
/// onto a layer-shell `surface` buffer plus a soft drop shadow. The surface
/// buffer is sized `card + 2*POPUP_SHADOW_PAD`; the card lands at
/// `(PAD, PAD)` with the shadow filling the surrounding margin.
///
/// Caller renders the card normally (Painter, round_buffer_corners) into a
/// temp Vec and passes it here. Performance: one O(N) composite per draw,
/// no per-pixel work on idle ticks.
pub fn paint_card_with_shadow(
    surface: &mut [u8],
    surface_w: u32,
    surface_h: u32,
    card_w: u32,
    card_h: u32,
    card_buf: &[u8],
    theme: &niwoe_config::ThemeConfig,
) {
    let panel = Rect {
        x: 0,
        y: 0,
        w: card_w as i32,
        h: card_h as i32,
    };
    paint_card_panels_with_shadow(
        surface,
        surface_w,
        surface_h,
        card_w,
        card_h,
        card_buf,
        &[panel],
        theme,
    );
}

/// Composite a card buffer and draw the shared popup shadow for each glass
/// panel inside it. Panel coordinates are local to `card_buf`.
#[allow(clippy::too_many_arguments)]
pub fn paint_card_panels_with_shadow(
    surface: &mut [u8],
    surface_w: u32,
    surface_h: u32,
    card_w: u32,
    card_h: u32,
    card_buf: &[u8],
    panels: &[Rect],
    theme: &niwoe_config::ThemeConfig,
) {
    surface.fill(0);
    let pad = crate::POPUP_SHADOW_PAD;
    let radius =
        crate::ui::tokens::surface_radius_from_config(theme, niwoe_config::ThemeSurface::Popup);
    let light = crate::ui::tokens::palette_from_config(theme).is_light();
    for panel in panels {
        let caster = niwoe_ui::Rect {
            x: pad + panel.x,
            y: pad + panel.y,
            width: panel.w,
            height: panel.h,
        };
        let look = (niwoe_tokens::Elevation::CARD, light);
        let size = (surface_w, surface_h);
        niwoe_ui::cast_shadow(surface, size, caster, radius as f32, look, true);
    }
    use niwoe_ui::scale;
    niwoe_ui::composite_card_onto_surface(
        surface,
        scale::len(surface_w) as usize,
        scale::len(surface_h) as usize,
        card_buf,
        scale::len(card_w) as usize,
        scale::len(card_h) as usize,
        scale::px(pad) as usize,
        scale::px(pad) as usize,
    );
}

/// Draw the title text and the short cyan accent rule beneath it. The rule
/// sits under the title word (not full-width) for a calmer look. The card
/// fills the painter, so the title may use the painter's whole inner width.
pub fn draw_card_title(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    title: &str,
) {
    let width = painter.width;
    painter.text_clipped(
        font,
        title,
        PAD_X,
        TITLE_BASELINE,
        width - 2 * PAD_X,
        glass_foreground_from_config(theme),
    );
    let title_w = font
        .borrow_mut()
        .as_mut()
        .map(|r| r.measure_text(title))
        .unwrap_or(80);
    let rule_w = (title_w + 10).min(width - 2 * PAD_X);
    painter.rect(
        Rect {
            x: PAD_X,
            y: TITLE_RULE_Y,
            w: rule_w,
            h: TITLE_RULE_HEIGHT,
        },
        glass_foreground_from_config(theme),
    );
}

/// Label on the left (dim), value text on the right (bright, right-aligned).
pub fn draw_kv_row(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    label: &str,
    value: &str,
    row_y: i32,
) {
    let width = painter.width;
    let baseline = row_line(row_y);
    painter.text_clipped(
        font,
        label,
        PAD_X,
        baseline,
        width / 2 - PAD_X,
        glass_dim_from_config(theme),
    );
    let value_w = font
        .borrow_mut()
        .as_mut()
        .map(|r| r.measure_text(value))
        .unwrap_or(value.chars().count() as i32 * 8);
    let value_x = width - PAD_X - value_w;
    painter.text_clipped(
        font,
        value,
        value_x,
        baseline,
        value_w,
        glass_foreground_from_config(theme),
    );
}

/// The width of `text`, or `fallback` without a font.
pub(crate) fn measure(font: &RefCell<Option<TextRenderer>>, text: &str, fallback: i32) -> i32 {
    font.borrow_mut()
        .as_mut()
        .map(|r| r.measure_text(text))
        .unwrap_or(fallback)
}
