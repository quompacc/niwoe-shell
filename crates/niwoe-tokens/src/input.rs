//! What is typed into and what it is sent off with: fields, passwords,
//! buttons with a word. The same in every program.

use crate::{Radius, Typography};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Input {
    pub text: f32,
    /// A field that stands alone, and one in a row of others.
    pub field: i32,
    pub small_field: i32,
    /// A field to search with: a pill, as high as a button.
    pub search: i32,
    pub radius: i32,
    /// Of a field for many lines.
    pub area_radius: i32,
    /// Between a field's edge and its text.
    pub pad: i32,
    /// The sign in a field to search with.
    pub icon: u32,
    /// From the top of a field's name to the field.
    pub caption: i32,
    /// The dots of a password.
    pub dot: f32,
    pub button: i32,
    pub button_pad: i32,
}

impl Input {
    pub const DEFAULT: Input = Input {
        text: Typography::DEFAULT.body_size as f32,
        field: 40,
        small_field: 32,
        search: crate::Controls::BUTTON,
        radius: Radius::DEFAULT.md,
        area_radius: Radius::DEFAULT.lg,
        pad: 10,
        icon: 16,
        caption: 22,
        dot: 8.0,
        button: crate::Controls::BUTTON,
        button_pad: 18,
    };
}
