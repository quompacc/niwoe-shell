//! The column at the left of a window and what scrolls, alike in every
//! program.

use crate::{Radius, Spacing};

const S: Spacing = Spacing::DEFAULT;

/// A row of the left column.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Side {
    pub width: i32,
    pub pad: i32,
    pub row: i32,
    pub row_pad: i32,
    pub indent: i32,
    pub icon: u32,
    pub radius: i32,
}

impl Side {
    pub const DEFAULT: Side = Side {
        width: 264,
        pad: S.sm,
        row: 32,
        row_pad: 10,
        indent: S.xl,
        icon: 16,
        radius: Radius::DEFAULT.md,
    };
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Scrolling {
    pub bar: i32,
    pub bar_min: i32,
    /// One step of the wheel.
    pub wheel: f64,
}

impl Scrolling {
    pub const DEFAULT: Scrolling = Scrolling {
        bar: 6,
        bar_min: 32,
        wheel: 60.0,
    };
}
