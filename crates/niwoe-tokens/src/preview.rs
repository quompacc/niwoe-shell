//! "Vorschau" (`niwoe-preview`, approved draft "Vorschau – Entwurf",
//! 25.12.2026): the page is the window, a bar lies over it while the
//! pointer is there. Sizes in logical pixels; colours come from the
//! palette and from [`crate::FileDialog`]'s fills.

use crate::{Color, Hub, Palette, Radius, Spacing, Typography, WindowBar};

const S: Spacing = Spacing::DEFAULT;
const B: WindowBar = WindowBar::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Preview {
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub min_height: i32,
    /// What floats over the content: its distance from the edges, its
    /// corners.
    pub margin: i32,
    pub radius: i32,
    /// The bar at the upper edge: height, room before the name and after
    /// the last button.
    pub bar: i32,
    pub bar_start: i32,
    pub bar_end: i32,
    pub button: i32,
    pub button_radius: i32,
    pub icon: u32,
    pub small_icon: u32,
    /// The line between two groups: its height, and the room it takes.
    pub divider: i32,
    pub divider_room: i32,
    /// The least room of the name before the bar leaves something out.
    pub name_room: i32,
    pub label: f32,
    pub small: f32,
    /// The switch between view and text.
    pub switch: i32,
    pub switch_pad: i32,
    pub switch_side: i32,
    /// The search field.
    pub field: i32,
    pub field_height: i32,
    pub field_pad: i32,
    /// Room over and under the text, beside a page, beside a text.
    pub top: i32,
    pub bottom: i32,
    pub page_side: i32,
    pub text_side: i32,
    /// A page gets no wider than reads well.
    pub page_width: i32,
    /// The column of the line numbers, and what lies behind them.
    pub numbers: i32,
    pub numbers_gap: i32,
    pub number: f32,
    pub code: f32,
    pub code_line: i32,
    /// The page: its text, headings by level, the height of a line for a
    /// size of one, gaps between blocks and before a heading.
    pub body: f32,
    pub heads: [f32; 4],
    pub leading: f32,
    pub head_leading: f32,
    pub gap: i32,
    pub item_gap: i32,
    pub head_gap: i32,
    pub indent: i32,
    pub dot: i32,
    pub check: i32,
    /// Boxes behind quotes and code, cells of a table.
    pub box_pad: i32,
    pub box_side: i32,
    pub cell_pad: i32,
    pub cell_side: i32,
    /// Pages of a PDF: the window for one, the widest a page gets by
    /// itself, the gap between two.
    pub sheet_width: i32,
    pub sheet_most: i32,
    pub sheet_gap: i32,
    /// Strength of a mark on paper.
    pub paper_alpha: u8,
    /// One step of enlarging, and its ends.
    pub zoom_step: f32,
    pub zoom_least: f32,
    pub zoom_most: f32,
    /// A body: how much of the window it fills, how it stands at first
    /// (radians), how far it turns for a pixel and for a key, how far a key
    /// moves it, and the largest it gets.
    pub solid_share: f32,
    /// Its least reach, of one, that is counted for that.
    pub solid_least: f32,
    pub solid_turn: f32,
    pub solid_tilt: f32,
    pub solid_speed: f32,
    pub solid_step: f32,
    pub solid_shift: f32,
    pub solid_zoom: f32,
    /// A table: room over it for the bar, its head, a row, the column of the
    /// row numbers; a column without a width, the widest one gets by
    /// itself, and the rows looked at for that; beside a text, its size.
    pub grid_top: i32,
    pub grid_head: i32,
    pub grid_row: i32,
    pub grid_numbers: i32,
    pub grid_column: i32,
    pub grid_most: i32,
    pub grid_measured: usize,
    pub grid_side: i32,
    pub grid_text: f32,
    /// The names of the sheets at the lower edge.
    pub grid_tabs: i32,
    pub grid_tab_most: i32,
    /// The mark of where one is in the text.
    pub thumb: i32,
    pub thumb_least: i32,
    /// The question before closing.
    pub card: i32,
    pub card_pad: i32,
    pub card_button: i32,
    /// How long a word at the lower edge stays, in milliseconds.
    pub told: u64,
    /// Rows that one step of the wheel goes.
    pub wheel_rows: i32,
    /// The pointer moves this far before a press becomes a drag; presses
    /// this near in time (milliseconds) are a double click.
    pub drag: f64,
    pub double: u32,
}

