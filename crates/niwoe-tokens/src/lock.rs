//! Geometry and opacity tokens for the lock screen: the blurred wallpaper,
//! a large clock and a glass card with the password pill (approved draft,
//! round 5). Card, tiles and fills follow the Hub.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LockScreen {
    /// Blur of the wallpaper behind everything (like CSS `blur()`), in
    /// logical pixels, and the veil of the mode's background over it.
    pub blur_radius: u32,
    pub veil_alpha: u8,
    pub clock_size: f32,
    /// The clock's face: Inter Light (weight 300 in the draft), found
    /// through fontconfig; without it the UI face draws the clock.
    pub clock_family: &'static str,
    /// The clock's letter spacing in em (draft: -0.02em). Its digits all
    /// take the width of the widest one (draft: tabular numbers).
    pub clock_tracking: f32,
    pub date_size: f32,
    /// Between clock and date, and from the date down to the card.
    pub clock_gap: i32,
    pub card_gap: i32,
    /// The free height above the clock, as a share of all free height:
    /// a little above the middle.
    pub top_share: f32,
    pub card_width: i32,
    pub card_padding: i32,
    /// Between the user row, the field and the line below it.
    pub card_row_gap: i32,
    pub field_line_gap: i32,
    pub avatar_size: i32,
    pub avatar_gap: i32,
    pub initial_size: f32,
    pub name_size: f32,
    pub line_size: f32,
    pub name_line_gap: i32,
    /// The password pill and the round unlock button inside it.
    pub field_height: i32,
    pub field_padding: i32,
    pub field_icon_size: u32,
    pub field_icon_gap: i32,
    pub field_text_size: f32,
    pub button_size: i32,
    pub button_inset: i32,
    pub button_icon_size: u32,
    pub line_icon_size: u32,
    pub line_icon_gap: i32,
    /// Masked characters: dot size and spacing.
    pub dot_size: f32,
    pub dot_gap: f32,
    /// Most dots shown; a longer password does not widen the pill.
    pub dot_max: usize,
    /// Focus ring around the pill while it waits for input.
    pub ring_width: f32,
    pub ring_offset: f32,
    /// Footer pills along the bottom edge.
    pub footer_margin: i32,
    pub footer_bottom: i32,
    pub pill_height: i32,
    pub pill_padding: i32,
    /// The pill's fill: the text colour at this cover (Hub: `fill_alpha`).
    pub fill_alpha: u8,
    /// The avatar's accent cushion (Hub: `accent_alpha`).
    pub accent_alpha: u8,
    /// The smallest screen the picture fits on: larger text stops there.
    pub canvas_min_width: u32,
    pub canvas_min_height: u32,
}

impl LockScreen {
    pub const DEFAULT: LockScreen = LockScreen {
        blur_radius: 28,
        // 45 % of the background colour over the blurred picture.
        veil_alpha: 115,
        clock_size: 112.0,
        clock_family: "Inter:weight=light",
        clock_tracking: -0.02,
        date_size: 20.0,
        clock_gap: 6,
        card_gap: 96,
        top_share: 0.4,
        card_width: 420,
        card_padding: 28,
        card_row_gap: 18,
        field_line_gap: 10,
        avatar_size: 48,
        avatar_gap: 14,
        initial_size: 20.0,
        name_size: 16.0,
        line_size: 13.0,
        name_line_gap: 2,
        field_height: 48,
        field_padding: 16,
        field_icon_size: 20,
        field_icon_gap: 12,
        field_text_size: 16.0,
        button_size: 36,
        button_inset: 6,
        button_icon_size: 18,
        line_icon_size: 16,
        line_icon_gap: 8,
        dot_size: 8.0,
        dot_gap: 6.0,
        dot_max: 24,
        ring_width: 2.0,
        ring_offset: 2.0,
        footer_margin: 24,
        footer_bottom: 22,
        pill_height: 36,
        pill_padding: 14,
        fill_alpha: 15,
        accent_alpha: 51,
        canvas_min_width: 1024,
        canvas_min_height: 600,
    };

    /// Height of the card's content: user row, field, one line below.
    pub const fn card_height(self) -> i32 {
        2 * self.card_padding
            + self.avatar_size
            + self.card_row_gap
            + self.field_height
            + self.field_line_gap
            + self.line_size as i32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_unlock_button_fits_in_the_pill() {
        let lock = LockScreen::DEFAULT;
        assert!(lock.button_size + 2 * lock.button_inset <= lock.field_height);
        assert!(lock.avatar_size <= lock.card_width / 4);
    }

    #[test]
    fn the_whole_stack_fits_a_small_screen() {
        // Clock, date, gap, card on a 1280×720 screen with room for the
        // footer.
        let lock = LockScreen::DEFAULT;
        let stack = lock.clock_size as i32
            + lock.clock_gap
            + lock.date_size as i32
            + lock.card_gap
            + lock.card_height();
        assert!(stack + lock.footer_bottom + lock.pill_height < 720);
    }
}
