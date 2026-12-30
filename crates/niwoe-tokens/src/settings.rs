/// Geometry of the settings' pages (and of the store's panels). The window
/// around them is [`crate::ControlCenter`], its upper edge
/// [`crate::WindowBar`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Settings {
    pub sidebar_width: i32,
    pub content_pad: i32,
    pub group_pad: i32,
    pub group_gap: i32,
    pub group_heading_height: i32,
    pub option_gap: i32,
    pub theme_option_height: i32,
    pub theme_preview_width: i32,
    pub theme_preview_height: i32,
    pub display_identity_height: i32,
    pub display_mode_height: i32,
    pub display_control_height: i32,
    pub display_control_gap: i32,
    /// The picture of the monitors; lower when the window is small.
    pub display_map_max_height: i32,
    pub display_side_width: i32,
    pub divider_size: i32,
    /// A page on the overview: its height, and the least width.
    pub overview_height: i32,
    pub overview_width: i32,
    pub wallpaper_thumbnail_width: u32,
    pub wallpaper_thumbnail_height: u32,
    pub wallpaper_row_height: i32,
    pub wallpaper_browse_height: i32,
    pub wallpaper_grid_columns: usize,
    pub wallpaper_control_width: i32,
    pub cursor_row_height: i32,
    pub cursor_preview_side: i32,
    pub cursor_grid_columns: usize,
    pub cursor_size_width: i32,
    pub device_control_width: i32,
    pub volume_preset_width: i32,
    /// The wordmark at the top of "Übersicht" (DESIGN.md, "Marke": "Über"):
    /// the height of its ink.
    pub about_wordmark_height: i32,
    /// Internal settings cards are opaque like the archived reference.
    /// Navigation-band opacity; Settings must not expose launcher blur.
    /// Search-field opacity on the opaque settings surface.
    /// Hairline separator over `Palette::accent`.
    pub divider_alpha: u8,
}

impl Settings {
    pub const DEFAULT: Settings = Settings {
        // Round 6 draft: "‹ Hub" and the search pill (the Hub's), then the
        // place and the title.
        sidebar_width: 224,
        content_pad: crate::Files::DEFAULT.pad,
        group_pad: 24,
        group_gap: 16,
        group_heading_height: 40,
        option_gap: 12,
        theme_option_height: 76,
        theme_preview_width: 64,
        theme_preview_height: 44,
        display_identity_height: 112,
        display_mode_height: 64,
        display_control_height: 64,
        display_control_gap: 8,
        display_map_max_height: 240,
        display_side_width: 112,
        divider_size: 1,
        overview_height: 52,
        overview_width: 240,
        wallpaper_thumbnail_width: 112,
        wallpaper_thumbnail_height: 63,
        wallpaper_row_height: 80,
        wallpaper_browse_height: 50,
        wallpaper_grid_columns: 2,
        wallpaper_control_width: 160,
        cursor_row_height: 64,
        cursor_preview_side: 48,
        cursor_grid_columns: 3,
        cursor_size_width: 160,
        device_control_width: 160,
        volume_preset_width: 104,
        about_wordmark_height: 28,
        divider_alpha: 44,
    };
}

impl Default for Settings {
    fn default() -> Self {
        Self::DEFAULT
    }
}
