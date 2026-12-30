//! Mail (`niwoe-mail`). Sizes in logical pixels; fields and buttons are
//! [`crate::Input`], colours the palette's and [`crate::FileDialog`]'s fills
//! on glass.

use crate::{Radius, Spacing, Typography, WindowBar};

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mail {
    /// The size it asks for and the smallest it works at.
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub min_height: i32,
    /// The column with the accounts.
    pub side: i32,
    pub side_pad: i32,
    pub row: i32,
    pub row_pad: i32,
    pub head: i32,
    pub icon: u32,
    pub radius: i32,
    pub text: f32,
    pub small: f32,
    pub title: f32,
    pub pad: i32,
    /// Between the parts of a card, and between parts that belong together.
    pub gap: i32,
    pub gap_small: i32,
    /// The card an account is set up on.
    pub card: i32,
    pub card_radius: i32,
    pub card_pad: i32,
    /// A server that is shown, not written.
    pub server: i32,
    /// The room of the port and of the encryption.
    pub port: i32,
    pub security: i32,
}

impl Mail {
    pub const DEFAULT: Mail = Mail {
        width: 1320,
        height: 760,
        min_width: 644,
        min_height: 560,
        side: 264,
        side_pad: S.sm,
        row: 32,
        row_pad: 10,
        head: WindowBar::DEFAULT.height,
        icon: 16,
        radius: Radius::DEFAULT.md,
        text: Typography::DEFAULT.body_size as f32,
        small: Typography::DEFAULT.caption_size as f32,
        title: Typography::DEFAULT.display_size as f32,
        pad: 20,
        gap: 18,
        gap_small: 8,
        card: 520,
        card_radius: Radius::DEFAULT.lg,
        card_pad: S.lg,
        server: 52,
        port: 76,
        security: 116,
    };
}
