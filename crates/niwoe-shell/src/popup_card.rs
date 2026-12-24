//! Shared rendering primitives for tray popups.
//!
//! Unified visual language across Audio, Network, Workspaces and Calendar:
//! rounded dark-navy card with a German title, a short cyan accent rule
//! beneath the title, key/value rows, status dots, optional volume bar,
//! and an optional cyan footer link with a chevron.

use std::cell::RefCell;

use niwoe_config::{Color, ThemeConfig, ThemeSurface};
use niwoe_i18n::t;

use crate::{
    ui::tokens::{glass_border_from_config, glass_dim_from_config, glass_foreground_from_config},
    Painter, Rect, TextRenderer,
};

pub const PAD_X: i32 = 16;
pub const PAD_TOP: i32 = 14;
pub const PAD_BOTTOM: i32 = 14;
fn card_radius(theme: &ThemeConfig) -> i32 {
    theme
        .decorations
        .surface_radius(ThemeSurface::Popup)
        .round() as i32
}

pub const TITLE_BASELINE: i32 = PAD_TOP + 14;
pub const TITLE_RULE_Y: i32 = PAD_TOP + 22;
pub const TITLE_RULE_HEIGHT: i32 = 1;
/// Y position where popup body content (rows) begins.
pub const BODY_TOP: i32 = PAD_TOP + 38;

pub const ROW_HEIGHT: i32 = 26;
pub const ROW_TEXT_BASELINE_OFFSET: i32 = 17;

pub const STATUS_DOT_SIZE: i32 = 8;
pub const FOOTER_LINK_HEIGHT: i32 = 28;
pub const VOLUME_BAR_HEIGHT: i32 = 4;

/// Paint the glass tint and the card outline. niri blurs what lies behind
/// the card (see `wayland::glass`); the tint's cover comes from the theme.
pub fn draw_card_body(painter: &mut Painter<'_>, theme: &ThemeConfig) {
    painter.clear(Color::rgba(0, 0, 0, 0));
    let fill = theme
        .decorations
        .surface_treatment(ThemeSurface::Popup)
        .fill_alpha;
    let tint = theme.colors.surface;
    let radius = niwoe_ui::scale::px(card_radius(theme));
    fill_card(painter, Color::rgba(tint.r, tint.g, tint.b, fill), radius);
    draw_card_border(painter, glass_border_from_config(theme), radius);
}

/// Fill the rounded card with `color`, antialiased at the corners.
fn fill_card(painter: &mut Painter<'_>, color: Color, radius: i32) {
    let (w, h) = painter.physical_size();
    for y in 0..h {
        for x in 0..w {
            let coverage = rounded_rect_coverage(x, y, w, h, radius);
            if coverage == 0 {
                continue;
            }
            let alpha = ((u16::from(color.a) * u16::from(coverage)) / 255) as u8;
            let offset = ((y * w + x) * 4) as usize;
            painter.data[offset] = ((u16::from(color.b) * u16::from(alpha)) / 255) as u8;
            painter.data[offset + 1] = ((u16::from(color.g) * u16::from(alpha)) / 255) as u8;
            painter.data[offset + 2] = ((u16::from(color.r) * u16::from(alpha)) / 255) as u8;
            painter.data[offset + 3] = alpha;
        }
    }
}

fn draw_card_border(painter: &mut Painter<'_>, color: Color, radius: i32) {
    let (w, h) = painter.physical_size();
    let line = niwoe_ui::scale::len(1) as i32;
    if w == 0 || h == 0 {
        return;
    }

    for y in 0..h {
        for x in 0..w {
            let outer = rounded_rect_coverage(x, y, w, h, radius);
            if outer == 0 {
                continue;
            }
            let inner = inner_coverage(x, y, (w, h), radius, line);
            let coverage = outer.saturating_sub(inner);
            if coverage == 0 {
                continue;
            }

            // Premultiplied "over" the tint already there.
            let alpha = ((u16::from(color.a) * u16::from(coverage)) / 255) as u8;
            let offset = ((y * w + x) * 4) as usize;
            let keep = 255 - u16::from(alpha);
            for (i, channel) in [color.b, color.g, color.r].into_iter().enumerate() {
                let src = (u16::from(channel) * u16::from(alpha)) / 255;
                let dst = (u16::from(painter.data[offset + i]) * keep) / 255;
                painter.data[offset + i] = (src + dst).min(255) as u8;
            }
            let dst_a = (u16::from(painter.data[offset + 3]) * keep) / 255;
            painter.data[offset + 3] = (u16::from(alpha) + dst_a).min(255) as u8;
        }
    }
}

/// Coverage of what lies inside a frame `line` pixels thick.
fn inner_coverage(x: i32, y: i32, (w, h): (i32, i32), radius: i32, line: i32) -> u8 {
    rounded_rect_coverage(
        x - line,
        y - line,
        w - 2 * line,
        h - 2 * line,
        radius - line,
    )
}

