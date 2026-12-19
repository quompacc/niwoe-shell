//! Drawing helpers shared by every Control Center page (settings and the
//! Leiste). Pure geometry and paint calls, no state.
use niwoe_tokens::{Color, Controls, Interaction, Radius, Spacing, Typography};
use niwoe_ui::{
    effect::{
        measure_text, paint_border, paint_fill, paint_focus, paint_text, rounded_rect_path,
        symbol_icon, truncate_to_fit, ui_line_metrics, Symbol,
    },
    paint::Rect,
};
use tiny_skia::PixmapMut;

pub(crate) fn fill(pm: &mut PixmapMut<'_>, rect: Rect, color: Color, radius: i32) {
    if let Some(path) = rounded_rect_path(rect, radius) {
        paint_fill(pm, &path, color);
    }
}

pub(crate) fn outline(pm: &mut PixmapMut<'_>, rect: Rect, color: Color, width: i32) {
    if let Some(path) = rounded_rect_path(rect, Radius::DEFAULT.sm) {
        paint_border(pm, &path, color, width as f32);
    }
}

pub(crate) fn contains(rect: Rect, x: i32, y: i32) -> bool {
    x >= rect.x && x < rect.x + rect.width && y >= rect.y && y < rect.y + rect.height
}

pub(crate) fn centered_baseline(rect: Rect, size: f32) -> i32 {
    let (ascent, descent) = ui_line_metrics(size);
    (rect.y as f32 + (rect.height as f32 + ascent + descent) / 2.0).round() as i32
}

pub(crate) fn paint_text_left_centered(
    pm: &mut PixmapMut<'_>,
    text: &str,
    x: i32,
    rect: Rect,
    size: f32,
    color: Color,
) {
    paint_text(pm, text, x, centered_baseline(rect, size), size, color);
}

pub(crate) fn paint_text_centered(
    pm: &mut PixmapMut<'_>,
    text: &str,
    rect: Rect,
    size: f32,
    color: Color,
) {
    let width = measure_text(text, size).0;
    paint_text_left_centered(
        pm,
        text,
        rect.x + (rect.width - width) / 2,
        rect,
        size,
        color,
    );
}

#[derive(Default)]
pub(crate) struct ControlState {
    pub(crate) enabled: bool,
    pub(crate) selected: bool,
    pub(crate) focused: bool,
    pub(crate) primary: bool,
}
pub(crate) fn control(
    pm: &mut PixmapMut<'_>,
    area: Rect,
    label: &str,
    state: ControlState,
    config: &niwoe_config::ThemeConfig,
) {
    let p = crate::ui::tokens::theme_from_config(config).palette;
    let background = if state.enabled && state.primary {
        p.accent
    } else if state.selected {
        Interaction::DEFAULT.selected_tint(p.surface)
    } else {
        p.surface
    };
    let foreground = if state.enabled && state.primary {
        p.on_accent()
    } else if state.enabled {
        p.text
    } else {
        p.text_disabled()
    };
    fill(pm, area, background, Radius::DEFAULT.sm);
    outline(pm, area, p.border_control(), Controls::BORDER);
    paint_text_centered(
        pm,
        &truncate_to_fit(
            label,
            area.width - Spacing::DEFAULT.sm * 2,
            Typography::DEFAULT.caption_size as f32,
        ),
        area,
        Typography::DEFAULT.caption_size as f32,
        foreground,
    );
    if state.enabled && state.focused {
        paint_focus(
            pm,
            area,
            if state.primary {
                foreground
            } else {
                p.border_focus()
            },
            Radius::DEFAULT.sm,
        );
    }
}
pub(crate) fn symbol(pm: &mut PixmapMut<'_>, area: Rect, artwork: Symbol, color: Color) {
    if let Some(image) = symbol_icon(artwork, color, Controls::SYMBOL_SIZE) {
        pm.draw_pixmap(
            area.x + (area.width - image.width() as i32) / 2,
            area.y + (area.height - image.height() as i32) / 2,
            image.as_ref().as_ref(),
            &tiny_skia::PixmapPaint::default(),
            tiny_skia::Transform::identity(),
            None,
        );
    }
}

/// Sidebar for pages that only hold the theme configuration.
pub(crate) fn draw_sidebar(
    pm: &mut PixmapMut<'_>,
    height: u32,
    active: super::Page,
    config: &niwoe_config::ThemeConfig,
) {
    super::draw_sidebar(
        pm,
        height,
        active,
        &crate::ui::tokens::theme_from_config(config),
    );
}

/// The settings card's glass, as the Hub's: one tint, rim and radius for
/// every page of the card.
pub(crate) fn paint_card(
    pm: &mut PixmapMut<'_>,
    width: u32,
    height: u32,
    config: &niwoe_config::ThemeConfig,
) {
    let surface = niwoe_config::ThemeSurface::Launcher;
    crate::glass_card::paint_glass(
        pm,
        Rect {
            x: 0,
            y: 0,
            width: width as i32,
            height: height as i32,
        },
        crate::ui::tokens::surface_radius_from_config(config, surface),
        config,
        surface,
    );
}
