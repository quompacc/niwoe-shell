//! Geometry and opacity tokens for the Hub: a glass card below the bar
//! with search, programs, open windows and this device (approved draft,
//! round 4).

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Hub {
    /// The card at its design size; smaller screens scale it down.
    pub width: i32,
    pub height: i32,
    /// Gap between the bar's reservation and the card.
    pub top_gap: i32,
    pub padding: i32,
    /// Between the search field, the middle row and the device card.
    pub section_gap: i32,
    pub search_height: i32,
    /// A section heading ("PROGRAMME") and the room below it.
    pub label_height: i32,
    pub label_gap: i32,
    /// Programs and windows share the middle row 3 : 2. The programs side
    /// holds the pinned tiles and, below them, the store's card.
    pub column_gap: i32,
    pub apps_share: i32,
    pub windows_share: i32,
    pub tile_columns: i32,
    pub tile_rows: i32,
    pub tile_height: i32,
    pub tile_gap: i32,
    pub tile_radius: i32,
    pub tile_icon_size: i32,
    /// Window rows at rest.
    pub window_rows: i32,
    pub row_height: i32,
    pub row_gap: i32,
    pub row_radius: i32,
    /// The square behind a row's icon.
    pub icon_box_size: i32,
    pub icon_box_radius: i32,
    pub app_icon_size: i32,
    /// The store's card below the program tiles, as wide as their column:
    /// its height and the cushion behind its symbol.
    pub store_card_height: i32,
    pub store_cushion_size: i32,
    /// The settings row: entries to the most used pages (Round 6 draft).
    pub chip_columns: i32,
    pub chip_height: i32,
    pub device_columns: i32,
    pub device_height: i32,
    pub device_padding: i32,
    pub result_height: i32,
    pub group_gap: i32,
    pub group_label_gap: i32,
    /// The search in the middle of the screen: its width, its height once
    /// there is a query, and its top edge in thousandths of the screen.
    pub central_width: i32,
    pub central_height: i32,
    pub central_top: i32,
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
        width: 880,
        height: 556,
        central_width: 680,
        central_height: 520,
        central_top: 200,
        top_gap: 16,
        padding: 28,
        section_gap: 24,
        search_height: 40,
        label_height: 16,
        label_gap: 12,
        column_gap: 28,
        apps_share: 3,
        windows_share: 2,
        tile_columns: 4,
        tile_rows: 1,
        tile_height: 96,
        tile_gap: 8,
        tile_radius: 14,
        tile_icon_size: 32,
        window_rows: 3,
        row_height: 56,
        row_gap: 4,
        row_radius: 12,
        icon_box_size: 36,
        icon_box_radius: 10,
        app_icon_size: 24,
        store_card_height: 72,
        store_cushion_size: 44,
        chip_columns: 6,
        chip_height: 40,
        device_columns: 5,
        device_height: 88,
        device_padding: 16,
        result_height: 48,
        group_gap: 18,
        group_label_gap: 6,
        hint_height: 16,
        fill_alpha: 14,
        selected_alpha: 26,
        accent_alpha: 51,
    };

    /// Program tiles on the first page.
    pub const fn tiles(self) -> usize {
        (self.tile_columns * self.tile_rows) as usize
    }

    /// Height of the middle row: a heading, the rows of tiles and the
    /// store's card below them.
    pub const fn middle_height(self) -> i32 {
        self.label_height + self.label_gap + self.programs_height()
    }

    /// The program column below its heading: tiles, then the store's card.
    pub const fn programs_height(self) -> i32 {
        self.tile_rows * (self.tile_height + self.tile_gap) + self.store_card_height
    }

    /// The card's height from its parts; `height` must match it.
    pub const fn content_height(self) -> i32 {
        2 * self.padding
            + self.search_height
            + 3 * self.section_gap
            + self.middle_height()
            + 2 * (self.label_height + self.label_gap)
            + self.chip_height
            + self.device_height
    }

    /// The drawing size for a card fitted to `width` x `height`: the design
    /// size, so a smaller card is the same picture scaled down. Pointer
    /// input maps back with the same ratio.
    pub fn canvas_size(self, width: u32, height: u32) -> (u32, u32) {
        let scale = (width as f64 / self.width as f64)
            .min(height as f64 / self.height as f64)
            .min(1.0);
        if scale <= 0.0 {
            return (width, height);
        }
        (
            ((width as f64 / scale).round() as u32).min(self.width as u32 * 2),
            ((height as f64 / scale).round() as u32).min(self.height as u32 * 2),
        )
    }

    /// The search in the middle of a `width` x `height` screen: only its
    /// field, or with the results below it. x, y, w, h.
    pub fn central_rect(self, width: u32, height: u32, results: bool) -> (i32, i32, u32, u32) {
        let (width, height) = (width as i32, height as i32);
        let w = self.central_width.min(width - 2 * self.top_gap).max(1);
        let field = self.search_height + 2 * self.padding;
        let y = height * self.central_top / 1000;
        let h = if results { self.central_height } else { field };
        let h = h.min(height - y - self.top_gap).max(1);
        ((width - w) / 2, y, w as u32, h as u32)
    }
}

impl Default for Hub {
    fn default() -> Self {
        Self::DEFAULT
    }
}

impl crate::Launcher {
    /// Shared by shell rendering/input and compositor glass. The Hub hangs
    /// below the bar, centered; other launchers are centered on the screen.
    pub fn fitted_rect(self, width: u32, height: u32) -> (i32, i32, u32, u32) {
        let width = width.max(1);
        let height = height.max(1);
        let w = (self.width as u32).min(width);
        let h = (self.height as u32).min(height);
        let y = if self == Self::HUB {
            let below_bar =
                crate::Panel::DEFAULT.window_reservation() + Hub::DEFAULT.top_gap as u32;
            below_bar.min(height - 1)
        } else {
            (height - h) / 2
        };
        (((width - w) / 2) as i32, y as i32, w, h.min(height - y))
    }
}

#[cfg(test)]
mod tests {
    use super::Hub;

    #[test]
    fn height_is_the_sum_of_its_parts() {
        let hub = Hub::DEFAULT;
        assert_eq!(hub.content_height(), hub.height);
        let windows = hub.label_height
            + hub.label_gap
            + hub.window_rows * hub.row_height
            + (hub.window_rows - 1) * hub.row_gap;
        // The window rows end level with the store's card.
        assert_eq!(windows, hub.middle_height());
    }

    #[test]
    fn small_cards_draw_at_design_size() {
        let hub = Hub::DEFAULT;
        assert_eq!(hub.canvas_size(880, 556), (880, 556));
        assert_eq!(hub.canvas_size(440, 278), (880, 556));
        let (w, h) = hub.canvas_size(700, 556);
        assert_eq!(w, 880);
        assert!(h >= 556);
        for (w, h) in [(1, 556), (880, 1), (1, 1)] {
            let (cw, ch) = hub.canvas_size(w, h);
            assert!(cw <= hub.width as u32 * 2 && ch <= hub.height as u32 * 2);
        }
    }
}
