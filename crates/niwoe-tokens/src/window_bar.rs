//! The upper edge of every window: its name at the left, its buttons at
//! the right. One place for all programs, the file dialog and the
//! compositor, so that a button looks the same and lies at the same spot
//! wherever one is. Sizes in logical pixels.

use crate::{Color, FileDialog, Palette, Radius, Spacing};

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

    /// The ground of a window, of its bar, and of a bar laid over another
    /// program: one glass, so that no bar stands out. `on_glass` as in
    /// [`FileDialog::cover`].
    pub fn ground(on_glass: Palette, blurred: bool) -> Color {
        Color {
            a: FileDialog::cover(on_glass, blurred),
            ..on_glass.surface
        }
    }

    /// The same ground where nothing shines through: behind pictures,
    /// films and pages.
    pub fn solid(on_glass: Palette) -> Color {
        on_glass.surface
    }
}
