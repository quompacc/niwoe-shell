//! The upper edge of every window: its name at the left, its buttons at
//! the right. One place for all programs, the file dialog and the
//! compositor, so that a button looks the same and lies at the same spot
//! wherever one is. Sizes in logical pixels.

use crate::{Color, Palette, Radius, Spacing};

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowBar {
    pub height: i32,
    /// Square, side by side without a gap, in the middle of the height.
    pub button: i32,
    pub icon: u32,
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
        button: 32,
        icon: 18,
        radius: Radius::DEFAULT.md,
        start: S.md + S.sm,
        end: S.md,
        double_click: 400,
    };

    /// The ground of a window and of its bar. Nothing shines through: what
    /// lies behind would make every page restless.
    pub fn ground(p: Palette) -> Color {
        p.surface
    }
}
