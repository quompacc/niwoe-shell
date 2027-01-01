//! The measures the windows of NIWOE's programs share: title, buttons, rows,
//! cards and footer. They come from the file dialog (approved draft "NIWOE
//! Dateidialog", 21.12.2026), whose part "Öffnen mit" is still ours. Sizes
//! in logical pixels; colours come from the palette, radii from
//! [`crate::Radius`].
// guard:allow-file: canonical measures; the sidebar's tint is defined here.

use crate::{Color, Hub, Palette, Radius, Spacing, Typography, WindowBar};

const S: Spacing = Spacing::DEFAULT;
const B: WindowBar = WindowBar::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FileDialog {
    /// The window's corners, the same as niri's `geometry-corner-radius`.
    pub corner_radius: i32,
    /// Room between the edge and the content, left and right.
    pub pad: i32,
    /// The title bar: its height, the title's size.
    pub title_bar_height: i32,
    pub title_size: f32,
    /// The round close button at the right end of the title bar, its
    /// distance from the window's edges and the size of its cross.
    pub close_size: i32,
    pub close_margin: i32,
    pub close_icon_size: u32,
    /// Text in the content (placeholder, messages).
    pub body_size: f32,
    /// The buttons at the bottom (Abbrechen, Öffnen): height, side
    /// padding, gap between them.
    pub button_height: i32,
    pub button_pad: i32,
    pub button_gap: i32,
    /// The sidebar: its width, a row (height, radius, inner pad), caps
    /// headings (size, room above and below).
    pub sidebar_width: i32,
    pub nav_height: i32,
    pub nav_radius: i32,
    pub nav_pad: i32,
    pub caps_size: f32,
    pub caps_above: i32,
    pub caps_below: i32,
    /// The crumbs in a path: room beside the text, the sign between them.
    pub crumb_pad: i32,
    pub crumb_icon: u32,
    /// A card: the gap around it, its corners, the room inside.
    pub content_gap: i32,
    pub card_radius: i32,
    pub card_pad: i32,
    /// A list: the gap between rows, their corners and pad, the check
    /// circle, the icon, the smaller text.
    pub row_gap: i32,
    pub row_radius: i32,
    pub row_pad: i32,
    pub check_size: i32,
    pub list_icon: u32,
    pub small_size: f32,
    pub caption_size: f32,
    /// A small pill in a row.
    pub pill_small_height: i32,
    /// The room one wheel step scrolls.
    pub wheel_step: f64,
    /// The footer, a switch (track and knob), the main button's extra pad.
    pub footer_height: i32,
    pub toggle_width: i32,
    pub toggle_height: i32,
    pub toggle_knob: i32,
    pub main_button_pad: i32,
    /// The search field in a toolbar.
    pub search_width: i32,
    /// "Öffnen mit" (board 07): the window, its least height, a program's
    /// row and the mark in it, the store card.
    pub chooser_width: i32,
    pub chooser_height: i32,
    pub chooser_min_height: i32,
    pub app_row: i32,
    pub app_mark_small: i32,
    pub store_card: i32,
    /// Room kept free between the window and the edges of niri's bounds
    /// (they reach the screen's edge; the border must stay on screen).
    pub screen_margin: i32,
}

impl FileDialog {
    pub const DEFAULT: FileDialog = FileDialog {
        corner_radius: Radius::DEFAULT.lg,
        pad: S.lg,
        title_bar_height: B.height,
        title_size: Typography::DEFAULT.title_size as f32,
        close_size: B.button,
        close_margin: B.end,
        close_icon_size: B.icon,
        body_size: Typography::DEFAULT.body_size as f32,
        button_height: crate::Controls::BUTTON,
        button_pad: S.lg - S.xs,
        button_gap: S.md,
        sidebar_width: crate::Settings::DEFAULT.sidebar_width,
        nav_height: 32,
        nav_radius: Radius::DEFAULT.md,
        nav_pad: S.md,
        caps_size: Typography::DEFAULT.caption_size as f32,
        caps_above: S.md + 2,
        caps_below: S.xs,
        crumb_pad: S.md - 2,
        crumb_icon: 14,
        content_gap: S.lg,
        card_radius: Radius::DEFAULT.lg,
        card_pad: S.sm,
        row_gap: S.xs,
        row_radius: Hub::DEFAULT.row_radius,
        row_pad: S.md,
        check_size: 18,
        list_icon: 26,
        small_size: 12.0,
        caption_size: Typography::DEFAULT.caption_size as f32,
        pill_small_height: 32,
        wheel_step: 48.0,
        footer_height: 60,
        toggle_width: 36,
        toggle_height: 20,
        toggle_knob: 14,
        main_button_pad: S.xl - 2,
        search_width: 260,
        chooser_width: 600,
        chooser_height: 780,
        chooser_min_height: 520,
        app_row: 52,
        app_mark_small: 36,
        store_card: 72,
        screen_margin: 16,
    };

    /// A quiet fill on the glass (pills, cards, the path bar).
    pub fn fill(p: Palette) -> Color {
        Color {
            a: Hub::DEFAULT.fill_alpha,
            ..p.text
        }
    }

    /// The fill of a chosen row, crumb or place; also the hairlines.
    pub fn selected(p: Palette) -> Color {
        Color {
            a: Hub::DEFAULT.selected_alpha,
            ..p.text
        }
    }

    /// The veil over the dialog while it asks before overwriting.
    pub fn veil(p: Palette) -> Color {
        Color {
            a: 150,
            ..p.surface
        }
    }

    /// The sidebar's tint over the glass: a breath lighter.
    pub fn sidebar(p: Palette) -> Color {
        if p.is_light() {
            Color { a: 71, ..p.surface }
        } else {
            Color { a: 8, ..p.text }
        }
    }

    /// `want` within `bound` (0 = no limit) less the margin on both
    /// sides, never under `min`.
    fn fit(&self, want: i32, bound: i32, min: i32) -> i32 {
        if bound > 0 {
            want.min(bound - 2 * self.screen_margin).max(min)
        } else {
            want
        }
    }

    /// The size of "Öffnen mit" within niri's bounds.
    pub fn chooser_within(&self, bound_w: i32, bound_h: i32) -> (i32, i32) {
        (
            self.fit(self.chooser_width, bound_w, self.chooser_width),
            self.fit(self.chooser_height, bound_h, self.chooser_min_height),
        )
    }
}

impl Palette {
    /// The fill of a row, place, crumb or quiet button: chosen, under the
    /// pointer, pressed.
    pub fn state_fill(self, chosen: bool, hover: bool, pressed: bool) -> Option<Color> {
        let base = match (chosen, hover || pressed) {
            (true, _) => FileDialog::selected(self),
            (false, true) => FileDialog::fill(self),
            (false, false) => return None,
        };
        let more = if pressed {
            crate::Interaction::GLASS_PRESSED_ALPHA
        } else {
            0
        };
        Some(base.with_alpha(base.a.saturating_add(more)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_follows_the_screen() {
        let d = FileDialog::DEFAULT;
        // 1366×768 under the bar: the whole window with its border.
        assert_eq!(d.chooser_within(1366, 714), (600, 682));
        assert_eq!(d.chooser_within(0, 0), (600, 780));
    }

    #[test]
    fn the_title_bar_holds_the_close_button() {
        let d = FileDialog::DEFAULT;
        // Where it lies in every other window, inside the bar
        assert_eq!(d.close_margin, WindowBar::DEFAULT.end);
        assert!(d.close_size < d.title_bar_height);
    }
}
