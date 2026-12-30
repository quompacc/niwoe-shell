use std::fmt;

use niwoe_tokens::Palette;
use serde::Deserialize;

use super::{Color, ThemeColors};

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Decorations {
    /// The corners of controls; larger surfaces follow from it.
    pub corner_radius: u32,
    /// Glass: a tint over what the compositor blurs behind it.
    pub glass: bool,
    /// Cover of that tint (0.0..1.0).
    pub glass_alpha: f32,
    /// Cover of the bar's glass when it differs from `glass_alpha`: the
    /// shell measures what lies behind the bar on its own. Set at run time,
    /// never read from a theme file.
    #[serde(skip)]
    pub bar_glass_alpha: Option<f32>,
    pub glass_blur: bool,
    /// Cover of the rim round a card of glass (0.0..1.0).
    pub glass_frame_alpha: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ThemeSurface {
    Panel,
    Launcher,
    Popup,
    Modal,
    Control,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SurfaceTreatment {
    pub radius: f32,
    pub fill_alpha: u8,
    pub frame_alpha: u8,
}

impl Default for Decorations {
    // Not one value of its own: how things look is said in `niwoe-tokens`.
    fn default() -> Self {
        Self {
            corner_radius: niwoe_tokens::Radius::DEFAULT.md as u32,
            glass: true,
            glass_alpha: niwoe_tokens::chrome::SURFACE_ALPHA as f32 / 255.0,
            bar_glass_alpha: None,
            glass_blur: true,
            glass_frame_alpha: niwoe_tokens::glass::FRAME_ALPHA as f32 / 255.0,
        }
    }
}

impl Decorations {
    /// Minimum useful restored client area, still capped by the available output.
    pub const RESTORE_MIN_WIDTH: i32 = 160;
    pub const RESTORE_MIN_HEIGHT: i32 = 100;
    /// Cover of the tint a shell surface paints over the blur niri draws
    /// behind it.
    pub fn shell_surface_fill_alpha(&self, surface: ThemeSurface) -> u8 {
        self.surface_treatment(surface).fill_alpha
    }
    pub fn surface_radius(&self, surface: ThemeSurface) -> f32 {
        let base = self.corner_radius as f32;
        if base <= 0.0 {
            return 0.0;
        }
        match surface {
            ThemeSurface::Panel | ThemeSurface::Launcher => {
                base * niwoe_tokens::Radius::DEFAULT.lg as f32
                    / niwoe_tokens::Radius::DEFAULT.md as f32
            }
            ThemeSurface::Popup | ThemeSurface::Modal => {
                base * niwoe_tokens::Radius::DEFAULT.lg as f32
                    / niwoe_tokens::Radius::DEFAULT.md as f32
            }
            ThemeSurface::Control => base,
        }
    }

    pub fn surface_treatment(&self, surface: ThemeSurface) -> SurfaceTreatment {
        if !self.glass {
            return SurfaceTreatment {
                radius: self.surface_radius(surface),
                fill_alpha: 0xff,
                frame_alpha: 0xff,
            };
        }

        // Shared approved material for panel, launcher and popups.
        let opacity = match (surface, self.bar_glass_alpha) {
            (ThemeSurface::Panel, Some(bar)) => bar,
            _ => self.glass_alpha,
        }
        .clamp(0.0, 1.0);
        SurfaceTreatment {
            radius: self.surface_radius(surface),
            fill_alpha: alpha_byte(opacity),
            frame_alpha: alpha_byte(self.glass_frame_alpha),
        }
    }
}

fn alpha_byte(value: f32) -> u8 {
    (value.clamp(0.0, 1.0) * 255.0).round() as u8
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Fonts {
    pub ui: String,
    /// The user's text size; set at run time ([`crate::Access`]), never
    /// read from a theme file.
    #[serde(skip, default = "full_size")]
    pub text_percent: u32,
}

fn full_size() -> u32 {
    crate::Access::default().text_percent
}

impl Default for Fonts {
    // Shared by both themes. The shell draws at its own sizes (13 px); the
    // points are for the programs of others, where 10 is the same height.
    fn default() -> Self {
        Self {
            ui: "Inter 10".to_string(),
            text_percent: full_size(),
        }
    }
}

impl Fonts {
    /// The UI font family with any trailing Pango-style point size stripped:
    /// "Adwaita Sans 11" -> "Adwaita Sans". Used to resolve the active font;
    /// the size itself is not yet honoured (the render scale is fixed).
    pub fn ui_family(&self) -> &str {
        let trimmed = self.ui.trim();
        match trimmed.rsplit_once(' ') {
            Some((head, tail))
                if !tail.is_empty() && tail.chars().all(|c| c.is_ascii_digit() || c == '.') =>
            {
                head.trim_end()
            }
            _ => trimmed,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Icons {
    pub theme: String,
}

impl Default for Icons {
    fn default() -> Self {
        Self {
            theme: "Papirus-Dark".to_string(),
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Cursor {
    pub theme: String,
    pub size: u32,
}

impl Default for Cursor {
    fn default() -> Self {
        Self {
            theme: crate::config::DEFAULT_CURSOR_THEME.to_string(),
            size: 24,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub enum WallpaperMode {
    #[default]
    Fill,
    Fit,
    Center,
    Tile,
}

impl fmt::Display for WallpaperMode {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Fill => "fill",
            Self::Fit => "fit",
            Self::Center => "center",
            Self::Tile => "tile",
        })
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct Wallpaper {
    pub path: String,
    #[serde(default)]
    pub mode: WallpaperMode,
}

#[derive(Debug, Clone, Deserialize, Default)]
#[serde(default)]
pub struct ThemeConfig {
    pub colors: ThemeColors,
    pub decorations: Decorations,
    pub fonts: Fonts,
    pub icons: Icons,
    pub cursor: Cursor,
    pub wallpaper: Option<Wallpaper>,
}

impl ThemeConfig {
    /// See [`Palette::glass_tint`].
    pub fn glass_tint_color(&self) -> Color {
        Palette::from(&self.colors).glass_tint()
    }

    pub fn appearance_is_light(&self) -> bool {
        let bg = self.colors.background;
        let lum = 0.299 * bg.r as f32 + 0.587 * bg.g as f32 + 0.114 * bg.b as f32;
        lum > 140.0
    }
}

#[cfg(test)]
mod tests {
    use super::{Color, Cursor, Decorations, Fonts, ThemeColors, ThemeConfig, ThemeSurface};

    #[test]
    fn test_theme_colors_default_is_dark_palette() {
        // Defaults derive from the single source `Palette::DARK`.
        let colors = ThemeColors::default();
        assert_eq!(colors.background, niwoe_tokens::Palette::DARK.background);
        assert_eq!(colors.surface, niwoe_tokens::Palette::DARK.surface);
        assert_eq!(colors.surface_alt, niwoe_tokens::Palette::DARK.surface_alt);
        assert_eq!(colors.accent, niwoe_tokens::Palette::DARK.accent);
        assert_eq!(colors.accent_alt, niwoe_tokens::Palette::DARK.accent_alt);
        assert_eq!(colors.text, niwoe_tokens::Palette::DARK.text);
        assert_eq!(colors.text_dim, niwoe_tokens::Palette::DARK.text_dim);
        assert_eq!(colors.border, niwoe_tokens::Palette::DARK.border);
        assert_eq!(colors.error, niwoe_tokens::Palette::DARK.error);
        assert_eq!(colors.warning, niwoe_tokens::Palette::DARK.warning);
        assert_eq!(colors.success, niwoe_tokens::Palette::DARK.success);
    }

    #[test]
    fn test_theme_config_partial_toml_fills_new_defaults() {
        let config: ThemeConfig = toml::from_str(
            r##"
            [colors]
            background = "#000000"
            "##,
        )
        .expect("partial theme config should deserialize");

        assert_eq!(config.colors.background, Color::rgb(0x00, 0x00, 0x00));
        assert_eq!(config.colors.surface, niwoe_tokens::Palette::DARK.surface);
        assert_eq!(
            config.colors.surface_alt,
            niwoe_tokens::Palette::DARK.surface_alt
        );
        assert_eq!(config.colors.accent, niwoe_tokens::Palette::DARK.accent);
        assert_eq!(
            config.colors.accent_alt,
            niwoe_tokens::Palette::DARK.accent_alt
        );
        assert_eq!(config.colors.text, niwoe_tokens::Palette::DARK.text);
        assert_eq!(config.colors.text_dim, niwoe_tokens::Palette::DARK.text_dim);
        assert_eq!(config.colors.border, niwoe_tokens::Palette::DARK.border);
        assert_eq!(config.colors.error, niwoe_tokens::Palette::DARK.error);
        assert_eq!(config.colors.warning, niwoe_tokens::Palette::DARK.warning);
        assert_eq!(config.colors.success, niwoe_tokens::Palette::DARK.success);
    }

    #[test]
    fn surface_treatment_uses_theme_radius_and_glass_alpha() {
        let decorations = Decorations {
            corner_radius: 10,
            glass: true,
            glass_alpha: 0.5,
            glass_frame_alpha: 0.25,
            ..Decorations::default()
        };

        let modal = decorations.surface_treatment(ThemeSurface::Modal);
        assert_eq!(modal.radius, 15.0);
        assert_eq!(modal.fill_alpha, 128);
        assert_eq!(modal.frame_alpha, 64);
        assert_eq!(decorations.surface_radius(ThemeSurface::Control), 10.0);

        let panel = decorations.surface_treatment(ThemeSurface::Panel);
        assert_eq!(panel.radius, 15.0);
        assert_eq!(panel.fill_alpha, 128);

        let popup = decorations.surface_treatment(ThemeSurface::Popup);
        assert_eq!(popup.radius, 15.0);
    }

    #[test]
    fn panel_and_launcher_share_the_popup_tint() {
        for decorations in [
            Decorations::default(),
            Decorations {
                glass_alpha: 0.5,
                ..Decorations::default()
            },
        ] {
            let popup = decorations.surface_treatment(ThemeSurface::Popup);
            for surface in [ThemeSurface::Panel, ThemeSurface::Launcher] {
                assert_eq!(decorations.surface_treatment(surface), popup);
                assert_eq!(
                    decorations.shell_surface_fill_alpha(surface),
                    popup.fill_alpha
                );
                let no_blur = Decorations {
                    glass_blur: false,
                    ..decorations.clone()
                };
                assert_eq!(no_blur.shell_surface_fill_alpha(surface), popup.fill_alpha);
                let solid = Decorations {
                    glass: false,
                    ..decorations.clone()
                };
                assert_eq!(solid.shell_surface_fill_alpha(surface), 255);
            }
        }
    }
    #[test]
    fn surface_treatment_non_glass_is_opaque_without_blur() {
        let decorations = Decorations {
            corner_radius: 0,
            glass: false,
            glass_blur: true,
            ..Decorations::default()
        };

        let popup = decorations.surface_treatment(ThemeSurface::Popup);
        assert_eq!(popup.radius, 0.0);
        assert_eq!(popup.fill_alpha, 0xff);
        assert_eq!(popup.frame_alpha, 0xff);
    }

    #[test]
    fn theme_config_appearance_tracks_background_luminance() {
        let mut config = ThemeConfig::default();
        config.colors.background = Color::rgb(0xf0, 0xf0, 0xf0);
        assert!(config.appearance_is_light());
        config.colors.background = Color::rgb(0x10, 0x18, 0x20);
        assert!(!config.appearance_is_light());
    }

    #[test]
    fn test_fonts_default_uses_inter() {
        let fonts = Fonts::default();
        assert_eq!(fonts.ui, "Inter 10");
    }

    #[test]
    fn ui_family_strips_trailing_size() {
        let mk = |ui: &str| Fonts {
            ui: ui.to_string(),
            ..Fonts::default()
        };
        assert_eq!(mk("Adwaita Sans 11").ui_family(), "Adwaita Sans");
        assert_eq!(mk("Noto Sans 13.5").ui_family(), "Noto Sans");
        assert_eq!(mk("Inter").ui_family(), "Inter");
        assert_eq!(mk("  Cantarell 12  ").ui_family(), "Cantarell");
    }

    #[test]
    fn test_cursor_default_is_breeze() {
        let cursor = Cursor::default();
        assert_eq!(cursor.theme, "breeze_cursors");
        assert_eq!(cursor.size, 24);
    }
}
