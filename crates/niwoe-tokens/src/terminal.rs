//! The terminal (kitty) as glass, the same material as the shell's cards.
//!
//! The active terminal window is painted like the Hub: the cards' glass
//! tint at the cards' cover ([`crate::glass_alpha`] over the measured
//! wallpaper), with niri's blur behind it (window rule, default xray, the
//! same global blur as for the shell's layers). The text stays opaque.
//!
//! niri 26.04 sets the blur strength only globally, so an inactive terminal
//! looks more like glass by letting more of the blurred wallpaper through:
//! niri's `opacity` window rule ([`TerminalGlass::inactive`]) thins the
//! whole window. kitty cannot cover an unfocused window differently on its
//! own, so the text fades with it; the factor is chosen so that normal text
//! keeps 4.5:1 over the default wallpaper of each mode.
//!
//! guard:allow-file: canonical terminal glass values in niwoe-tokens.

use crate::{contrast_ratio, Backdrop, Color, Palette};

/// How an inactive terminal window thins in one mode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalGlass {
    /// niri's `opacity` of an inactive terminal window: its share of the
    /// active window's cover, text included.
    pub inactive: f32,
}

/// Steps through the grey levels of the blurred wallpaper.
const GREY_STEP: usize = 5;

impl TerminalGlass {
    /// Dark mode: an inactive window keeps 72 % of the active cover.
    pub const DARK: TerminalGlass = TerminalGlass { inactive: 0.72 };
    /// Light mode: 66 %; dark text fades faster over a bright picture.
    pub const LIGHT: TerminalGlass = TerminalGlass { inactive: 0.66 };

    /// High contrast: an inactive window stays as it is.
    pub const CLOSED: TerminalGlass = TerminalGlass { inactive: 1.0 };

    pub fn of(palette: &Palette) -> TerminalGlass {
        if palette.is_high_contrast() {
            Self::CLOSED
        } else if palette.is_light() {
            Self::LIGHT
        } else {
            Self::DARK
        }
    }

    /// The lowest contrast of `text` on the terminal glass (`tint` at
    /// `cover`) over every grey level of `backdrop`: (active, inactive).
    /// Without blur anything may lie behind, so every grey counts.
    pub fn contrast(self, text: Color, tint: Color, cover: f32, backdrop: Backdrop) -> (f32, f32) {
        let (low, high) = match backdrop {
            Backdrop::Blurred { darkest, brightest } => (darkest, brightest),
            Backdrop::Unblurred => (0, u8::MAX),
        };
        let mut worst = (f32::MAX, f32::MAX);
        for level in (low..=high).step_by(GREY_STEP).chain([high]) {
            let grey = Color::rgb(level, level, level);
            let active = contrast_ratio(text, grey.lerp(tint, cover));
            let inactive = contrast_ratio(
                grey.lerp(text, self.inactive),
                grey.lerp(tint, cover * self.inactive),
            );
            worst = (worst.0.min(active), worst.1.min(inactive));
        }
        worst
    }
}

#[cfg(test)]
mod tests {
    use super::TerminalGlass;
    use crate::{glass_alpha, Backdrop, Palette};

    #[test]
    fn the_inactive_window_is_thinner_glass() {
        for glass in [TerminalGlass::DARK, TerminalGlass::LIGHT] {
            assert!(glass.inactive > 0.5 && glass.inactive < 0.8);
        }
        assert_eq!(TerminalGlass::of(&Palette::LIGHT), TerminalGlass::LIGHT);
        for p in [Palette::DARK_CONTRAST, Palette::LIGHT_CONTRAST] {
            assert_eq!(TerminalGlass::of(&p), TerminalGlass::CLOSED);
        }
    }

    #[test]
    fn text_reads_on_a_floating_terminal_over_any_window() {
        // Floating, the glass blurs other windows, which may be black or
        // white; it keeps the cards' cover, at least the design minimum.
        for p in [Palette::DARK, Palette::LIGHT] {
            let floor = if p.is_light() {
                crate::glass::LIGHT_MIN_ALPHA
            } else {
                crate::glass::DARK_MIN_ALPHA
            };
            let cover = f32::from(floor) / 255.0;
            let (active, _) =
                TerminalGlass::of(&p).contrast(p.text, p.surface_alt, cover, Backdrop::Unblurred);
            assert!(active >= 4.5, "{active}");
        }
    }

    #[test]
    fn text_on_the_cards_glass_reads_active_and_stays_legible_inactive() {
        let levels: Vec<u8> = (0..=255).step_by(15).collect();
        for p in [Palette::DARK, Palette::LIGHT] {
            let glass = TerminalGlass::of(&p);
            for &darkest in &levels {
                for &brightest in levels.iter().filter(|&&b| b >= darkest) {
                    let backdrop = Backdrop::Blurred { darkest, brightest };
                    let cover = f32::from(glass_alpha(p, backdrop)) / 255.0;
                    let (active, inactive) = glass.contrast(p.text, p.surface_alt, cover, backdrop);
                    assert!(active >= 4.5, "{darkest}..{brightest}: {active}");
                    assert!(inactive >= 3.0, "{darkest}..{brightest}: {inactive}");
                }
            }
        }
    }
}
