use std::fmt;

use serde::Deserialize;

use super::Color;

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct ThemeColors {
    pub background: Color,
    pub surface: Color,
    pub surface_alt: Color,
    pub accent: Color,
    pub accent_alt: Color,
    pub text: Color,
    pub text_dim: Color,
    pub border: Color,
    pub error: Color,
    pub warning: Color,
    pub success: Color,
}

impl Default for ThemeColors {
    // Defaults derive from the canonical palette in `niwoe_tokens` — the
    // single source of truth. No hand-synced mirror (design-tokens audit
    // 2026-06-04). The per-field hex assertions in the tests below guard that
    // this stays equal to the documented Tokyo-Night-Metro spec.
    fn default() -> Self {
        niwoe_tokens::Palette::DARK.into()
    }
}

impl From<niwoe_tokens::Palette> for ThemeColors {
    fn from(p: niwoe_tokens::Palette) -> Self {
        Self {
            background: p.background,
            surface: p.surface,
            surface_alt: p.surface_alt,
            accent: p.accent,
            accent_alt: p.accent_alt,
            text: p.text,
            text_dim: p.text_dim,
            border: p.border,
            error: p.error,
            warning: p.warning,
            success: p.success,
        }
    }
}

impl From<&ThemeColors> for niwoe_tokens::Palette {
    fn from(c: &ThemeColors) -> Self {
        Self {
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
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
#[serde(default)]
pub struct Decorations {
    pub border_width: u32,
    pub corner_radius: u32,
    /// Corner radius of floating compositor-owned window frames. Kept
    /// separate from shell-card radius so SSD tuning cannot move the panel.
    pub window_corner_radius: u32,
    pub shadow: bool,
    pub shadow_radius: u32,
    pub shadow_radius_top: u32,
    pub shadow_alpha: f32,
    pub shadow_offset_y: i32,
    pub gap: u32,
    /// Liquid-glass titlebar: translucent tinted fill with a specular top
    /// edge instead of an opaque bar. Blur-behind lands in a later phase.
    pub glass: bool,
    /// Base fill opacity of the glass titlebar (0.0..1.0).
    pub glass_alpha: f32,
    /// Cover of the bar's glass when it differs from `glass_alpha`: the
    /// shell measures what lies behind the bar on its own. Set at run time,
    /// never read from a theme file.
    #[serde(skip)]
    pub bar_glass_alpha: Option<f32>,
    /// Specular top-edge highlight strength (0.0..~1.5).
    pub glass_specular: f32,
    /// Use the textured blur-behind glass (frosted) instead of the
    /// tint-only fallback. Requires `glass = true`.
    pub glass_blur: bool,
    /// Blur radius behind the glass, in physical pixels.
    pub glass_blur_radius: f32,
    /// Opacity of the cool-white glass window frame (0.0..1.0).
    pub glass_frame_alpha: f32,
    /// Base opacity of the colour veil on the glass window buttons (0.0..1.0).
    pub glass_button_alpha: f32,
    /// Opacity of the hairline dividers between the glass-titlebar button zones
    /// (0.0..1.0). Central so the compositor no longer hardcodes it.
    pub glass_divider_alpha: f32,
    /// Optional explicit tint colour for the frosted glass — the "blur
    /// accent". When `None` the glass tints toward the surface colour as
    /// before; when set, this colour drives the tint on every glass surface
    /// (titlebar, panel, launcher, popups), decoupling the blur accent from
    /// `surface` so it can be themed independently.
    pub glass_tint_color: Option<Color>,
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
    pub tint_amount: f32,
    pub blur_radius: f32,
    pub fill_alpha: u8,
    pub frame_alpha: u8,
}

impl Default for Decorations {
    // THE single source of truth for every non-colour decoration value. Both
    // shipped themes (`dark`/`light`) carry only `[colors]`, so these defaults
    // define the shared geometry/glass treatment for all of them. The glass
    // values follow the "andeutung" target measured from the reference mockups
    // (GUI_CENTRALIZATION_PLAN §5): nearly opaque fills, a faint blur and a
    // light tint instead of the old heavy frosted glass.
    fn default() -> Self {
        Self {
            border_width: 1,
            corner_radius: niwoe_tokens::Radius::DEFAULT.md as u32,
            window_corner_radius: niwoe_tokens::Radius::DEFAULT.md as u32,
            shadow: true,
            shadow_radius: 18,
            shadow_radius_top: 9,
            shadow_alpha: 0.18,
            shadow_offset_y: 2,
            gap: 8,
            glass: true,
            // High = opaque frosted surface (the launcher look the user signed
            // off on). Transparency stays a hint; the frost does the work.
            glass_alpha: niwoe_tokens::chrome::SURFACE_ALPHA as f32 / 255.0,
            bar_glass_alpha: None,
            glass_specular: 0.6,
            glass_blur: true,
            // Strong frosted blur — the surfaces must read as milk-glass, not
            // clear glass. (User feedback: blur far too weak at 3.)
            glass_blur_radius: 20.0,
            glass_frame_alpha: 0.4,
            glass_button_alpha: 0.45,
            glass_divider_alpha: 0.30,
            glass_tint_color: None,
        }
    }
}

impl Decorations {
    /// Minimum useful restored client area, still capped by the available output.
    pub const RESTORE_MIN_WIDTH: i32 = 160;
    pub const RESTORE_MIN_HEIGHT: i32 = 100;
    /// All compositor-owned glass uses the approved popup material.
    pub fn compositor_surface_treatment(&self, surface: ThemeSurface) -> SurfaceTreatment {
        self.surface_treatment(surface)
    }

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
                tint_amount: 1.0,
                blur_radius: 0.0,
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
        let tint_amount = opacity;
        let blur_radius = if self.glass_blur {
            self.glass_blur_radius.max(0.0)
        } else {
            0.0
        };
        SurfaceTreatment {
            radius: self.surface_radius(surface),
            tint_amount,
            blur_radius,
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
    // Central UI-font default. Both shipped themes used "Inter 11"; with the
    // 2-theme model the font is a shared non-colour default, not per-theme.
    fn default() -> Self {
        Self {
            ui: "Inter 11".to_string(),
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
    pub fn glass_tint_color(&self) -> Color {
        self.decorations
            .glass_tint_color
            .unwrap_or(self.colors.surface_alt)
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
    fn test_decorations_default_central_glass() {
        // The one place non-colour decoration values live. Glass tuned to the
        // "andeutung" target (mockup): near-opaque fill, faint blur+tint.
        let decorations = Decorations::default();
        assert_eq!(decorations.border_width, 1);
        assert_eq!(decorations.corner_radius, 8);
        assert!(decorations.shadow);
        assert_eq!(decorations.window_corner_radius, 8);
        assert_eq!(decorations.shadow_radius, 18);
        assert_eq!(decorations.shadow_radius_top, 9);
        assert_eq!(decorations.shadow_alpha, 0.18);
        assert_eq!(decorations.shadow_offset_y, 2);
        assert_eq!(decorations.gap, 8);
        assert!(decorations.glass);
        assert_eq!(
            decorations.glass_alpha,
            niwoe_tokens::chrome::SURFACE_ALPHA as f32 / 255.0
        );
        assert_eq!(decorations.glass_blur_radius, 20.0);
        assert_eq!(decorations.glass_divider_alpha, 0.30);
    }

    #[test]
    fn test_glass_tint_color_defaults_none_and_parses() {
        // No-regress contract for the blur-accent decoupling: absent means
        // None (tint follows surface as before); a hex value parses to Some.
        assert_eq!(Decorations::default().glass_tint_color, None);

        let config: ThemeConfig = toml::from_str(
            r##"
            [decorations]
            glass_tint_color = "#5b9bd5"
            "##,
        )
        .expect("decorations with glass_tint_color should deserialize");
        assert_eq!(
            config.decorations.glass_tint_color,
            Some(Color::rgb(0x5b, 0x9b, 0xd5))
        );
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
        assert_eq!(config.decorations.border_width, 1);
        assert_eq!(config.decorations.corner_radius, 8);
        assert_eq!(config.decorations.window_corner_radius, 8);
        assert!(config.decorations.shadow);
        assert_eq!(config.decorations.shadow_radius, 18);
        assert_eq!(config.decorations.shadow_radius_top, 9);
        assert_eq!(config.decorations.shadow_alpha, 0.18);
        assert_eq!(config.decorations.shadow_offset_y, 2);
        assert_eq!(config.decorations.gap, 8);
    }

    #[test]
    fn surface_treatment_uses_theme_radius_and_glass_alpha() {
        let decorations = Decorations {
            corner_radius: 10,
            glass: true,
            glass_alpha: 0.5,
            glass_frame_alpha: 0.25,
            glass_blur_radius: 12.0,
            ..Decorations::default()
        };

        let modal = decorations.surface_treatment(ThemeSurface::Modal);
        assert_eq!(modal.radius, 15.0);
        assert_eq!(modal.fill_alpha, 128);
        assert_eq!(modal.frame_alpha, 64);
        // Tint solidity is driven by glass_alpha (the one knob), not a tint field.
        assert_eq!(modal.tint_amount, 0.5);
        assert_eq!(modal.blur_radius, 12.0);
        assert_eq!(decorations.surface_radius(ThemeSurface::Control), 10.0);

        let panel = decorations.surface_treatment(ThemeSurface::Panel);
        assert_eq!(panel.radius, 15.0);
        // Tint, blur and fill are uniform across every surface (only the radius
        // differs) — panel == modal == popup == titlebar.
        assert_eq!(panel.fill_alpha, 128);
        assert_eq!(panel.tint_amount, 0.5);
        assert_eq!(panel.blur_radius, 12.0);

        let popup = decorations.surface_treatment(ThemeSurface::Popup);
        assert_eq!(popup.radius, 15.0);
        assert_eq!(popup.tint_amount, 0.5);
        assert_eq!(popup.blur_radius, 12.0);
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
            let popup = decorations.compositor_surface_treatment(ThemeSurface::Popup);
            for surface in [ThemeSurface::Panel, ThemeSurface::Launcher] {
                assert_eq!(decorations.compositor_surface_treatment(surface), popup);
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
        assert_eq!(popup.tint_amount, 1.0);
        assert_eq!(popup.blur_radius, 0.0);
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
        assert_eq!(fonts.ui, "Inter 11");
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
