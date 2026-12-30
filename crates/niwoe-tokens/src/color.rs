//! Core colour primitive and the canonical NIWOE palette.
//!
//! This is the single source of truth: `niwoe-config` (theme deserialization)
//! and `niwoe-ui` (render tokens) both re-export `Color`/`Palette` from here.
//! There is no second copy to hand-sync — see the design-tokens audit (2026-06-04).
//!
//! guard:allow-file: kanonische Single-Source der Palette; die rohen Hex-Farben
//! der Themes (DARK/LIGHT/default) werden hier *definiert*.

use std::{fmt, str::FromStr};

use serde::Deserialize;

/// 8-bit-per-channel RGBA colour. `Copy` so it passes through the render loop
/// without heap traffic. `Hash`/`Eq` so it can key caches.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct Color {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub a: u8,
}

impl Color {
    /// Fully transparent host/background colour. Renderer adapters use this
    /// when the compositor must remain visible outside a rounded surface.
    pub const TRANSPARENT: Color = Color::rgba(0, 0, 0, 0);

    pub const fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Self { r, g, b, a }
    }

    pub const fn rgb(r: u8, g: u8, b: u8) -> Self {
        Self::rgba(r, g, b, 0xff)
    }

    /// Channels as linear-ish 0..1 floats (r, g, b, a) for shader/GL paths.
    pub fn as_f32_array(self) -> [f32; 4] {
        [
            self.r as f32 / 255.0,
            self.g as f32 / 255.0,
            self.b as f32 / 255.0,
            self.a as f32 / 255.0,
        ]
    }

    /// `#rrggbb` (opaque) or `#rrggbbaa` (translucent) hex string.
    pub fn to_hex(self) -> String {
        if self.a == 255 {
            format!("#{:02x}{:02x}{:02x}", self.r, self.g, self.b)
        } else {
            format!("#{:02x}{:02x}{:02x}{:02x}", self.r, self.g, self.b, self.a)
        }
    }

    /// Linear interpolation towards `other` by `t` in [0,1]. Alpha is taken
    /// from `self` (the base), matching the render-loop tinting convention.
    pub fn lerp(&self, other: Color, t: f32) -> Color {
        let t = t.clamp(0.0, 1.0);
        let lerp_u8 = |x: u8, y: u8| -> u8 {
            (x as f32 + (y as f32 - x as f32) * t)
                .round()
                .clamp(0.0, 255.0) as u8
        };
        Color {
            r: lerp_u8(self.r, other.r),
            g: lerp_u8(self.g, other.g),
            b: lerp_u8(self.b, other.b),
            a: self.a,
        }
    }
}

impl FromStr for Color {
    type Err = String;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let s = s.trim_start_matches('#');
        let byte = |i: usize| -> Result<u8, String> {
            u8::from_str_radix(&s[i..i + 2], 16).map_err(|e| e.to_string())
        };
        // `is_ascii()` guard: byte() slices `&s[i..i+2]` by byte index, which
        // would panic on a non-char-boundary. Hex digits are ASCII, so for any
        // ASCII string byte length == char count and the slices are always on
        // boundaries; non-ASCII input falls through to the graceful Err arm
        // (e.g. a config value like "#€€" is 6 bytes but not hex).
        match s.len() {
            6 if s.is_ascii() => Ok(Self::rgb(byte(0)?, byte(2)?, byte(4)?)),
            8 if s.is_ascii() => Ok(Self::rgba(byte(0)?, byte(2)?, byte(4)?, byte(6)?)),
            _ => Err(format!(
                "invalid color \"#{}\": expected 6 or 8 hex digits",
                s
            )),
        }
    }
}

impl fmt::Display for Color {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.to_hex())
    }
}

impl<'de> Deserialize<'de> for Color {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        String::deserialize(d)?
            .parse()
            .map_err(serde::de::Error::custom)
    }
}

/// Resolved colour palette. `Copy` - pass by value, never clone in the render
/// loop. `niwoe-ui` re-exports this as `style::Palette`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Palette {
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

impl Palette {
    /// Whether this is a light mode: its text is dark.
    pub fn is_light(&self) -> bool {
        contrast_ratio(self.text, Color::rgb(255, 255, 255))
            > contrast_ratio(self.text, Color::rgb(0, 0, 0))
    }

