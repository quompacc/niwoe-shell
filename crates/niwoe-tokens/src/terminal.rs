//! The terminal (kitty) as glass, like the shell's surfaces.
//!
//! niri blurs behind kitty (window rule `background-effect { blur true }`,
//! with niri's default xray the backdrop is the wallpaper). kitty paints its
//! background at [`TerminalGlass::cover`]; the text stays opaque. niri's
//! blur strength is one global setting, so the inactive window looks more
//! like glass by letting more of the blurred wallpaper through: niri's
//! `opacity` window rule ([`TerminalGlass::inactive`]) thins the whole
//! window, text included. The light glass needs more cover than the dark
//! one (DESIGN.md, "Material").
//!
//! The terminal cannot follow the wallpaper the way the shell's glass does,
//! so its text colours are kept readable over any grey level behind it
//! ([`TerminalGlass::reads`]).
//!
//! guard:allow-file: canonical terminal glass values in niwoe-tokens.

use crate::{contrast_ratio, Color};

/// Cover of the terminal's background in one mode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerminalGlass {
    /// kitty's `background_opacity` (0..=1) of the active window.
    pub cover: f32,
    /// niri's `opacity` of an inactive terminal window, on top of `cover`.
    pub inactive: f32,
}

/// Grey levels of the blurred wallpaper the text colours are checked
/// against, from black to white.
const GREY_STEP: usize = 15;

impl TerminalGlass {
    /// Dark mode: the dark tint keeps its contrast with less cover.
    pub const DARK: TerminalGlass = TerminalGlass {
        cover: 0.88,
        inactive: 0.85,
    };
    /// Light mode: more cover, a light tint over a dark wallpaper loses
    /// contrast quickly.
    pub const LIGHT: TerminalGlass = TerminalGlass {
        cover: 0.92,
        inactive: 0.90,
    };

    pub const fn of(light: bool) -> TerminalGlass {
        if light {
            Self::LIGHT
        } else {
            Self::DARK
        }
    }

    /// Whether `text` keeps `ratio` on the terminal background `bg`, active
    /// and inactive, over every grey level of the wallpaper behind it.
    pub fn reads(self, text: Color, bg: Color, ratio: f32) -> bool {
        (0..=255usize).step_by(GREY_STEP).chain([255]).all(|level| {
            let grey = Color::rgb(level as u8, level as u8, level as u8);
            let active = contrast_ratio(text, grey.lerp(bg, self.cover));
            let thin = self.cover * self.inactive;
            let inactive = contrast_ratio(grey.lerp(text, self.inactive), grey.lerp(bg, thin));
            active >= ratio && inactive >= ratio
        })
    }
}

#[cfg(test)]
mod tests {
    use super::TerminalGlass;
    use crate::Palette;

    #[test]
    fn light_glass_covers_more_and_the_inactive_window_is_thinner() {
        let (dark, light) = (TerminalGlass::DARK, TerminalGlass::LIGHT);
        assert!(light.cover > dark.cover);
        assert!(light.inactive > dark.inactive);
        for glass in [dark, light] {
            assert!(glass.cover < 1.0 && glass.inactive < 1.0);
        }
        assert_eq!(TerminalGlass::of(true), light);
    }

    #[test]
    fn the_text_colour_reads_on_terminal_glass_in_both_modes() {
        for p in [Palette::DARK, Palette::LIGHT] {
            let glass = TerminalGlass::of(p.is_light());
            assert!(glass.reads(p.text, p.background, 4.5));
            // Over a black and a white wallpaper the text would not read on
            // a bare tint: the check does look at the wallpaper.
            let bare = TerminalGlass {
                cover: 0.2,
                inactive: 1.0,
            };
            assert!(!bare.reads(p.text, p.background, 4.5));
        }
    }
}
