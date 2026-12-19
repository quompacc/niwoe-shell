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
    /// Room between the rows and the divider on the navigation's right.
    pub nav_divider_gap: i32,
    pub status_dot_size: i32,
    pub config_footer_height: i32,
    pub config_field_height: i32,
    pub panel_preview_max_width: u32,
    pub panel_module_height: i32,
    pub config_action_width: i32,
    pub config_save_width: i32,
    /// The Hub widens for the settings (Round 6 draft: 1040 x 700 on a
    /// 1280 x 800 screen): at most this size, this far from the side
    /// edges, and this far above the screen's bottom edge.
    pub card_max_width: i32,
    pub card_max_height: i32,
    pub card_margin_x: i32,
    pub card_bottom_gap: i32,
    pub content_alpha: u8,
    pub sidebar_alpha: u8,
    pub card_alpha: u8,
}

impl ControlCenter {
    pub const DEFAULT: ControlCenter = ControlCenter {
        canvas_min_width: 1040,
        canvas_min_height: 700,
        // Card padding 28 + navigation 228 (Round 6 draft); the divider is
        // the right edge.
        sidebar_width: 256,
        header_height: 148,
        outer_pad: 24,
        card_gap: 16,
        card_pad: 20,
        nav_pad_x: 28,
        nav_pad_y: 28,
        nav_heading_height: 24,
        nav_group_gap: 12,
        nav_item_height: 32,
        nav_item_min_height: 26,
        nav_item_gap: 2,
        nav_item_pad: 12,
        nav_item_radius: 10,
        nav_divider_gap: 20,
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
        card_bottom_gap: 30,
        content_alpha: 255,
        sidebar_alpha: 255,
        card_alpha: 224,
    };

    /// The wide Hub's place on an output of `width` x `height`: x, y, w, h.
    /// It starts where the Hub starts, below the bar, centred.
    pub fn card_rect(self, width: u32, height: u32) -> (i32, i32, u32, u32) {
        let (width, height) = (width.max(1) as i32, height.max(1) as i32);
        let y = (crate::Panel::DEFAULT.window_reservation() as i32 + crate::Hub::DEFAULT.top_gap)
            .min(height - 1);
        let w = (width - 2 * self.card_margin_x).clamp(1, self.card_max_width.min(width));
        let h = (height - y - self.card_bottom_gap).clamp(1, self.card_max_height);
        ((width - w) / 2, y, w as u32, h as u32)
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
        // 1280 x 800: the draft's card, below the bar like the Hub.
        assert_eq!(c.card_rect(1280, 800), (120, 70, 1040, 700));
        // Full HD: the card stops growing.
        assert_eq!(c.card_rect(1920, 1080), (360, 70, 1200, 820));
        // A tiny output still gets a card inside it.
        let (x, y, w, h) = c.card_rect(200, 40);
        assert!(x >= 0 && y >= 0 && w <= 200 && h <= 40 && w > 0 && h > 0);
    }
}
