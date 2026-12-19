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
    if area.width <= 2 || area.height <= 2 {
        return;
    }
    let tint = theme.glass_tint_color();
    let fill = Color::rgba(
        tint.r,
        tint.g,
        tint.b,
        theme.decorations.shell_surface_fill_alpha(surface),
    );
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
        paint_border(canvas, &path, border, 1.0);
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
