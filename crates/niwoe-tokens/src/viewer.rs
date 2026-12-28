//! The preview's window for pictures: the picture is the window. The bar
//! ([`crate::Preview`]) lies on it only while the pointer moves. Sizes in
//! logical pixels.
// guard:allow-file: canonical viewer tokens; the grounds behind a picture are defined here.

use crate::{Color, Radius, Spacing, Typography, WindowBar};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewer {
    /// A picture opens at its own size, but no larger than this share of
    /// the screen, and no smaller than the controls need.
    pub screen_share: f64,
    pub min_width: i32,
    pub min_height: i32,
    /// A drawing without pixels of its own opens with this longer side.
    pub vector_side: i32,
    /// The window while there is only a message to show.
    pub note_width: i32,
    pub note_height: i32,
    pub note_size: f32,
    pub note_icon: u32,
    pub note_gap: i32,
    /// How near to an edge or corner a drag resizes.
    pub edge: i32,
    pub corner: i32,
    /// The pointer moves this far before a press becomes a drag.
    pub drag_threshold: f64,
    /// The player's bar: distance from the window's edge, height, room
    /// inside, buttons, corners, text.
    pub margin: i32,
    pub bar_height: i32,
    pub bar_pad: i32,
    pub button: i32,
    pub icon: u32,
    pub radius: i32,
    pub button_radius: i32,
    pub label_size: f32,
    /// Controls go this long after the pointer rested, in milliseconds.
    pub hide_after: u64,
    /// One step of the wheel or of + and −; the largest zoom (screen pixels
    /// for one of the picture).
    pub zoom_step: f64,
    pub zoom_max: f64,
}

impl Viewer {
    pub const DEFAULT: Viewer = Viewer {
        screen_share: 0.82,
        min_width: 400,
        min_height: 240,
        vector_side: 640,
        note_width: 520,
        note_height: 300,
        note_size: Typography::DEFAULT.body_size as f32,
        note_icon: 32,
        note_gap: Spacing::DEFAULT.md,
        edge: 8,
        corner: 24,
        drag_threshold: 4.0,
        margin: Spacing::DEFAULT.md,
        bar_height: 40,
        bar_pad: Spacing::DEFAULT.xs,
        button: WindowBar::DEFAULT.button,
        icon: WindowBar::DEFAULT.icon,
        radius: Radius::DEFAULT.lg,
        button_radius: Radius::DEFAULT.md,
        label_size: 12.0,
        hide_after: 1800,
        zoom_step: 1.2,
        zoom_max: 16.0,
    };

    /// Behind a picture that does not fill the window: black in fullscreen.
    pub const STAGE: Color = Color::rgb(0, 0, 0);
    /// Behind a picture with see-through parts: a grey that tells black
    /// drawings and white ones apart from it.
    pub const SEE_THROUGH: Color = Color::rgb(0x80, 0x86, 0x90);
}