    /// The **dark** mode: cold blue, almost black, with muted white text
    /// and one blue accent (`docs/DESIGN.md`, approved 2026-12-18).
    /// The one place they are written down: every program, the compositor
    /// and the themes (`niwoe_config::ThemeConfig::parse`) take them from
    /// here. The light mode differs **only**
    /// in these colours; geometry, radii and glass are shared.
    ///
    /// Roles the design draft leaves open (surfaces, border, error, warning)
    /// are derived in the same hue; text, status and controls meet the
    /// `contrast` test on glass over a black and a white wallpaper.
    pub const DARK: Palette = Palette {
        background: Color::rgb(0x0b, 0x0f, 0x17),
        surface: Color::rgb(0x10, 0x16, 0x24),
        surface_alt: Color::rgb(0x18, 0x20, 0x32),
        accent: Color::rgb(0x6e, 0xa8, 0xff),
        accent_alt: Color::rgb(0x5a, 0x94, 0xec),
        text: Color::rgb(0xe8, 0xec, 0xf3),
        text_dim: Color::rgb(0xa9, 0xb4, 0xc7),
        border: Color::rgb(0x2a, 0x34, 0x47),
        error: Color::rgb(0xff, 0x9e, 0x9e),
        warning: Color::rgb(0xf2, 0xb8, 0x66),
        success: Color::rgb(0x5f, 0xd4, 0xa0),
    };

    /// The **light** mode, the counterpart of [`Palette::DARK`].
    pub const LIGHT: Palette = Palette {
        background: Color::rgb(0xe6, 0xea, 0xf0),
        surface: Color::rgb(0xee, 0xf1, 0xf5),
        surface_alt: Color::rgb(0xd9, 0xdf, 0xe8),
        accent: Color::rgb(0x1d, 0x57, 0xc2),
        accent_alt: Color::rgb(0x18, 0x4a, 0xa6),
        text: Color::rgb(0x0f, 0x15, 0x24),
        text_dim: Color::rgb(0x36, 0x40, 0x57),
        border: Color::rgb(0xb4, 0xbe, 0xcd),
        error: Color::rgb(0x86, 0x18, 0x14),
        warning: Color::rgb(0x66, 0x39, 0x00),
        success: Color::rgb(0x06, 0x4f, 0x35),
    };

    /// The dark mode with **high contrast**, for eyes that need it: white on
    /// black, muted text nearly white, outlines as strong as controls. Text
    /// and status reach 7:1 (WCAG AAA), and the glass closes
    /// ([`crate::glass_alpha`]).
    pub const DARK_CONTRAST: Palette = Palette {
        background: Color::rgb(0x00, 0x00, 0x00),
        surface: Color::rgb(0x08, 0x08, 0x08),
        surface_alt: Color::rgb(0x1e, 0x1e, 0x1e),
        accent: Color::rgb(0xa8, 0xce, 0xff),
        accent_alt: Color::rgb(0x82, 0xb4, 0xf8),
        text: Color::rgb(0xff, 0xff, 0xff),
        text_dim: Color::rgb(0xdc, 0xdc, 0xdc),
        border: Color::rgb(0xa8, 0xa8, 0xa8),
        error: Color::rgb(0xff, 0xb4, 0xb4),
        warning: Color::rgb(0xff, 0xd2, 0x80),
        success: Color::rgb(0x86, 0xf0, 0xbe),
    };

    /// The light mode with high contrast; see [`Palette::DARK_CONTRAST`].
    pub const LIGHT_CONTRAST: Palette = Palette {
        background: Color::rgb(0xff, 0xff, 0xff),
        surface: Color::rgb(0xff, 0xff, 0xff),
        surface_alt: Color::rgb(0xec, 0xec, 0xec),
        accent: Color::rgb(0x08, 0x32, 0x80),
        accent_alt: Color::rgb(0x06, 0x28, 0x66),
        text: Color::rgb(0x00, 0x00, 0x00),
        text_dim: Color::rgb(0x2c, 0x2c, 0x2c),
        border: Color::rgb(0x54, 0x54, 0x54),
        error: Color::rgb(0x7a, 0x0c, 0x0c),
        warning: Color::rgb(0x56, 0x30, 0x00),
        success: Color::rgb(0x00, 0x42, 0x28),
    };

    /// The high-contrast counterpart of this palette's mode.
    pub fn high_contrast(&self) -> Palette {
        if self.is_light() {
            Self::LIGHT_CONTRAST
        } else {
            Self::DARK_CONTRAST
        }
    }

    /// Whether this palette is one of the high-contrast ones: only they
    /// put plain white and black against each other.
    pub fn is_high_contrast(&self) -> bool {
        contrast_ratio(self.text, self.background) > HIGH_CONTRAST_TEXT
    }

