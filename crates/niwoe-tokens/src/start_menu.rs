//! The start menu of the compact layout (DESIGN.md, "Kompakt"): every
//! program by letter on the left, the pinned ones and the files used last
//! on the right, the session at the bottom. Square, on the taskbar.

use crate::Hub;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StartMenu {
    pub width: i32,
    pub height: i32,
    /// Lower monitors get a lower menu, down to this; below it the picture
    /// is scaled.
    pub min_height: i32,
    /// The column of all programs.
    pub list_width: i32,
    pub row_height: i32,
    pub letter_height: i32,
    pub tile_columns: i32,
    pub max_tile_rows: i32,
    pub tile_height: i32,
    pub tile_gap: i32,
    pub max_recent: i32,
    pub store_height: i32,
    pub footer_height: i32,
    /// A session button is square.
    pub button_size: i32,
    pub gap: i32,
    pub scrollbar_width: i32,
}

impl StartMenu {
    pub const DEFAULT: StartMenu = StartMenu {
        width: 720,
        height: 684,
        min_height: 560,
        list_width: 288,
        row_height: 36,
        letter_height: 28,
        tile_columns: 4,
        max_tile_rows: 3,
        tile_height: 84,
        tile_gap: 4,
        max_recent: 6,
        store_height: 44,
        footer_height: 56,
        button_size: 40,
        gap: 20,
        scrollbar_width: 4,
    };

    /// The drawing size for a menu fitted to `width` x `height`: that size,
    /// or the smallest the menu can be drawn at.
    pub fn canvas_size(self, width: u32, height: u32) -> (u32, u32) {
        let scale = (width as f64 / f64::from(self.width))
            .min(height as f64 / f64::from(self.min_height))
            .min(1.0);
        if scale <= 0.0 {
            return (width, height);
        }
        let grown = |length: u32| ((length as f64 / scale).round() as u32).min(length * 4);
        (grown(width), grown(height))
    }

    /// Below the search field, whose place the Hub sets.
    pub const fn body_top(self) -> i32 {
        Hub::DEFAULT.padding + Hub::DEFAULT.search_height + self.gap
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_monitor_with_room_shows_it_unscaled() {
        let s = StartMenu::DEFAULT;
        assert_eq!(s.canvas_size(720, 684), (720, 684));
        assert_eq!(s.canvas_size(720, 600), (720, 600));
        let (w, h) = s.canvas_size(720, 280);
        assert_eq!((w, h), (1440, 560));
        assert_eq!(s.canvas_size(0, 0), (0, 0));
    }
}
