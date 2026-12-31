//! Glass opacity: how much of the tint covers the blurred backdrop.
//!
//! niri blurs what lies behind the shell's surfaces (`ext-background-effect`,
//! with its default xray the backdrop is always the wallpaper). The shell
//! only paints a translucent tint over it. `docs/DESIGN.md` asks for about
//! 74 % in the dark and 59 % in the light mode, and for more cover where the
//! wallpaper would pull muted text under 4.5:1. [`glass_alpha`] returns the
//! least cover that keeps muted text readable over the backdrop's brightest
//! and darkest spot, never less than the design value.
//!
//! guard:allow-file: canonical glass opacity definitions in niwoe-tokens.

use crate::{contrast_ratio, Color, Interaction, Palette};

/// What lies behind a glass surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Backdrop {
    /// No blur: the sharp wallpaper or windows show through, so the tint is
    /// nearly opaque ([`crate::chrome::SURFACE_ALPHA`]).
    Unblurred,
    /// The blurred wallpaper, as the grey levels (0..=255, by luminance) of
    /// its darkest and brightest region.
    Blurred { darkest: u8, brightest: u8 },
}

/// Design cover of the dark glass, about 74 %.
pub const DARK_MIN_ALPHA: u8 = 189;
/// Design cover of the light glass, about 59 %.
pub const LIGHT_MIN_ALPHA: u8 = 150;
/// Extra cover on top of the computed minimum: the measured regions are
/// averages, and the blur kernel is the compositor's.
pub const SAFETY_ALPHA: u8 = 10;
/// Text on glass must reach this contrast (WCAG AA for body text).
const TEXT_CONTRAST: f32 = 4.5;
/// How far muted text on glass moves toward the full text colour. Glass lets
/// the wallpaper through; a little more contrast in the muted text lets the
/// glass stay thinner (Round 5: about 84 % over a bright picture instead of
/// 95 %) while the text keeps 4.5:1.
pub const GLASS_DIM_LIFT: f32 = 0.4;

/// Cover of the rim round a card of glass.
pub const FRAME_ALPHA: u8 = 102;

/// How our compositor blurs what lies behind glass: as niri does unless
/// told otherwise, so that both sessions look the same.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Blur {
    /// How often the picture is halved.
    pub steps: usize,
    pub reach: f32,
    pub saturation: f32,
    pub grain: f32,
}

impl Blur {
    pub const DEFAULT: Blur = Blur {
        steps: 3,
        reach: 3.0,
        saturation: 1.5,
        grain: 0.02,
    };
}

impl Palette {
    /// The colour of the shell's glass: the bar, the Hub, menus and cards.
    /// The two tints of `docs/DESIGN.md`. In the dark it is the windows'
    /// colour ([`crate::WindowBar::ground`]); in the light one step darker
    /// than they are, so that white cards stand out on it.
    pub fn glass_tint(self) -> Color {
        if self.is_light() {
            self.surface_alt
        } else {
            self.surface
        }
    }

    /// The palette text is drawn in on glass: muted text a little closer to
    /// the full text colour ([`GLASS_DIM_LIFT`]). Every shell surface is
    /// glass; GTK and Qt keep the plain palette.
    pub fn on_glass(self) -> Palette {
        Palette {
            text_dim: self.text_dim.lerp(self.text, GLASS_DIM_LIFT),
            ..self
        }
    }
}

/// The tint cover (0..=255) for glass over `backdrop`, with text drawn in
/// `palette` (on the shell's glass: [`Palette::on_glass`]).
pub fn glass_alpha(palette: Palette, backdrop: Backdrop) -> u8 {
    let floor = if palette.is_light() {
        LIGHT_MIN_ALPHA
    } else {
        DARK_MIN_ALPHA
    };
    glass_alpha_from(palette, backdrop, floor)
}

/// [`glass_alpha`] with another design cover than the cards'.
pub fn glass_alpha_from(palette: Palette, backdrop: Backdrop, floor: u8) -> u8 {
    // High contrast: nothing shines through.
    if palette.is_high_contrast() {
        return u8::MAX;
    }
    let Backdrop::Blurred { darkest, brightest } = backdrop else {
        return crate::chrome::SURFACE_ALPHA;
    };
    let readable = (floor..=u8::MAX)
        .find(|&alpha| readable_at(palette, alpha, darkest, brightest))
        .unwrap_or(u8::MAX);
    readable.saturating_add(SAFETY_ALPHA)
}

/// Whether muted text stays readable on every glass tint, resting, hovered
/// and pressed, over both backdrop extremes.
fn readable_at(palette: Palette, alpha: u8, darkest: u8, brightest: u8) -> bool {
    let interaction = Interaction::DEFAULT;
    [palette.background, palette.surface, palette.surface_alt]
        .into_iter()
        .flat_map(|surface| {
            [
                surface,
                interaction.hover(surface),
                interaction.pressed(surface),
            ]
        })
        .all(|tint| {
            [darkest, brightest].into_iter().all(|grey| {
                let behind = composite(tint, Color::rgb(grey, grey, grey), alpha);
                contrast_ratio(palette.text_dim, behind) >= TEXT_CONTRAST
            })
        })
}

/// `fg` at `alpha` over the opaque `bg`.
pub fn composite(fg: Color, bg: Color, alpha: u8) -> Color {
    let a = alpha as f32 / 255.0;
    let blend = |x: u8, y: u8| (x as f32 * a + y as f32 * (1.0 - a)).round() as u8;
    Color::rgb(blend(fg.r, bg.r), blend(fg.g, bg.g), blend(fg.b, bg.b))
}

#[cfg(test)]
mod tests {
    use super::*;

    const GREY: Backdrop = Backdrop::Blurred {
        darkest: 128,
        brightest: 128,
    };

    #[test]
    fn a_backdrop_that_suits_the_mode_gives_the_design_cover() {
        let black = Backdrop::Blurred {
            darkest: 0,
            brightest: 0,
        };
        let white = Backdrop::Blurred {
            darkest: 255,
            brightest: 255,
        };
        assert_eq!(
            glass_alpha(Palette::DARK, black),
            DARK_MIN_ALPHA + SAFETY_ALPHA
        );
        assert_eq!(
            glass_alpha(Palette::LIGHT, white),
            LIGHT_MIN_ALPHA + SAFETY_ALPHA
        );
    }

    #[test]
    fn bright_spots_thicken_dark_glass_and_dark_spots_light_glass() {
        let bright = Backdrop::Blurred {
            darkest: 20,
            brightest: 250,
        };
        assert!(glass_alpha(Palette::DARK, bright) > glass_alpha(Palette::DARK, GREY));
        assert!(glass_alpha(Palette::LIGHT, bright) > glass_alpha(Palette::LIGHT, GREY));
    }

    #[test]
    fn lifted_muted_text_lets_the_glass_thin_out() {
        let bright = Backdrop::Blurred {
            darkest: 12,
            brightest: 242,
        };
        for palette in crate::Look::all().map(crate::Look::palette) {
            assert!(glass_alpha(palette.on_glass(), bright) < glass_alpha(palette, bright));
            assert_ne!(palette.on_glass().text_dim, palette.text);
        }
    }

    #[test]
    fn without_blur_the_tint_is_nearly_opaque() {
        assert_eq!(
            glass_alpha(Palette::DARK, Backdrop::Unblurred),
            crate::chrome::SURFACE_ALPHA
        );
    }
}