impl Preview {
    pub const DEFAULT: Preview = Preview {
        width: 720,
        height: 660,
        min_width: 400,
        min_height: 280,
        margin: 10,
        radius: Radius::DEFAULT.lg,
        bar: B.height,
        bar_start: B.start,
        bar_end: B.end,
        button: B.button,
        button_radius: B.radius,
        icon: B.icon,
        small_icon: 15,
        divider: 18,
        divider_room: 13,
        name_room: 90,
        label: 13.0,
        small: 12.0,
        switch: 28,
        switch_pad: 3,
        switch_side: S.md,
        field: 210,
        field_height: 32,
        field_pad: 10,
        top: 76,
        bottom: 40,
        page_side: 64,
        text_side: 48,
        page_width: 760,
        numbers: 60,
        numbers_gap: 18,
        number: 11.0,
        code: 13.0,
        code_line: 23,
        body: Typography::DEFAULT.body_size as f32 + 2.0,
        heads: [30.0, 19.0, 17.0, 15.0],
        leading: 1.55,
        head_leading: 1.25,
        gap: S.md,
        item_gap: 6,
        head_gap: 24,
        indent: 22,
        dot: 5,
        check: 16,
        box_pad: S.md,
        box_side: S.lg,
        cell_pad: 7,
        cell_side: S.md,
        sheet_width: 680,
        sheet_most: 1100,
        sheet_gap: 10,
        paper_alpha: 88,
        zoom_step: 1.2,
        zoom_least: 0.3,
        zoom_most: 6.0,
        solid_share: 0.86,
        solid_least: 0.8,
        solid_turn: 0.6,
        solid_tilt: 0.45,
        solid_speed: 0.008,
        solid_step: 0.2618,
        solid_shift: 40.0,
        solid_zoom: 40.0,
        grid_top: B.height,
        grid_head: 26,
        grid_row: 26,
        grid_numbers: 52,
        grid_column: 92,
        grid_most: 360,
        grid_measured: 400,
        grid_side: S.sm,
        grid_text: 13.0,
        grid_tabs: 40,
        grid_tab_most: 200,
        thumb: 6,
        thumb_least: 32,
        card: 400,
        card_pad: S.lg + S.xs,
        card_button: 36,
        told: 5000,
        wheel_rows: 3,
        drag: 4.0,
        double: 400,
    };

    /// Paper, before its page is drawn: white in the dark, too.
    // guard:allow: paper is white in every theme.
    pub const PAPER: Color = Color::rgb(0xff, 0xff, 0xff);

    /// Behind selected text and found places.
    pub fn mark(p: Palette) -> Color {
        let alpha = Hub::DEFAULT.accent_alpha;
        Color::rgba(p.accent.r, p.accent.g, p.accent.b, alpha)
    }

    /// What a body without colours is made of.
    pub fn body_ink(p: Palette) -> Color {
        // Light enough in both modes to show its shades.
        let ground = if p.is_light() { p.border } else { p.text };
        let mix = |a: u8, b: u8| ((u16::from(a) + u16::from(b)) / 2) as u8;
        Color::rgb(
            mix(p.accent.r, ground.r),
            mix(p.accent.g, ground.g),
            mix(p.accent.b, ground.b),
        )
    }

    /// The same on paper, which is white in every theme.
    pub fn paper_mark(p: Palette) -> Color {
        Color::rgba(
            p.accent.r,
            p.accent.g,
            p.accent.b,
            Self::DEFAULT.paper_alpha,
        )
    }
}