    /// The historical Tokyo-Night-Metro palette. No longer a shipped theme;
    /// retained only as a fixture for `niwoe-ui` render tests. Production
    /// defaults come from [`Palette::DARK`].
    pub const TOKYO_NIGHT_METRO: Palette = Palette {
        background: Color::rgb(0x1a, 0x1b, 0x26),
        surface: Color::rgb(0x24, 0x28, 0x3b),
        surface_alt: Color::rgb(0x1f, 0x23, 0x35),
        accent: Color::rgb(0x7a, 0xa2, 0xf7),
        accent_alt: Color::rgb(0xbb, 0x9a, 0xf7),
        text: Color::rgb(0xc0, 0xca, 0xf5),
        text_dim: Color::rgb(0xa9, 0xb1, 0xd6),
        border: Color::rgb(0x41, 0x48, 0x68),
        error: Color::rgb(0xf7, 0x76, 0x8e),
        warning: Color::rgb(0xe0, 0xaf, 0x68),
        success: Color::rgb(0x9e, 0xce, 0x6a),
    };

    /// Near-black foreground for placing text/icons on a LIGHT background or
    /// accent. Named once so the contrast pair isn't a magic value per call site.
    pub const TEXT_ON_LIGHT: Color = Color::rgb(0x0b, 0x0f, 0x17);
    /// Near-white foreground for placing text/icons on a DARK background/accent.
    pub const TEXT_ON_DARK: Color = Color::rgb(0xff, 0xff, 0xff);

    /// Semantic aliases retain the existing config/wire field names.
    pub const fn surface_base(self) -> Color {
        self.background
    }
    pub const fn surface_raised(self) -> Color {
        self.surface
    }
    pub const fn surface_overlay(self) -> Color {
        self.surface_alt
    }
    pub const fn border_subtle(self) -> Color {
        self.border
    }
    /// Essential control outlines need stronger contrast than decoration.
    pub const fn border_control(self) -> Color {
        self.text_dim
    }
    pub const fn border_focus(self) -> Color {
        self.text
    }
    pub fn on_accent(self) -> Color {
        contrast_text(self.accent)
    }
    /// Availability is enforced by input handling and also labelled.
    pub const fn text_disabled(self) -> Color {
        self.text_dim
    }
}

/// Perceived luminance (0..=255) via the Rec.601 weights. The ONE formula for
/// the whole codebase — `niwoe-config` (`appearance_is_light`) and the shell
/// (`accent_foreground`) both used to hand-roll this.
pub fn relative_luminance(c: Color) -> f32 {
    0.299 * c.r as f32 + 0.587 * c.g as f32 + 0.114 * c.b as f32
}

/// Luminance above which a colour reads as "light" and wants dark foreground.
pub const LIGHT_LUMINANCE_THRESHOLD: f32 = 150.0;

/// The contrast foreground ([`Palette::TEXT_ON_LIGHT`]/[`Palette::TEXT_ON_DARK`])
/// for text/icons drawn on top of `bg`: whichever has the higher WCAG
/// contrast, so a pressed (darkened) accent keeps readable text.
pub fn contrast_text(bg: Color) -> Color {
    if contrast_ratio(Palette::TEXT_ON_LIGHT, bg) >= contrast_ratio(Palette::TEXT_ON_DARK, bg) {
        Palette::TEXT_ON_LIGHT
    } else {
        Palette::TEXT_ON_DARK
    }
}

/// Text against background above this ratio means high contrast; the normal
/// modes stay well below, white on black has 21.
const HIGH_CONTRAST_TEXT: f32 = 20.5;

