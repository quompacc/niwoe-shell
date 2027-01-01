//! Mail (`niwoe-mail`). Sizes in logical pixels; fields and buttons are
//! [`crate::Input`], colours the palette's and [`crate::FileDialog`]'s fills
//! on glass.

use crate::{Radius, Side, Spacing, Typography, WindowBar};

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mail {
    /// The size it asks for and the smallest it works at.
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub min_height: i32,
    /// The strip with mail, calendar and contacts, a button in it, its sign.
    pub rail: i32,
    pub rail_button: i32,
    pub rail_icon: u32,
    /// Where the column beside the strip ends.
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
    /// The list of mails, one in it with the dot of an unread one, and the
    /// least room beside it for the open mail: else only one of them shows.
    pub list: i32,
    pub mail: i32,
    pub dot: i32,
    pub read_min: i32,
    /// A contact in the list, the ground of its initials, and of those on
    /// the open card.
    pub contact: i32,
    pub initials: i32,
    pub initials_open: i32,
    /// The widest lines of a mail, and the room between them.
    pub page_max: i32,
    pub line_gap: i32,
    pub card_radius: i32,
    pub card_pad: i32,
    /// A line of an open contact: over and under it, and what it is.
    pub card_line: i32,
    pub label: i32,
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
        min_width: 700,
        min_height: 560,
        rail: 56,
        rail_button: 40,
        rail_icon: 20,
        side: 56 + Side::DEFAULT.width,
        side_pad: Side::DEFAULT.pad,
        row: Side::DEFAULT.row,
        row_pad: Side::DEFAULT.row_pad,
        head: WindowBar::DEFAULT.height,
        icon: Side::DEFAULT.icon,
        radius: Radius::DEFAULT.md,
        text: Typography::DEFAULT.body_size as f32,
        small: Typography::DEFAULT.caption_size as f32,
        title: Typography::DEFAULT.display_size as f32,
        pad: 20,
        gap: 18,
        gap_small: 8,
        card: 520,
        list: 360,
        mail: 76,
        dot: 8,
        read_min: 400,
        contact: 56,
        initials: 36,
        initials_open: 80,
        page_max: 760,
        line_gap: 4,
        card_radius: Radius::DEFAULT.lg,
        card_pad: S.lg,
        card_line: 11,
        label: 150,
        server: 52,
        port: 76,
        security: 116,
    };
}
