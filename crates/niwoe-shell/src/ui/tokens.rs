use niwoe_config::{Color, ThemeConfig, ThemeSurface};
use niwoe_ui::style::{
    Palette as UiPalette, Radius as UiRadius, Spacing as UiSpacing, Theme as UiTheme,
};

/// Pixel-format adaptation, with no change to the design color itself.
pub(crate) fn bgra_color(color: Color) -> Color {
    Color::rgba(color.b, color.g, color.r, color.a)
}

/// For tiny-skia controls drawn directly into the shell's BGRA buffer.
pub(crate) fn bgra_palette_from_config(config: &ThemeConfig) -> UiPalette {
    palette_from_config(config).map(bgra_color)
}

pub(crate) fn color_with_alpha(color: Color, alpha: u8) -> Color {
    color.with_alpha(alpha)
}

pub(crate) fn glass_foreground_from_config(config: &ThemeConfig) -> Color {
    config.colors.text
}

pub(crate) fn glass_dim_from_config(config: &ThemeConfig) -> Color {
    palette_from_config(config).text_dim
}

pub(crate) fn glass_border_from_config(config: &ThemeConfig) -> Color {
    let treatment = config.decorations.surface_treatment(ThemeSurface::Popup);
    color_with_alpha(config.colors.border, treatment.frame_alpha)
}

pub(crate) fn accent_foreground_from_config(config: &ThemeConfig) -> Color {
    // One central formula + named contrast pair (Palette::TEXT_ON_LIGHT/DARK).
    niwoe_tokens::contrast_text(config.colors.accent)
}

pub(crate) fn surface_radius_from_config(config: &ThemeConfig, surface: ThemeSurface) -> i32 {
    niwoe_tokens::corners::radius(config.decorations.surface_radius(surface).round() as i32)
}

fn radius_scale_from_config(config: &ThemeConfig) -> UiRadius {
    let card = surface_radius_from_config(config, ThemeSurface::Popup);
    let control = surface_radius_from_config(config, ThemeSurface::Control);
    UiRadius {
        none: 0,
        sm: (control * niwoe_tokens::Radius::DEFAULT.sm / niwoe_tokens::Radius::DEFAULT.md).max(0),
        md: control.max(0),
        lg: surface_radius_from_config(config, ThemeSurface::Panel).max(0),
        xl: card.max(0),
    }
}

/// The theme's colours as the shell draws them: on glass
/// (`niwoe_tokens::Palette::on_glass`).
pub(crate) fn palette_from_config(config: &ThemeConfig) -> UiPalette {
    UiPalette::from(&config.colors).on_glass()
}

pub(crate) fn glass_palette_from_config(config: &ThemeConfig) -> UiPalette {
    let mut palette = palette_from_config(config);
    palette.border = glass_border_from_config(config);
    palette
}

pub(crate) fn theme_from_config(config: &ThemeConfig) -> UiTheme {
    UiTheme {
        palette: palette_from_config(config),
        spacing: UiSpacing::DEFAULT,
        radius: radius_scale_from_config(config),
    }
}

pub(crate) fn glass_theme_from_config(config: &ThemeConfig) -> UiTheme {
    UiTheme {
        palette: glass_palette_from_config(config),
        spacing: UiSpacing::DEFAULT,
        radius: radius_scale_from_config(config),
    }
}
