//! The upper edge of every window: its name at the left, its buttons at
//! the right. One place for all programs, the file dialog and the
//! compositor, so that a button looks the same and lies at the same spot
//! wherever one is. Sizes in logical pixels.

use crate::{Color, FileDialog, Interaction, Palette, Spacing};

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowBar {
    pub height: i32,
    /// The place of one, side by side without a gap, in the middle of the
    /// height: all of it is hit.
    pub button: i32,
    /// The round button seen there.
    pub disc: i32,
    pub icon: u32,
    /// Of the other buttons and the field beside them: round ends.
    pub radius: i32,
    /// Before the name, and after the last button.
    pub start: i32,
    pub end: i32,
    /// Two presses on the bar within so many milliseconds are one double
    /// click: the window fills the screen, or goes back.
    pub double_click: u64,
}

impl WindowBar {
    pub const DEFAULT: WindowBar = WindowBar {
        height: 52,
        button: 34,
        disc: 26,
        icon: 16,
        radius: 17,
        start: S.md + S.sm,
        end: S.md,
        double_click: 400,
    };

    /// The fill of a window's round button, seen at rest as well.
    pub fn disc_fill(p: Palette, hover: bool, pressed: bool) -> Color {
        let rest = FileDialog::selected(p);
        let more = match (hover, pressed) {
            (_, true) => 2 * Interaction::GLASS_PRESSED_ALPHA,
            (true, _) => Interaction::GLASS_PRESSED_ALPHA,
            _ => 0,
        };
        rest.with_alpha(rest.a.saturating_add(more))
    }

    /// The ground of a window and of its bar. Nothing shines through: what
    /// lies behind would make every page restless.
    pub fn ground(p: Palette) -> Color {
        p.surface
    }
}
