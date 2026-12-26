//! The file manager (`niwoe-files`, approved draft "Dateimanager –
//! Entwurf", 25.12.2026). Sizes in logical pixels; colours come from the
//! palette and from [`crate::FileDialog`]'s fills on glass.

use crate::{contrast_text, Color, Palette, Radius, Spacing, Typography};

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Files {
    /// The size it asks for and the smallest it works at.
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub min_height: i32,
    /// The places at the left.
    pub side: i32,
    pub side_pad: i32,
    pub side_top: i32,
    pub place: i32,
    pub place_pad: i32,
    pub place_gap: i32,
    pub group_gap: i32,
    pub group_below: i32,
    /// The path over the files, with the buttons that show while the
    /// pointer is in the window.
    pub head: i32,
    pub button: i32,
    pub button_icon: u32,
    pub search: i32,
    /// Room around the files.
    pub pad: i32,
    pub icon: u32,
    pub text: f32,
    pub small: f32,
    pub radius: i32,
    /// Tiles: least width by the chosen size, their pad and gap, the shape
    /// of the picture (height for a width of one), its symbol.
    pub tiles: [i32; 3],
    pub tile_pad: i32,
    pub tile_gap: i32,
    pub tile_shape: f32,
    pub tile_symbol: u32,
    /// A folder: its height on a tile (share of the picture's) and in the
    /// list, width for a height of one, and in shares of its size the
    /// corners, the tab, the step beside it, where the front begins, its
    /// sign (more of it in a row). How much darker than the accent the
    /// back is, and how much of the accent the sign takes on.
    pub tile_folder: f32,
    pub row_folder: i32,
    /// What the list keeps for the signs before the names.
    pub row_sign: i32,
    pub folder_shape: f32,
    pub folder_corner: f32,
    pub folder_tab: f32,
    pub folder_step: f32,
    pub folder_front: f32,
    pub folder_sign: f32,
    pub folder_sign_row: f32,
    pub folder_back: f32,
    pub folder_ink: f32,
    /// The list: a row, the heads above, the columns at the right. The
    /// date goes when the name has less room than this.
    pub row: i32,
    pub list_head: i32,
    pub date: i32,
    pub size: i32,
    pub name_min: i32,
    /// The facts of a file beside the files, and what the files keep.
    pub details: i32,
    pub details_picture: i32,
    /// The least height of its picture, and the room kept for what stands
    /// below.
    pub details_least: i32,
    pub details_facts: i32,
    pub files_min: i32,
    /// The line over the open one of two folders.
    pub half_mark: i32,
    /// The menu: its width, rows, the segments of a choice.
    pub menu: i32,
    pub menu_pad: i32,
    pub menu_row: i32,
    pub menu_label: i32,
    pub segment: i32,
    pub segment_pad: i32,
    /// The menu of the right button, and that of the programs beside it.
    pub context: i32,
    pub context_row: i32,
    pub programs: i32,
    /// A card that asks something: its width, pad, and its buttons.
    pub card: i32,
    pub card_pad: i32,
    pub card_gap: i32,
    pub card_button: i32,
    pub card_button_min: i32,
    pub card_lines: usize,
    /// The card at the lower right that tells how far a task is.
    pub task: i32,
    pub task_bar: i32,
    /// It shows once a task takes longer (milliseconds), and the word that
    /// something can be undone goes after this many.
    pub task_after: u64,
    pub told: u64,
    /// The pointer moved this far with the button down: it carries.
    pub carry: f64,
    /// What is carried, at the pointer.
    pub carried: i32,
    pub carried_height: i32,
    /// The note in the middle of an empty folder.
    pub note_symbol: u32,
    pub scrollbar: i32,
    pub scrollbar_min: i32,
    /// One step of the wheel.
    pub wheel: f64,
    /// Two clicks within this many milliseconds open.
    pub double_click: u64,
    /// The old picture stays this long while a folder is read.
    pub hold: u64,
}

impl Files {
    pub const DEFAULT: Files = Files {
        width: 1320,
        height: 760,
        min_width: 580,
        min_height: 494,
        side: 216,
        side_pad: S.sm,
        side_top: S.md + 2,
        place: 32,
        place_pad: 10,
        place_gap: 0,
        group_gap: S.md + 2,
        group_below: 6,
        head: 52,
        button: 32,
        button_icon: 18,
        search: 240,
        pad: 20,
        icon: 16,
        text: Typography::DEFAULT.body_size as f32,
        small: Typography::DEFAULT.caption_size as f32,
        radius: Radius::DEFAULT.md,
        tiles: [112, 160, 224],
        tile_pad: S.sm,
        tile_gap: S.sm,
        tile_shape: 2.0 / 3.0,
        tile_symbol: 44,
        tile_folder: 0.84,
        row_folder: 20,
        row_sign: 26,
        folder_shape: 1.26,
        folder_corner: 0.09,
        folder_tab: 0.36,
        folder_step: 0.13,
        folder_front: 0.25,
        folder_sign: 0.62,
        folder_sign_row: 0.9,
        folder_back: 0.3,
        folder_ink: 0.15,
        row: 36,
        list_head: 28,
        date: 130,
        size: 90,
        name_min: 180,
        details: 280,
        details_picture: 380,
        details_least: 160,
        details_facts: 190,
        files_min: 320,
        half_mark: 2,
        menu: 280,
        menu_pad: S.xs,
        menu_row: 32,
        menu_label: 26,
        segment: 30,
        segment_pad: 2,
        context: 292,
        context_row: 30,
        programs: 232,
        card: 440,
        card_pad: S.lg,
        card_gap: S.md,
        card_button: 34,
        card_button_min: 96,
        card_lines: 6,
        task: 320,
        task_bar: 4,
        task_after: 400,
        told: 6000,
        carry: 6.0,
        carried: 200,
        carried_height: 32,
        note_symbol: 40,
        scrollbar: 6,
        scrollbar_min: 32,
        wheel: 60.0,
        double_click: 400,
        hold: 150,
    };
}

impl Files {
    /// The back of a folder, behind its front in the accent.
    pub fn folder_deep(p: Palette) -> Color {
        let share = Self::DEFAULT.folder_back;
        p.accent.lerp(Palette::TEXT_ON_LIGHT, share)
    }

    /// The sign on a folder's front: readable on every accent.
    pub fn folder_ink(p: Palette) -> Color {
        contrast_text(p.accent).lerp(p.accent, Self::DEFAULT.folder_ink)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn four_tiles_fit_beside_the_preview_and_the_smallest_window_holds_its_files() {
        let f = Files::DEFAULT;
        let room = f.width - f.side - 2 * f.pad;
        let tiles = |room: i32| (room + f.tile_gap) / (f.tiles[1] + f.tile_gap);
        assert_eq!(tiles(room), 6);
        assert_eq!(tiles(room - f.pad - f.details), 4);
        let least = f.min_width - f.side - 2 * f.pad;
        assert!(least >= f.tiles[2] && least >= f.name_min + f.size);
        assert!(f.menu + f.pad < f.min_width);
    }
}
