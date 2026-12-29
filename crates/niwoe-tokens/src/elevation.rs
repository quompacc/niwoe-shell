//! Elevation tokens: the soft drop shadow under the shell's glass.
//!
//! Two levels, from the approved drafts (`docs/DESIGN.md`, rounds 2 to 5):
//! the bar's islands float a little, cards (Hub, popups, settings, the lock
//! screen's card) float higher. The dark mode needs a dark, strong shadow to
//! lift glass off a dark wallpaper; on the light glass the same shadow would
//! look dirty, so it is much fainter there.
//!
//! The values are those of a CSS `box-shadow: 0 <offset_y> <blur> rgba(…)`:
//! the shell's shadow fades over ±`blur` around the shifted edge, as CSS
//! does. Only the part outside the glass is painted.
//!
//! Windows get a third level, [`Elevation::WINDOW`], which niri draws (the
//! shell writes it to niri's `generated/appearance.kdl`). It sits between
//! island and card: tiled windows are only 16 px apart, a card-sized shadow
//! would smear over the neighbour.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Elevation {
    /// Fade distance around the edge, in logical pixels.
    pub blur: f32,
    /// Vertical drop, in logical pixels.
    pub offset_y: i32,
    /// Opacity at full strength in the dark mode (0.0..1.0).
    pub alpha_dark: f32,
    /// Opacity at full strength in the light mode.
    pub alpha_light: f32,
}

impl Elevation {
    /// The floating islands of the bar: `0 8px 24px`, 18 % dark, 12 % light.
    pub const ISLAND: Elevation = Elevation {
        blur: 24.0,
        offset_y: 8,
        alpha_dark: 0.18,
        alpha_light: 0.12,
    };

    /// Cards: Hub, popups, settings, the lock screen's card: `0 24px 60px`,
    /// 55 % dark, 18 % light.
    pub const CARD: Elevation = Elevation {
        blur: 60.0,
        offset_y: 24,
        alpha_dark: 0.55,
        alpha_light: 0.18,
    };

    /// Normal windows, drawn by niri: `0 10px 30px`, 45 % dark, 16 % light.
    pub const WINDOW: Elevation = Elevation {
        blur: 30.0,
        offset_y: 10,
        alpha_dark: 0.45,
        alpha_light: 0.16,
    };

    /// An inactive window's shadow, as a share of the active one's opacity.
    pub const WINDOW_INACTIVE: f32 = 0.6;

    /// The fine edge of a floating window (niri `border`, 1 px), like the
    /// outline of the shell's cards. In the dark mode a light rim (the
    /// cards' highlight colour, `Interaction::neutral_hover`) at this
    /// opacity: a shadow does not show on a dark window below.
    // guard:allow: canonical window edge opacity, defined here once.
    pub const EDGE_ALPHA_DARK: u8 = 40;
    /// In the light mode the palette's border colour at this opacity.
    // guard:allow: canonical window edge opacity, defined here once.
    pub const EDGE_ALPHA_LIGHT: u8 = 0xff;
    /// Width of that edge, in logical pixels. The focus ring of a floating
    /// window shrinks by the same amount, so ring and edge together are as
    /// wide as the ring of a tiled window.
    pub const EDGE_WIDTH: i32 = 1;
    /// niri's focus ring around the active window (DESIGN.md, "Kontrast
    /// und Fokus": 2 px), as written in `system/niri/config.kdl`.
    pub const WINDOW_RING_WIDTH: i32 = 2;

    /// The opacity for the mode.
    pub const fn alpha(self, light: bool) -> f32 {
        if light {
            self.alpha_light
        } else {
            self.alpha_dark
        }
    }

    /// The fine grain in the shadow, from its lightest to its darkest speck
    /// as a share of opacity. On a dark ground a colour has only a few steps
    /// left between shadow and no shadow, and each showed as a ring round
    /// the element; the grain breaks them up. A light ground has steps
    /// enough and would show the grain itself.
    pub const fn grain(light: bool) -> f32 {
        if light {
            0.006
        } else {
            0.04
        }
    }

    /// Space the shadow needs below the element (the largest side).
    pub const fn outer_extent(self) -> i32 {
        self.blur as i32 + self.offset_y.abs()
    }

    /// Space the shadow needs above the element: the drop pulls it down.
    pub const fn extent_above(self) -> i32 {
        let above = self.blur as i32 - self.offset_y;
        if above > 0 {
            above
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_float_between_islands_and_cards() {
        let (i, w, c) = (Elevation::ISLAND, Elevation::WINDOW, Elevation::CARD);
        assert!(i.blur < w.blur && w.blur < c.blur);
        assert!(i.offset_y < w.offset_y && w.offset_y < c.offset_y);
        const { assert!(Elevation::WINDOW_INACTIVE < 1.0) };
    }

    #[test]
    fn cards_float_above_islands() {
        const { assert!(Elevation::CARD.blur > Elevation::ISLAND.blur) };
        const { assert!(Elevation::CARD.offset_y > Elevation::ISLAND.offset_y) };
    }

    #[test]
    fn the_light_shadow_is_fainter() {
        for level in [Elevation::ISLAND, Elevation::WINDOW, Elevation::CARD] {
            assert!(level.alpha(true) < level.alpha(false));
        }
    }

    #[test]
    fn the_grain_is_one_step_of_the_ground_and_never_more_than_the_shadow() {
        // A dark window, a light one: their colours are about this bright.
        assert!(Elevation::grain(false) * 30.0 >= 1.0);
        assert!(Elevation::grain(true) * 230.0 >= 1.0);
        for light in [false, true] {
            assert!(Elevation::grain(light) < Elevation::ISLAND.alpha(light));
        }
    }

    #[test]
    fn extents_follow_the_drop() {
        assert_eq!(Elevation::CARD.outer_extent(), 84);
        assert_eq!(Elevation::CARD.extent_above(), 36);
        assert_eq!(Elevation::ISLAND.outer_extent(), 32);
    }
}
