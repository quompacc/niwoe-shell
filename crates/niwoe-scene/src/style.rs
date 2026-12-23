//! Colours and radii of the lock screen and the login, taken once from a
//! theme and fixed for the program's lifetime.

use niwoe_tokens::{Color, Palette};

#[derive(Debug, Clone, Copy)]
pub struct Style {
    /// The palette as drawn on glass (`Palette::on_glass`).
    pub palette: Palette,
    pub card_radius: f32,
    /// The glass card's frame (the theme's border at its glass opacity).
    pub frame: Color,
    pub light: bool,
}

impl Style {
    /// The theme's colours as the glass card draws them.
    pub fn from_theme(theme: &niwoe_config::ThemeConfig) -> Style {
        let c = &theme.colors;
        let palette = Palette {
            background: c.background,
            surface: c.surface,
            surface_alt: c.surface_alt,
            accent: c.accent,
            accent_alt: c.accent_alt,
            text: c.text,
            text_dim: c.text_dim,
            border: c.border,
            error: c.error,
            warning: c.warning,
            success: c.success,
        };
        let popup = niwoe_config::ThemeSurface::Popup;
        let frame_alpha = theme.decorations.surface_treatment(popup).frame_alpha;
        Style {
            palette: palette.on_glass(),
            card_radius: theme.decorations.surface_radius(popup),
            frame: Color::rgba(c.border.r, c.border.g, c.border.b, frame_alpha),
            light: palette.is_light(),
        }
    }

    /// The named theme's style, or the built-in default theme's when it
    /// cannot be read.
    pub fn load(theme_name: &str) -> Style {
        Style::load_with_font(theme_name, niwoe_config::Access::default()).0
    }

    /// [`Style::load`] and the theme's UI font (`"Inter 11"`).
    pub fn load_with_font(theme_name: &str, access: niwoe_config::Access) -> (Style, String) {
        let mut manager = niwoe_config::ThemeManager::new().for_access(access);
        let name = theme_name.trim();
        let name = if name.is_empty() { "dark" } else { name };
        if let Err(err) = manager.set_theme(name) {
            tracing::warn!(theme = name, error = %err, "theme load failed; using default");
        }
        let theme = &manager.current().config;
        (Style::from_theme(theme), theme.fonts.ui.clone())
    }
}