fn rounded_rect_coverage(x: i32, y: i32, w: i32, h: i32, radius: i32) -> u8 {
    if w <= 0 || h <= 0 || x < 0 || y < 0 || x >= w || y >= h {
        return 0;
    }
    let radius = radius.max(0).min(w / 2).min(h / 2);
    if radius == 0 {
        return 255;
    }

    let mut inside = 0u8;
    for sy in [0.25_f32, 0.75] {
        for sx in [0.25_f32, 0.75] {
            if rounded_rect_sample_inside(x as f32 + sx, y as f32 + sy, w, h, radius) {
                inside += 1;
            }
        }
    }

    match inside {
        0 => 0,
        4 => 255,
        _ => ((u16::from(inside) * 255) / 4) as u8,
    }
}

fn rounded_rect_sample_inside(x: f32, y: f32, w: i32, h: i32, radius: i32) -> bool {
    let w = w as f32;
    let h = h as f32;
    let r = radius as f32;
    if x < 0.0 || y < 0.0 || x >= w || y >= h {
        return false;
    }
    if x >= r && x < w - r {
        return true;
    }
    if y >= r && y < h - r {
        return true;
    }

    let cx = if x < r { r } else { w - r };
    let cy = if y < r { r } else { h - r };
    let dx = x - cx;
    let dy = y - cy;
    dx * dx + dy * dy <= r * r
}

/// Draw the shared glass popup border with a caller-provided theme color.
pub fn draw_glass_card_border_in_rect_with_color(
    buf: &mut [u8],
    buf_w: i32,
    buf_h: i32,
    rect: Rect,
    color: Color,
    radius: i32,
) {
    draw_card_border_in_rect(buf, buf_w, buf_h, rect, color, radius);
}

