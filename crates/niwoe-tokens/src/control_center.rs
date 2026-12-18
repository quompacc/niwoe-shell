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
    pub sidebar_item_height: i32,
    pub sidebar_section_gap: i32,
    pub status_dot_size: i32,
    pub config_tabs_height: i32,
    pub config_footer_height: i32,
    pub config_field_height: i32,
    pub panel_preview_max_width: u32,
    pub panel_module_height: i32,
    pub config_action_width: i32,
    pub config_save_width: i32,
    pub content_alpha: u8,
    pub sidebar_alpha: u8,
    pub card_alpha: u8,
}

impl ControlCenter {
    pub const DEFAULT: ControlCenter = ControlCenter {
        canvas_min_width: 1366,
        canvas_min_height: 720,
        sidebar_width: 248,
        header_height: 192,
        outer_pad: 24,
        card_gap: 16,
        card_pad: 20,
        sidebar_item_height: 48,
        sidebar_section_gap: 24,
        status_dot_size: 9,
        config_tabs_height: 64,
        config_footer_height: 76,
        config_field_height: 44,
        panel_preview_max_width: 4096,
        panel_module_height: 50,
        config_action_width: 142,
        config_save_width: 180,
        content_alpha: 255,
        sidebar_alpha: 255,
        card_alpha: 224,
    };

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
