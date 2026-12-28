//! The music collection (`niwoe-music`, approved draft "NIWOE
//! Musiksammlung", 24.12.2026). Sizes in logical pixels; colours come from
//! the palette and from [`crate::FileDialog`]'s fills on glass.

use crate::{Radius, Spacing, Typography, WindowBar};

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Music {
    /// The size it asks for and the smallest it works at.
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub min_height: i32,
    /// Left column, and the queue at the right with the least width the
    /// middle keeps beside it.
    pub side: i32,
    pub queue: i32,
    pub middle_min: i32,
    pub side_pad: i32,
    /// Room around the middle, and between its parts.
    pub pad_y: i32,
    pub pad_x: i32,
    pub gap: i32,
    /// Search field, places in the left column, buttons.
    pub row: i32,
    pub row_radius: i32,
    pub row_pad: i32,
    pub row_gap: i32,
    pub icon: u32,
    pub icon_small: u32,
    pub heading: f32,
    pub text: f32,
    pub small: f32,
    pub artist: f32,
    /// Albums: least width of a cover, gaps, its corners, the room for the
    /// two lines below.
    pub cover_min: i32,
    pub cover_gap_x: i32,
    pub cover_gap_y: i32,
    pub cover_radius: i32,
    pub cover_text: i32,
    /// Artists: least width of a tile, its height, the round picture.
    pub tile_min: i32,
    pub tile: i32,
    pub tile_gap: i32,
    pub tile_radius: i32,
    pub tile_pad: i32,
    pub tile_picture: i32,
    /// Songs: a row, the column with the number, the one with the length.
    pub song: i32,
    pub number: i32,
    pub length: i32,
    /// One album: the cover, its corners, the room beside it.
    pub album: i32,
    pub album_radius: i32,
    pub album_gap: i32,
    /// The queue: a row and its cover.
    pub queued: i32,
    pub queued_cover: i32,
    pub queued_radius: i32,
    /// The bar at the bottom.
    pub bar: i32,
    pub bar_cover: i32,
    pub button: i32,
    pub button_main: i32,
    pub button_icon: u32,
    pub time: i32,
    pub volume: i32,
    pub track: i32,
    pub knob: i32,
    /// The menu of a song.
    pub menu: i32,
    pub menu_row: i32,
    pub menu_pad: i32,
    /// One step of the wheel.
    pub wheel: f64,
}

impl Music {
    pub const DEFAULT: Music = Music {
        width: 1200,
        height: 772,
        min_width: 720,
        min_height: 560,
        side: 212,
        queue: 268,
        middle_min: 440,
        side_pad: S.md,
        pad_y: S.lg,
        pad_x: S.xl,
        gap: S.lg,
        row: 36,
        row_radius: Radius::DEFAULT.md,
        row_pad: 10,
        row_gap: 2,
        icon: 18,
        icon_small: 16,
        heading: 20.0,
        text: Typography::DEFAULT.body_size as f32,
        small: 12.0,
        artist: 14.0,
        cover_min: 160,
        cover_gap_x: 16,
        cover_gap_y: 20,
        cover_radius: Radius::DEFAULT.md,
        cover_text: 42,
        tile_min: 320,
        tile: 76,
        tile_gap: 8,
        tile_radius: Radius::DEFAULT.lg,
        tile_pad: 10,
        tile_picture: 56,
        song: 40,
        number: 40,
        length: 64,
        album: 236,
        album_radius: Radius::DEFAULT.lg,
        album_gap: 28,
        queued: 52,
        queued_cover: 36,
        queued_radius: 6,
        bar: 76,
        bar_cover: 48,
        button: WindowBar::DEFAULT.button,
        button_main: 36,
        button_icon: WindowBar::DEFAULT.icon,
        time: 44,
        volume: 110,
        track: 6,
        knob: 14,
        menu: 260,
        menu_row: 32,
        menu_pad: S.xs,
        wheel: 60.0,
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn five_covers_fit_the_draft_and_the_smallest_window_holds_its_parts() {
        let m = Music::DEFAULT;
        let room = m.width - m.side - 2 * m.pad_x;
        assert_eq!(
            (room + m.cover_gap_x) / (m.cover_min + m.cover_gap_x),
            5,
            "columns"
        );
        assert!(m.min_width - m.side >= m.middle_min);
        assert!(m.bar_cover < m.bar && m.queued_cover < m.queued);
    }
}