/// WCAG 2 contrast ratio (1..=21) of two opaque colours.
pub fn contrast_ratio(a: Color, b: Color) -> f32 {
    fn luminance(c: Color) -> f32 {
        let linear = |v: u8| {
            let s = v as f32 / 255.0;
            if s <= 0.04045 {
                s / 12.92
            } else {
                ((s + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * linear(c.r) + 0.7152 * linear(c.g) + 0.0722 * linear(c.b)
    }
    let (a, b) = (luminance(a), luminance(b));
    (a.max(b) + 0.05) / (a.min(b) + 0.05)
}

impl Default for Palette {
    /// The dark desktop theme is the built-in fallback.
    fn default() -> Self {
        Self::DARK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rgb_sets_alpha_opaque() {
        let c = Color::rgb(0x12, 0x34, 0x56);
        assert_eq!(c.a, 0xff);
        assert_eq!((c.r, c.g, c.b), (0x12, 0x34, 0x56));
    }

    #[test]
    fn rgba_preserves_alpha() {
        assert_eq!(Color::rgba(0, 0, 0, 0x80).a, 0x80);
    }

    #[test]
    fn luminance_orders_dark_below_light() {
        assert!(
            relative_luminance(Color::rgb(0, 0, 0)) < relative_luminance(Color::rgb(255, 255, 255))
        );
        assert!(relative_luminance(Palette::DARK.background) < LIGHT_LUMINANCE_THRESHOLD);
        assert!(relative_luminance(Palette::LIGHT.background) > LIGHT_LUMINANCE_THRESHOLD);
    }

    #[test]
    fn contrast_text_picks_dark_on_light_and_white_on_dark() {
        assert_eq!(
            contrast_text(Color::rgb(0xff, 0xff, 0xff)),
            Palette::TEXT_ON_LIGHT
        );
        assert_eq!(
            contrast_text(Color::rgb(0x00, 0x00, 0x00)),
            Palette::TEXT_ON_DARK
        );
    }

    #[test]
    fn lerp_midpoint_keeps_base_alpha() {
        let base = Color::rgba(0, 0, 0, 0x40);
        let mixed = base.lerp(Color::rgb(0xff, 0xff, 0xff), 0.5);
        assert_eq!(mixed.r, 128);
        assert_eq!(mixed.a, 0x40);
    }

    #[test]
    fn from_str_parses_rgb_and_rgba() {
        assert_eq!(
            "#112233".parse::<Color>().unwrap(),
            Color::rgb(0x11, 0x22, 0x33)
        );
        assert_eq!(
            "#11223344".parse::<Color>().unwrap(),
            Color::rgba(0x11, 0x22, 0x33, 0x44)
        );
    }

    #[test]
    fn from_str_rejects_multibyte_without_panicking() {
        assert!("#\u{20ac}\u{20ac}".parse::<Color>().is_err());
        assert!("\u{20ac}\u{20ac}".parse::<Color>().is_err());
        assert!("\u{20ac}\u{20ac}xx".parse::<Color>().is_err());
    }

    #[test]
    fn from_str_rejects_wrong_length() {
        assert!("#fff".parse::<Color>().is_err());
        assert!("#xyzxyz".parse::<Color>().is_err());
    }

    #[test]
    fn to_hex_roundtrips() {
        assert_eq!(Color::rgb(0x1a, 0x1b, 0x26).to_hex(), "#1a1b26");
        assert_eq!(Color::rgba(0x05, 0x08, 0x0c, 110).to_hex(), "#05080c6e");
    }

    #[test]
    fn metro_palette_anchors_match_spec() {
        let p = Palette::TOKYO_NIGHT_METRO;
        assert_eq!(p.accent, Color::rgb(0x7a, 0xa2, 0xf7));
        assert_eq!(p.background, Color::rgb(0x1a, 0x1b, 0x26));
        assert_eq!(p.text, Color::rgb(0xc0, 0xca, 0xf5));
        assert_eq!(p.error, Color::rgb(0xf7, 0x76, 0x8e));
    }

    #[test]
    fn default_palette_is_dark() {
        assert_eq!(Palette::default(), Palette::DARK);
    }

    #[test]
    fn dark_palette_anchors_match_design() {
        let p = Palette::DARK;
        assert_eq!(p.background, Color::rgb(0x0b, 0x0f, 0x17));
        assert_eq!(p.surface, Color::rgb(0x10, 0x16, 0x24));
        assert_eq!(p.accent, Color::rgb(0x6e, 0xa8, 0xff));
        assert_eq!(p.text, Color::rgb(0xe8, 0xec, 0xf3));
        assert_eq!(p.success, Color::rgb(0x5f, 0xd4, 0xa0));
    }

    #[test]
    fn light_palette_anchors_match_design() {
        let p = Palette::LIGHT;
        assert_eq!(p.background, Color::rgb(0xe6, 0xea, 0xf0));
        assert_eq!(p.surface, Color::rgb(0xee, 0xf1, 0xf5));
        assert_eq!(p.accent, Color::rgb(0x1d, 0x57, 0xc2));
        assert_eq!(p.text, Color::rgb(0x0f, 0x15, 0x24));
    }

    #[test]
    fn text_on_the_accent_follows_the_design() {
        assert_eq!(contrast_text(Palette::DARK.accent), Palette::TEXT_ON_LIGHT);
        assert_eq!(contrast_text(Palette::LIGHT.accent), Palette::TEXT_ON_DARK);
        assert!(contrast_ratio(Color::rgb(0, 0, 0), Color::rgb(255, 255, 255)) > 20.9);
    }

    #[test]
    fn dark_and_light_differ_only_in_being_distinct_tables() {
        // Sanity: the two shipped palettes are genuinely different colour
        // tables (the only thing a theme switch swaps).
        assert_ne!(Palette::DARK, Palette::LIGHT);
        assert_ne!(Palette::DARK.background, Palette::LIGHT.background);
    }
}