fn draw_card_border_in_rect(
    buf: &mut [u8],
    buf_w: i32,
    buf_h: i32,
    rect: Rect,
    color: Color,
    radius: i32,
) {
    if buf_w <= 0 || buf_h <= 0 || rect.w <= 0 || rect.h <= 0 {
        return;
    }
    let scale = niwoe_ui::scale::current();
    let buf_w = scale.len(buf_w as u32) as i32;
    let buf_h = scale.len(buf_h as u32) as i32;
    let area = niwoe_ui::scale::rect(niwoe_ui::Rect {
        x: rect.x,
        y: rect.y,
        width: rect.w,
        height: rect.h,
    });
    let (w, h) = (area.width, area.height);
    let radius = scale.px(radius);
    let line = scale.len(1) as i32;

    for y in 0..h {
        let py = area.y + y;
        if py < 0 || py >= buf_h {
            continue;
        }
        for x in 0..w {
            let px = area.x + x;
            if px < 0 || px >= buf_w {
                continue;
            }

            let outer = rounded_rect_coverage(x, y, w, h, radius);
            if outer == 0 {
                continue;
            }
            let inner = inner_coverage(x, y, (w, h), radius, line);
            let coverage = outer.saturating_sub(inner);
            if coverage == 0 {
                continue;
            }

            let alpha = ((u16::from(color.a) * u16::from(coverage)) / 255) as u8;
            let offset = ((py * buf_w + px) * 4) as usize;
            if offset + 4 > buf.len() {
                continue;
            }
            buf[offset] = ((u16::from(color.b) * u16::from(alpha)) / 255) as u8;
            buf[offset + 1] = ((u16::from(color.g) * u16::from(alpha)) / 255) as u8;
            buf[offset + 2] = ((u16::from(color.r) * u16::from(alpha)) / 255) as u8;
            buf[offset + 3] = alpha;
        }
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
    let card = niwoe_tokens::Elevation::CARD;
    let light = crate::ui::tokens::palette_from_config(theme).is_light();
    for panel in panels {
        niwoe_ui::draw_soft_shadow(
            surface,
            surface_w as i32,
            surface_h as i32,
            pad + panel.x,
            pad + panel.y,
            panel.w,
            panel.h,
            radius as f32,
            card.blur,
            card.alpha(light),
            card.offset_y,
            true,
        );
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
    let baseline = row_y + ROW_TEXT_BASELINE_OFFSET;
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

/// Status row: label on the left, colored dot + status text on the right.
pub fn draw_status_row(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    label: &str,
    status: &str,
    dot_color: Color,
    row_y: i32,
) {
    let width = painter.width;
    let baseline = row_y + ROW_TEXT_BASELINE_OFFSET;
    painter.text_clipped(
        font,
        label,
        PAD_X,
        baseline,
        width / 2 - PAD_X,
        glass_dim_from_config(theme),
    );
    let status_w = font
        .borrow_mut()
        .as_mut()
        .map(|r| r.measure_text(status))
        .unwrap_or(status.chars().count() as i32 * 8);
    let status_x = width - PAD_X - status_w;
    painter.text_clipped(
        font,
        status,
        status_x,
        baseline,
        status_w,
        glass_foreground_from_config(theme),
    );
    let dot_x = status_x - STATUS_DOT_SIZE - 8;
    let dot_y = row_y + (ROW_HEIGHT - STATUS_DOT_SIZE) / 2;
    painter.roundish_rect_with_radius(
        Rect {
            x: dot_x,
            y: dot_y,
            w: STATUS_DOT_SIZE,
            h: STATUS_DOT_SIZE,
        },
        dot_color,
        STATUS_DOT_SIZE,
    );
}

/// Volume row: label, slim cyan bar, percent text. `muted=true` greys out the
/// fill and appends "stumm".
/// Draws the volume row and returns the clickable bar rectangle (spanning the
/// full row height for an easy hit target) so the caller can map a click x to a
/// percent. Returns a zero rect when the bar is too narrow to draw.
pub fn draw_volume_row(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    label: &str,
    percent: Option<u32>,
    muted: bool,
    row_y: i32,
) -> Rect {
    let width = painter.width;
    let value_text = match (percent, muted) {
        (Some(v), true) => format!("{v} % · {}", t!("Muted")),
        (Some(v), false) => format!("{v}%"),
        (None, _) => "\u{2014}".to_string(),
    };
    let baseline = row_y + ROW_TEXT_BASELINE_OFFSET;

    let label_w = font
        .borrow_mut()
        .as_mut()
        .map(|r| r.measure_text(label))
        .unwrap_or(70);
    painter.text_clipped(
        font,
        label,
        PAD_X,
        baseline,
        label_w,
        glass_dim_from_config(theme),
    );

    let value_w = font
        .borrow_mut()
        .as_mut()
        .map(|r| r.measure_text(&value_text))
        .unwrap_or(40);
    let value_x = width - PAD_X - value_w;

    let bar_left = PAD_X + label_w + 12;
    let bar_right = value_x - 12;
    let bar_w = (bar_right - bar_left).max(0);
    if bar_w >= 20 {
        let bar_y = row_y + (ROW_HEIGHT - VOLUME_BAR_HEIGHT) / 2;
        painter.roundish_rect_with_radius(
            Rect {
                x: bar_left,
                y: bar_y,
                w: bar_w,
                h: VOLUME_BAR_HEIGHT,
            },
            glass_border_from_config(theme),
            VOLUME_BAR_HEIGHT,
        );
        if let Some(pct) = percent {
            let fill_w = (bar_w * pct.min(100) as i32) / 100;
            if fill_w > 0 {
                let fill_color = if muted {
                    glass_dim_from_config(theme)
                } else {
                    theme.colors.accent
                };
                painter.roundish_rect_with_radius(
                    Rect {
                        x: bar_left,
                        y: bar_y,
                        w: fill_w,
                        h: VOLUME_BAR_HEIGHT,
                    },
                    fill_color,
                    VOLUME_BAR_HEIGHT,
                );
            }
        }
    }

    painter.text_clipped(
        font,
        &value_text,
        value_x,
        baseline,
        value_w,
        glass_foreground_from_config(theme),
    );

    if bar_w >= 20 {
        Rect {
            x: bar_left,
            y: row_y,
            w: bar_w,
            h: ROW_HEIGHT,
        }
    } else {
        Rect {
            x: 0,
            y: 0,
            w: 0,
            h: 0,
        }
    }
}

/// Right-aligned cyan link with a chevron at the bottom of the popup.
/// Returns the click rectangle so the pointer handler can hit-test it.
pub fn draw_footer_link(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    height: i32,
    label: &str,
) -> Rect {
    let width = painter.width;
    let text = format!("{label}  \u{203A}");
    let measured = font
        .borrow_mut()
        .as_mut()
        .map(|r| r.measure_text(&text))
        .unwrap_or(text.chars().count() as i32 * 8);
    let y_top = height - PAD_BOTTOM - FOOTER_LINK_HEIGHT;
    let x = width - PAD_X - measured;
    let baseline = y_top + ROW_TEXT_BASELINE_OFFSET;
    painter.text_clipped(
        font,
        &text,
        x,
        baseline,
        measured,
        glass_foreground_from_config(theme),
    );
    Rect {
        x: x - 10,
        y: y_top,
        w: measured + 20,
        h: FOOTER_LINK_HEIGHT,
    }
}
/// The width of `text`, or `fallback` without a font.
pub(crate) fn measure(font: &RefCell<Option<TextRenderer>>, text: &str, fallback: i32) -> i32 {
    font.borrow_mut()
        .as_mut()
        .map(|r| r.measure_text(text))
        .unwrap_or(fallback)
}
