//! The file dialog and "Öffnen mit" of the portal backend
//! (`xdg-desktop-portal-niwoe`, approved draft "NIWOE Dateidialog",
//! 21.12.2026): a floating window of glass like the Hub and the store,
//! with its own title bar (niri draws none). Sizes in logical pixels;
//! colours come from the palette, radii from [`crate::Radius`].
// guard:allow-file: canonical file dialog tokens; the sidebar's tint is defined here.

use crate::{
    glass_alpha, Backdrop, Color, Controls, Hub, Palette, Radius, Spacing, Typography, WindowBar,
};

const S: Spacing = Spacing::DEFAULT;
const B: WindowBar = WindowBar::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FileDialog {
    /// The size it asks for; smaller when the screen is (niri's bounds).
    pub width: i32,
    pub height: i32,
    /// It never gets smaller than this.
    pub min_width: i32,
    pub min_height: i32,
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
    /// padding, gap between them, room below.
    pub button_height: i32,
    pub button_pad: i32,
    pub button_gap: i32,
    pub footer_pad: i32,

    /// The sidebar: width, room inside, a place's row (height, radius,
    /// inner pad, gap, symbol), caps headings (size, room above and below)
    /// and the app that asks (its mark).
    pub sidebar_width: i32,
    pub sidebar_pad_y: i32,
    pub sidebar_pad_x: i32,
    pub nav_height: i32,
    pub nav_radius: i32,
    pub nav_pad: i32,
    pub nav_gap: i32,
    pub nav_icon: u32,
    pub caps_size: f32,
    pub caps_above: i32,
    pub caps_below: i32,
    pub app_mark: i32,
    /// Room left and right of the views (toolbar, card, footer).
    pub view_pad: i32,
    /// The toolbar under the title: its height, the round buttons, the
    /// crumbs in the path bar, the list/grid switch.
    pub toolbar_height: i32,
    pub round_size: i32,
    pub crumb_height: i32,
    pub crumb_pad: i32,
    pub crumb_icon: u32,
    pub switch_pad: i32,
    pub switch_item: i32,
    /// The card with the files, the gap around it, the facts beside it.
    pub content_gap: i32,
    pub card_radius: i32,
    pub card_pad: i32,
    pub facts_width: i32,
    pub fact_height: i32,
    /// The list: column heads, rows, the check circle, the icon's slot and
    /// size, the columns "Geändert" and "Größe", their smaller text.
    pub head_height: i32,
    pub row_height: i32,
    pub row_gap: i32,
    pub row_radius: i32,
    pub row_pad: i32,
    pub check_size: i32,
    pub icon_slot: i32,
    pub list_icon: u32,
    pub pill_icon: u32,
    pub date_width: i32,
    pub size_width: i32,
    pub small_size: f32,
    pub caption_size: f32,
    /// The grid: folder pills, tiles (least width, radius, pad), the
    /// picture box and its icon.
    pub pill_small_height: i32,
    pub grid_pad: i32,
    pub tile_min_width: i32,
    pub tile_radius: i32,
    pub tile_pad: i32,
    pub tile_gap: i32,
    pub thumb_height: i32,
    pub grid_icon: u32,
    /// The scroll bar's width and the room one wheel step scrolls.
    pub scrollbar_width: i32,
    pub wheel_step: f64,
    /// The footer, the filter button, the switch for
    /// hidden files (track and knob), the main buttons' extra pad.
    pub footer_height: i32,
    pub pill_height: i32,
    pub toggle_width: i32,
    pub toggle_height: i32,
    pub toggle_knob: i32,
    pub main_button_pad: i32,
    /// The menu of filters: a row's height, the menu's width.
    pub menu_row: i32,
    pub menu_width: i32,
    /// Saving (board 04): the name row's height, the room for its label,
    /// the pencil in the field.
    pub name_height: i32,
    pub name_label: i32,
    pub name_icon: u32,
    /// The states of board 09: the icon tile, its symbol, the text width.
    pub state_tile: i32,
    pub state_icon: u32,
    pub state_width: i32,
    /// The question before overwriting (board 05): width and padding.
    pub confirm_width: i32,
    pub confirm_pad: i32,
    /// Most bytes of a file name (Linux `NAME_MAX`).
    pub name_max: usize,
    /// Previews (board 01): the box in the facts column, the large view
    /// (Space) around the card, kept previews.
    pub preview_height: i32,
    pub quick_pad: i32,
    pub preview_keep: usize,
    /// Search (board 03): the field in the toolbar, the scope row above
    /// the hits, most hits.
    pub search_width: i32,
    pub scope_height: i32,
    pub search_limit: usize,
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
        width: 1200,
        height: 820,
        min_width: 640,
        min_height: 420,
        corner_radius: Radius::DEFAULT.lg,
        pad: S.lg,
        title_bar_height: B.height,
        title_size: Typography::DEFAULT.title_size as f32,
        close_size: B.button,
        close_margin: B.end,
        close_icon_size: B.icon,
        body_size: Typography::DEFAULT.body_size as f32,
        button_height: 32,
        button_pad: S.lg - S.xs,
        button_gap: S.md,
        footer_pad: S.lg,

        sidebar_width: crate::Settings::DEFAULT.sidebar_width,
        sidebar_pad_y: S.lg + S.xs,
        sidebar_pad_x: S.md + 2,
        nav_height: 32,
        nav_radius: Radius::DEFAULT.md,
        nav_pad: S.md,
        nav_gap: 2,
        nav_icon: 16,
        caps_size: Typography::DEFAULT.caption_size as f32,
        caps_above: S.md + 2,
        caps_below: S.xs,
        app_mark: Hub::DEFAULT.icon_box_size,
        view_pad: S.xl,
        toolbar_height: 36,
        round_size: 32,
        crumb_height: 28,
        crumb_pad: S.md - 2,
        crumb_icon: 14,
        switch_pad: S.xs,
        switch_item: 28,
        content_gap: S.lg,
        card_radius: Radius::DEFAULT.lg,
        card_pad: S.sm,
        facts_width: crate::Store::DEFAULT.facts_width,
        fact_height: crate::Store::DEFAULT.fact_row_height,
        head_height: 30,
        row_height: 40,
        row_gap: S.xs,
        row_radius: Hub::DEFAULT.row_radius,
        row_pad: S.md,
        check_size: 18,
        icon_slot: Hub::DEFAULT.icon_box_size,
        list_icon: 26,
        pill_icon: 22,
        date_width: 150,
        size_width: 80,
        small_size: 12.0,
        caption_size: Typography::DEFAULT.caption_size as f32,
        pill_small_height: 32,
        grid_pad: S.lg,
        tile_min_width: 140,
        tile_radius: Hub::DEFAULT.tile_radius,
        tile_pad: S.sm,
        tile_gap: S.md,
        thumb_height: 128,
        grid_icon: 64,
        scrollbar_width: Controls::TRACK_HEIGHT,
        wheel_step: 48.0,
        footer_height: 60,
        pill_height: 32,
        toggle_width: 36,
        toggle_height: 20,
        toggle_knob: 14,
        main_button_pad: S.xl - 2,
        menu_row: 32,
        menu_width: 260,
        name_height: 40,
        name_label: 88,
        name_icon: 16,
        state_tile: 64,
        state_icon: 28,
        state_width: 460,
        confirm_width: 500,
        confirm_pad: S.xl,
        name_max: 255,
        preview_height: 220,
        quick_pad: S.xl,
        preview_keep: 160,
        search_width: 260,
        scope_height: 40,
        search_limit: 500,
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

    /// The cover of the dialog's glass. It floats above other windows and
    /// niri blurs what really lies beneath it (window rule, `xray false`),
    /// which can be anything from black to white: the cover keeps muted
    /// text readable over every grey. Without blur it is the shell's
    /// nearly opaque surface cover. `on_glass` is the palette the text is
    /// drawn in ([`Palette::on_glass`]).
    pub fn cover(on_glass: Palette, blurred: bool) -> u8 {
        let backdrop = if blurred {
            Backdrop::Blurred {
                darkest: 0,
                brightest: u8::MAX,
            }
        } else {
            Backdrop::Unblurred
        };
        glass_alpha(on_glass, backdrop)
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

    /// The window size for niri's bounds (0 = no limit): the default,
    /// shrunk to fit, never under the minimum.
    pub fn size_within(&self, bound_w: i32, bound_h: i32) -> (i32, i32) {
        (
            self.fit(self.width, bound_w, self.min_width),
            self.fit(self.height, bound_h, self.min_height),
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
    fn the_glass_covers_more_without_knowing_what_lies_beneath() {
        for palette in crate::Look::all().map(crate::Look::palette) {
            let floor = if palette.is_light() {
                crate::glass::LIGHT_MIN_ALPHA
            } else {
                crate::glass::DARK_MIN_ALPHA
            };
            let cover = FileDialog::cover(palette.on_glass(), true);
            assert!(cover > floor);
            assert_eq!(
                FileDialog::cover(palette.on_glass(), false),
                crate::chrome::SURFACE_ALPHA
            );
        }
    }

    #[test]
    fn the_size_follows_the_screen() {
        let d = FileDialog::DEFAULT;
        assert_eq!(d.size_within(0, 0), (1200, 820));
        assert_eq!(d.size_within(1366, 700), (1200, 668));
        // 1366×768 under the bar: the whole window with its border.
        assert_eq!(d.chooser_within(1366, 714), (600, 682));
        assert_eq!(d.size_within(500, 300), (640, 420));
    }

    #[test]
    fn the_list_fits_the_default_window() {
        let d = FileDialog::DEFAULT;
        let fixed = d.sidebar_width + 2 * d.pad + d.content_gap + d.facts_width;
        let columns = d.check_size + d.icon_slot + d.date_width + d.size_width;
        assert!(fixed + columns + 4 * d.row_pad < d.width);
        assert!(d.list_icon as i32 <= d.icon_slot);
        assert!((d.grid_icon as i32) < d.thumb_height);
    }

    #[test]
    fn the_title_bar_holds_the_close_button() {
        let d = FileDialog::DEFAULT;
        // Where it lies in every other window, inside the bar
        assert_eq!(d.close_margin, WindowBar::DEFAULT.end);
        assert!(d.close_size < d.title_bar_height);
    }
}
