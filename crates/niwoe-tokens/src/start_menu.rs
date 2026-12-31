//! The Hub's card (DESIGN.md, "Hub"): the search on top, below it every
//! program by letter on the left, the pinned ones and the files used last
//! on the right, the session at the bottom.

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

    /// The card on a `width` x `height` monitor, in the middle and next to
    /// the bar, which takes `bar` of one edge. x, y, w, h.
    pub fn rect(self, width: u32, height: u32, bar: u32, at_bottom: bool) -> (i32, i32, u32, u32) {
        let (width, height) = (width as i32, height as i32);
        let from_edge = bar as i32 + Hub::DEFAULT.bar_gap;
        let w = self.width.min(width).max(1);
        let h = self
            .height
            .min(height - from_edge - Hub::DEFAULT.bar_gap)
            .max(1);
        let y = if at_bottom {
            height - from_edge - h
        } else {
            from_edge
        };
        ((width - w) / 2, y.max(0), w as u32, h as u32)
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
    fn the_card_is_in_the_middle_and_clear_of_the_bar() {
        let (s, gap) = (StartMenu::DEFAULT, Hub::DEFAULT.bar_gap);
        for (w, h) in [(1280, 720), (1280, 800), (1920, 1080), (3840, 2160)] {
            for at_bottom in [false, true] {
                let (x, y, cw, ch) = s.rect(w, h, 54, at_bottom);
                assert_eq!(x, (w as i32 - cw as i32) / 2);
                assert!(y >= gap && y + ch as i32 + gap <= h as i32);
                let to_bar = if at_bottom {
                    h as i32 - y - ch as i32
                } else {
                    y
                };
                assert_eq!(to_bar, 54 + gap);
            }
        }
        let (x, y, w, h) = s.rect(0, 0, 54, true);
        assert!(x <= 0 && y >= 0 && w >= 1 && h >= 1);
    }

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
