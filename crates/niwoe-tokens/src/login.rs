//! Boot and login (approved draft "NIWOE Boot und Login", 20.12.2026).
//!
//! The boot picture is always dark: the base colour of the dark mode, the
//! wordmark NIWOE (`Brand::WORDMARK`) in the middle and a thin running bar in the accent below
//! it. The login's first picture is exactly that picture without the bar
//! (Plymouth keeps its last frame with `--retain-splash`); then the
//! blurred wallpaper fades in, the wordmark moves up and shrinks, and the
//! clock, the card and the footer fade in. Everything else on the login
//! uses the lock screen's measures (`LockScreen`).

use crate::{BrandColors, Color, Palette};

/// The boot splash. A generator for the Plymouth theme reads these too.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Boot {
    /// The height of the wordmark's ink (`Brand::WORDMARK`).
    pub wordmark_height: f32,
    /// From the wordmark's lower edge down to the bar.
    pub bar_gap: i32,
    /// The bar's track and the piece that runs along it.
    pub bar_width: i32,
    pub bar_height: i32,
    pub bar_piece: i32,
    /// The track: the text colour at this cover.
    pub bar_track_alpha: u8,
    /// One run of the piece from left to right, in milliseconds.
    pub bar_period_ms: u32,
}

impl Boot {
    pub const DEFAULT: Boot = Boot {
        wordmark_height: 40.0,
        bar_gap: 28,
        bar_width: 160,
        bar_height: 4,
        bar_piece: 48,
        bar_track_alpha: 31,
        bar_period_ms: 1400,
    };

    /// Always the dark mode: Plymouth does not know the user's mode, and a
    /// light boot would flash after the black firmware.
    pub const PALETTE: Palette = Palette::DARK;

    pub const fn background(self) -> Color {
        Self::PALETTE.background
    }

    /// The wordmark's colours on the dark base.
    pub const fn wordmark_colors(self) -> BrandColors {
        BrandColors::DARK
    }

    pub const fn bar_color(self) -> Color {
        Self::PALETTE.accent
    }
}

/// A cubic Bézier timing curve, as CSS `cubic-bezier(x1, y1, x2, y2)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Easing {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl Easing {
    /// Fast start, long soft landing.
    pub const DECELERATE: Easing = Easing {
        x1: 0.2,
        y1: 0.0,
        x2: 0.0,
        y2: 1.0,
    };

    /// Progress of the curve at time `t` (both 0 to 1).
    pub fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        if t == 0.0 || t == 1.0 {
            return t;
        }
        let bezier = |a: f32, b: f32, s: f32| {
            let u = 1.0 - s;
            3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
        };
        // Find s with x(s) = t by bisection (x is monotonic for x1, x2 in
        // 0..=1); 24 halvings are far below a pixel.
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..24 {
            let mid = (lo + hi) / 2.0;
            if bezier(self.x1, self.x2, mid) < t {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        bezier(self.y1, self.y2, (lo + hi) / 2.0)
    }
}

/// What the login adds to the lock screen's measures.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Login {
    /// The small wordmark at the top: the height of its ink, its upper
    /// edge this far from the screen's top edge.
    pub wordmark_height: f32,
    pub wordmark_top: i32,
    /// The one transition from the boot picture to the login.
    pub transition_ms: u32,
    pub easing: Easing,
    /// Clock, card and footer start to fade in at this share of the
    /// transition, after the wallpaper.
    pub content_from: f32,
    /// The round button in the user row that switches to the next user.
    pub switch_size: i32,
    pub switch_icon_size: u32,
    /// Between the two footer pills "Neustart" and "Ausschalten".
    pub footer_gap: i32,
}

impl Login {
    pub const DEFAULT: Login = Login {
        wordmark_height: 18.0,
        wordmark_top: 44,
        transition_ms: 700,
        easing: Easing::DECELERATE,
        content_from: 0.3,
        switch_size: 32,
        switch_icon_size: 18,
        footer_gap: 8,
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{contrast_ratio, LockScreen};

    #[test]
    fn the_curve_runs_from_zero_to_one_and_never_back() {
        let e = Login::DEFAULT.easing;
        assert_eq!(e.at(0.0), 0.0);
        assert_eq!(e.at(1.0), 1.0);
        let mut last = 0.0;
        for i in 1..=100 {
            let v = e.at(i as f32 / 100.0);
            assert!(v >= last - 1e-4, "monotonic at {i}");
            last = v;
        }
        // Decelerating: more than half the way in the first half.
        assert!(e.at(0.5) > 0.7);
    }

    #[test]
    fn the_boot_picture_is_readable() {
        let boot = Boot::DEFAULT;
        let mark = boot.wordmark_colors();
        assert!(contrast_ratio(mark.ink, boot.background()) >= 4.5);
        assert!(contrast_ratio(mark.ring, boot.background()) >= 3.0);
        assert!(contrast_ratio(mark.top, boot.background()) >= 3.0);
        assert!(contrast_ratio(boot.bar_color(), boot.background()) >= 3.0);
        assert!(boot.bar_piece < boot.bar_width);
    }

    #[test]
    fn the_small_wordmark_stays_above_the_clock() {
        // The lock screen's stack (`niwoe_scene::Layout`) on the smallest
        // supported screens: the wordmark must end above the clock.
        let lock = LockScreen::DEFAULT;
        let login = Login::DEFAULT;
        let stack = lock.clock_size as i32
            + lock.clock_gap
            + lock.date_size as i32
            + lock.card_gap
            + lock.card_height();
        for height in [720, 768] {
            let free = (height - stack) as f32;
            let clock_top = (free * lock.top_share).round() as i32;
            let wordmark_bottom = login.wordmark_top + login.wordmark_height.ceil() as i32;
            assert!(
                wordmark_bottom < clock_top,
                "{height}: {wordmark_bottom} ≥ {clock_top}"
            );
            assert!(stack + lock.footer_bottom + lock.pill_height < height);
        }
    }

    #[test]
    fn the_switch_button_fits_in_the_user_row() {
        let login = Login::DEFAULT;
        assert!(login.switch_size <= LockScreen::DEFAULT.avatar_size);
        assert!(login.switch_icon_size as i32 <= login.switch_size);
        assert!(Boot::DEFAULT.wordmark_height > login.wordmark_height);
    }
}
