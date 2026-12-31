//! Measures and opacities of the Hub's parts: the search field, its rows
//! and tiles. The card itself is `StartMenu`.

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hub {
    /// Between the card and the bar.
    pub bar_gap: i32,
    pub padding: i32,
    /// Between the search field, the middle row and the device card.
    pub section_gap: i32,
    pub search_height: i32,
    /// A section heading ("PROGRAMME") and the room below it.
    pub label_height: i32,
    pub label_gap: i32,
    pub tile_radius: i32,
    pub tile_icon_size: i32,
    pub row_radius: i32,
    /// The square behind a row's icon.
    pub icon_box_size: i32,
    pub icon_box_radius: i32,
    pub app_icon_size: i32,
    pub result_height: i32,
    pub group_gap: i32,
    pub group_label_gap: i32,
    /// The key hints below the results.
    pub hint_height: i32,
    /// Tiles and the device card: the text color at this opacity.
    pub fill_alpha: u8,
    /// The selected row or tile: the text color at this opacity.
    pub selected_alpha: u8,
    /// The square behind a program icon: the accent at this opacity.
    pub accent_alpha: u8,
}

impl Hub {
    pub const DEFAULT: Hub = Hub {
        bar_gap: 8,
        padding: 28,
        section_gap: 24,
        search_height: 40,
        label_height: 16,
        label_gap: 12,
        tile_radius: 14,
        tile_icon_size: 32,
        row_radius: 12,
        icon_box_size: 36,
        icon_box_radius: 10,
        app_icon_size: 24,
        result_height: 48,
        group_gap: 18,
        group_label_gap: 6,
        hint_height: 16,
        fill_alpha: 14,
        selected_alpha: 26,
        accent_alpha: 51,
    };
}

impl Default for Hub {
    fn default() -> Self {
        Self::DEFAULT
    }
}
