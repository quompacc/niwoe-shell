//! Geometry and opacity tokens for the full-width native Control Center.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlCenter {
    pub canvas_min_width: u32,
    pub canvas_min_height: u32,
    pub sidebar_width: i32,
    pub header_height: i32,
    pub outer_pad: i32,
    pub card_gap: i32,
    pub card_pad: i32,
    /// The navigation on the card's left (Round 5 draft): groups with a
    /// caps heading, one row per page.
    pub nav_pad_x: i32,
    pub nav_pad_y: i32,
    pub nav_heading_height: i32,
    pub nav_group_gap: i32,
    pub nav_item_height: i32,
    pub nav_item_min_height: i32,
    pub nav_item_gap: i32,
    pub nav_item_pad: i32,
    pub nav_item_radius: i32,
    pub status_dot_size: i32,
    pub config_footer_height: i32,
    pub config_field_height: i32,
    pub panel_preview_max_width: u32,
    pub panel_module_height: i32,
    pub config_action_width: i32,
    pub config_save_width: i32,
    /// The settings float as a glass card in the work area: at most this
    /// size, and at least this far from its left and right (top and bottom)
    /// edges (Round 5 draft: 1040 x 700 on a 1280 x 800 screen).
    pub card_max_width: i32,
    pub card_max_height: i32,
    pub card_margin_x: i32,
    pub card_margin_y: i32,
    pub content_alpha: u8,
    pub sidebar_alpha: u8,
    pub card_alpha: u8,
}

impl ControlCenter {
    pub const DEFAULT: ControlCenter = ControlCenter {
        canvas_min_width: 1040,
        canvas_min_height: 698,
        sidebar_width: 248,
        header_height: 148,
        outer_pad: 24,
        card_gap: 16,
        card_pad: 20,
        nav_pad_x: 12,
        nav_pad_y: 20,
        nav_heading_height: 24,
        nav_group_gap: 14,
        nav_item_height: 34,
        nav_item_min_height: 26,
        nav_item_gap: 2,
        nav_item_pad: 12,
        nav_item_radius: 10,
        status_dot_size: 9,
        config_footer_height: 76,
        config_field_height: 44,
        panel_preview_max_width: 4096,
        panel_module_height: 50,
        config_action_width: 142,
        config_save_width: 180,
        card_max_width: 1200,
        card_max_height: 820,
        card_margin_x: 120,
        card_margin_y: 24,
        content_alpha: 255,
        sidebar_alpha: 255,
        card_alpha: 224,
    };

    /// The card's place in a work area of `width` x `height`: x, y, w, h,
    /// centred.
    pub fn card_rect(self, width: u32, height: u32) -> (i32, i32, u32, u32) {
        let fit = |size: u32, margin: i32, max: i32| {
            (size as i32 - 2 * margin)
                .clamp(1, max)
                .min(size.max(1) as i32) as u32
        };
        let w = fit(width, self.card_margin_x, self.card_max_width);
        let h = fit(height, self.card_margin_y, self.card_max_height);
        (
            (width.saturating_sub(w) / 2) as i32,
            (height.saturating_sub(h) / 2) as i32,
            w,
            h,
        )
    }

    /// One content coordinate space shared by painting and pointer mapping.
    pub fn canvas_size(self, width: u32, height: u32) -> (u32, u32) {
        (
            width.max(self.canvas_min_width),
            height.max(self.canvas_min_height),
        )
    }
}

impl Default for ControlCenter {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::ControlCenter;

    #[test]
    fn the_card_matches_the_draft_and_stays_on_screen() {
        let c = ControlCenter::DEFAULT;
        // 1280 x 800 with the 54 px bar reservation: the draft's 1040 wide.
        assert_eq!(c.card_rect(1280, 746), (120, 24, 1040, 698));
        // Full HD: the card stops growing.
        assert_eq!(c.card_rect(1920, 1026), (360, 103, 1200, 820));
        // A tiny output still gets a card inside it.
        let (x, y, w, h) = c.card_rect(200, 40);
        assert!(x >= 0 && y >= 0 && w <= 200 && h <= 40 && w > 0 && h > 0);
    }
}
