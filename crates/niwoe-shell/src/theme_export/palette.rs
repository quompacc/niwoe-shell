//! Colours and names derived from the theme for other toolkits.

use niwoe_config::{Color, ThemeConfig};
use niwoe_tokens::Toolkit;

/// Derived shades shared by the GTK and Qt files. All of them mix theme
/// colours; none is a colour of its own.
pub(super) struct Shades {
    pub(super) control: Color,
    pub(super) control_hover: Color,
    pub(super) control_pressed: Color,
    pub(super) knob: Color,
    pub(super) knob_hover: Color,
    pub(super) scroll: Color,
    pub(super) scroll_hover: Color,
    pub(super) on_accent: Color,
    pub(super) on_error: Color,
    pub(super) on_warning: Color,
    pub(super) on_success: Color,
}

impl Shades {
    pub(super) fn of(theme: &ThemeConfig) -> Self {
        let c = &theme.colors;
        let t = Toolkit::DEFAULT;
        // A light knob on dark controls, a white-ish one on light controls.
        let knob = if theme.appearance_is_light() {
            c.surface
        } else {
            c.text
        };
        Self {
            control: c.surface_alt,
            control_hover: c.surface_alt.lerp(c.text, t.control_hover),
            control_pressed: c.surface_alt.lerp(c.text, t.control_pressed),
            knob,
            knob_hover: knob.lerp(c.accent, t.knob_hover),
            scroll: c.surface.lerp(c.text, t.scroll),
            scroll_hover: c.surface.lerp(c.text, t.scroll_hover),
            on_accent: readable_on(c.accent),
            on_error: readable_on(c.error),
            on_warning: readable_on(c.warning),
            on_success: readable_on(c.success),
        }
    }
}

/// The icon theme for other programs. NIWOE's own panel uses
/// `theme.icons.theme` because it needs the recolourable `-symbolic` set
/// ("Papirus"); programs want the full-colour dark or light variant.
pub(super) fn app_icon_theme(theme: &ThemeConfig) -> String {
    let base = theme.icons.theme.trim();
    if base.eq_ignore_ascii_case("Papirus") {
        if theme.appearance_is_light() {
            "Papirus-Light".to_string()
        } else {
            "Papirus-Dark".to_string()
        }
    } else {
        base.to_string()
    }
}

/// Text on a filled `bg` (accent, error, ...): the shell's "Schrift auf
/// Akzent" (DESIGN.md), whichever of near-black and white has the higher
/// contrast. The mode's own text colour is no choice here: in the light
/// mode it is dark, like the dark accent it would sit on.
pub(super) fn readable_on(bg: Color) -> Color {
    niwoe_tokens::contrast_text(bg)
}

/// The GNOME accent name nearest to `accent` by hue (GNOME offers a fixed
/// list). Greyish accents become "slate".
pub(super) fn accent_name(accent: Color) -> &'static str {
    let (r, g, b) = (
        accent.r as f32 / 255.0,
        accent.g as f32 / 255.0,
        accent.b as f32 / 255.0,
    );
    let max = r.max(g).max(b);
    let min = r.min(g).min(b);
    let delta = max - min;
    if max <= 0.0 || delta / max < 0.2 {
        return "slate";
    }
    let hue = if max == r {
        60.0 * ((g - b) / delta).rem_euclid(6.0)
    } else if max == g {
        60.0 * ((b - r) / delta + 2.0)
    } else {
        60.0 * ((r - g) / delta + 4.0)
    };
    match hue {
        h if h < 15.0 => "red",
        h if h < 40.0 => "orange",
        h if h < 65.0 => "yellow",
        h if h < 165.0 => "green",
        h if h < 200.0 => "teal",
        h if h < 255.0 => "blue",
        h if h < 290.0 => "purple",
        h if h < 340.0 => "pink",
        _ => "red",
    }
}
