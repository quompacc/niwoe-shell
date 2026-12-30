//! The menu of the right button inside a window, alike in every program.

use crate::{Radius, Spacing, Typography};

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Menu {
    pub width: i32,
    /// One that opens beside another.
    pub beside: i32,
    pub row: i32,
    pub pad: i32,
    pub row_pad: i32,
    /// From the rows to the ends of a line between two groups.
    pub rule: i32,
    pub icon: u32,
    pub text: f32,
    pub small: f32,
    pub radius: i32,
}

impl Menu {
    pub const DEFAULT: Menu = Menu {
        width: 292,
        beside: 232,
        row: 30,
        pad: S.xs,
        row_pad: 10,
        rule: S.sm,
        icon: 16,
        text: Typography::DEFAULT.body_size as f32,
        small: Typography::DEFAULT.caption_size as f32,
        radius: Radius::DEFAULT.md,
    };
}
