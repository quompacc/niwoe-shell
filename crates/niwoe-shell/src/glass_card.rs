//! A glass card as the shell's islands and floating cards paint it: the
//! tint over the compositor's blur, a quiet border and a light edge along
//! the top (DESIGN.md, "Material").

use niwoe_config::{ThemeConfig, ThemeSurface};
use niwoe_tokens::Interaction;
use niwoe_ui::{
    effect::{paint_border, paint_fill, rounded_rect_path},
    paint::Rect,
    style::Color,
};
use tiny_skia::PixmapMut;

/// Light edge along the top inside of a card (over white).
const HIGHLIGHT_ALPHA: u8 = niwoe_tokens::Panel::DEFAULT.island_highlight_alpha;

pub(crate) fn paint_glass(
    canvas: &mut PixmapMut<'_>,
    area: Rect,
    radius: i32,
    theme: &ThemeConfig,
    surface: ThemeSurface,
) {
    paint(canvas, area, radius, theme, surface, |color| color);
}

/// The ground under the glass of a card that lies on another card: what is
/// under it must not show through.
pub(crate) fn paint_solid(
    canvas: &mut PixmapMut<'_>,
    area: Rect,
    radius: i32,
    theme: &ThemeConfig,
) {
    if let Some(path) = rounded_rect_path(area, radius) {
        paint_fill(canvas, &path, theme.glass_tint_color());
    }
}

/// The shadow of such a card, on a canvas `size`.
pub(crate) fn cast(canvas: &mut [u8], size: (u32, u32), area: Rect, theme: &ThemeConfig) {
    let surface = ThemeSurface::Popup;
    let radius = crate::ui::tokens::surface_radius_from_config(theme, surface) as f32;
    let look = (niwoe_tokens::Elevation::ISLAND, theme.appearance_is_light());
    niwoe_ui::cast_shadow(canvas, size, area, radius, look, false);
}

/// The same card on a BGRA canvas (the shell's shm buffers).
pub(crate) fn paint_glass_bgra(
    canvas: &mut PixmapMut<'_>,
    area: Rect,
    theme: &ThemeConfig,
    surface: ThemeSurface,
) {
    let radius = crate::ui::tokens::surface_radius_from_config(theme, surface);
    let order = crate::ui::tokens::bgra_color;
    paint(canvas, area, radius, theme, surface, order);
}

fn paint(
    canvas: &mut PixmapMut<'_>,
    area: Rect,
    radius: i32,
    theme: &ThemeConfig,
    surface: ThemeSurface,
    order: fn(Color) -> Color,
) {
    if area.width <= 2 || area.height <= 2 {
        return;
    }
    let cover = theme.decorations.shell_surface_fill_alpha(surface);
    let fill = order(theme.glass_tint_color().with_alpha(cover));
    if let Some(path) = rounded_rect_path(area, radius) {
        paint_fill(canvas, &path, fill);
    }
    let inner = Rect {
        x: area.x + 1,
        y: area.y + 1,
        width: area.width - 2,
        height: area.height - 2,
    };
    if let Some(path) = rounded_rect_path(inner, radius - 1) {
        let border = crate::ui::tokens::glass_border_from_config(theme);
        paint_border(canvas, &path, order(border), 1.0);
    }
    let edge = Rect {
        x: area.x + radius,
        y: area.y + 1,
        width: area.width - 2 * radius,
        height: 1,
    };
    if let Some(path) = rounded_rect_path(edge, 0) {
        let highlight = Color {
            a: HIGHLIGHT_ALPHA,
            ..Interaction::DEFAULT.neutral_hover
        };
        paint_fill(canvas, &path, highlight);
    }
}
