//! Chrome tokens: scrollbar, launcher-overlay and mask opacities — named once
//! so a global look change touches ONE place. Before this, the shell carried a
//! pile of `LAUNCHER_*_ALPHA` / `DIM_ALPHA` magic constants per file.
//!
//! These are plain `u8` opacities applied over the theme's own colours (the
//! colour always comes from `Palette`; only the *opacity* is named here), so
//! they stay theme-agnostic and identical between the light and dark themes.

/// Default composited surface opacity, shared by config and native previews.
// guard:allow: canonical surface opacity definition in niwoe-tokens, not a renderer override.
pub const SURFACE_ALPHA: u8 = 235;

/// Scrollbar track/thumb opacity (drawn over glass).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Scrollbar {
    /// Track (the groove) — uses `Palette::text`.
    pub track_alpha: u8,
    /// Thumb (the draggable bar) — uses `Palette::accent`.
    pub thumb_alpha: u8,
}

impl Scrollbar {
    pub const DEFAULT: Scrollbar = Scrollbar {
        track_alpha: 25,
        thumb_alpha: 180,
    };
}

impl Default for Scrollbar {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Geometry shared by the panel surface and popovers anchored beside it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Panel {
    /// Height of each floating island.
    pub height: u32,
    /// Island corner radius: half the height, a pill.
    pub edge_radius: i32,
    /// Space below the islands, inside the surface, for their shadow.
    pub bottom_gap: u32,
    /// Distance of the outer islands from the screen edges.
    pub side_margin: u32,
    /// Distance of the islands from the top edge.
    pub top_shadow: u32,
    /// Height of the quiet interactive rail inside the panel.
    pub control_height: u32,
    /// Raster size requested for pinned application icons.
    pub app_icon_size: i32,
    /// Compact raster size for system and status-notifier icons.
    pub status_icon_size: i32,
    /// Resting control width for launcher and pinned applications.
    pub control_width: u32,
    pub workspace_overflow_width: u32,
    /// Neutral hover overlay over `Palette::surface_alt`.
    pub hover_alpha: u8,
    pub pressed_alpha: u8,
    /// Focus/running indicator overlay over `Palette::accent`.
    pub active_alpha: u8,
    /// Hairline/group separator over `Palette::text`.
    pub divider_alpha: u8,
    /// Inner padding of an island; the left one starts closer, at the hub
    /// button.
    pub island_padding: i32,
    pub island_padding_start: i32,
    pub clock_padding: i32,
    /// Round hub button at the start of the left island.
    pub hub_button_size: i32,
    /// Workspace pills: height, the dot of an empty workspace, and the
    /// width for windows (`pill_base_width` + `pill_window_step` per window,
    /// up to `pill_max_windows`); the active one is `pill_active_extra`
    /// wider and in the accent.
    pub pill_height: i32,
    pub pill_empty_width: i32,
    pub pill_base_width: i32,
    pub pill_window_step: i32,
    pub pill_max_windows: i32,
    pub pill_active_extra: i32,
    /// Horizontal room around each pill, which is the click target.
    pub pill_padding: i32,
    /// Opacity of the pills of inactive workspaces, with and without windows.
    pub pill_occupied_alpha: u8,
    pub pill_empty_alpha: u8,
    /// Longest title of the active window before it is cut.
    pub title_max_width: i32,
    /// Light edge along the top inside of an island (over white).
    pub island_highlight_alpha: u8,
}

impl Panel {
    pub const DEFAULT: Panel = Panel {
        height: 44,
        edge_radius: 22,
        // Room for the islands' shadow (`Elevation::ISLAND`, 8 px drop
        // plus 24 px fade); windows still start right below the islands.
        bottom_gap: 32,
        side_margin: 10,
        top_shadow: 10,
        control_height: 32,
        app_icon_size: 22,
        status_icon_size: 22,
        control_width: 40,
        workspace_overflow_width: 32,
        hover_alpha: 30,
        pressed_alpha: 60,
        active_alpha: 20,
        divider_alpha: 46,
        island_padding: 14,
        island_padding_start: 4,
        clock_padding: 20,
        hub_button_size: 36,
        pill_height: 8,
        pill_empty_width: 8,
        pill_base_width: 12,
        pill_window_step: 6,
        pill_max_windows: 4,
        pill_active_extra: 12,
        pill_padding: 4,
        pill_occupied_alpha: 115,
        pill_empty_alpha: 56,
        title_max_width: 320,
        island_highlight_alpha: 20,
    };

    pub const fn surface_height(self) -> u32 {
        self.top_shadow + self.height + self.bottom_gap
    }

    /// Logical space reserved at the top edge for normal windows: down to
    /// the islands' lower edge; niri adds its own gap.
    pub const fn window_reservation(self) -> u32 {
        self.top_shadow + self.height
    }

    /// Width of a workspace pill with `windows` windows.
    pub fn pill_width(self, windows: u8, active: bool) -> i32 {
        let windows = i32::from(windows).min(self.pill_max_windows);
        match (active, windows) {
            (false, 0) => self.pill_empty_width,
            (false, n) => self.pill_base_width + self.pill_window_step * n,
            (true, n) => {
                self.pill_base_width + self.pill_window_step * n.max(1) + self.pill_active_extra
            }
        }
    }
}

impl Default for Panel {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Geometry for the calendar popup anchored to the panel's right edge.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Calendar {
    pub width: i32,
    pub height: i32,
    pub columns: i32,
    pub rows: i32,
    pub weekday_height: i32,
    pub weekday_gap: i32,
    pub cell_gap: i32,
    pub today_inset: i32,
}

impl Calendar {
    pub const DEFAULT: Calendar = Calendar {
        width: 384,
        height: 356,
        columns: 7,
        rows: 6,
        weekday_height: 24,
        weekday_gap: 8,
        cell_gap: 4,
        today_inset: 3,
    };
}

impl Default for Calendar {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Geometry for the compact 3x3 workspace switcher popup.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceSwitcher {
    pub footer_height: i32,
    pub line_height: i32,
    pub navigation_height: i32,
    pub width: i32,
    pub height: i32,
    pub columns: i32,
    pub rows: i32,
    pub tile_gap: i32,
    pub tile_pad: i32,
    pub occupied_dot_size: i32,
}

impl WorkspaceSwitcher {
    pub const DEFAULT: WorkspaceSwitcher = WorkspaceSwitcher {
        footer_height: 144,
        line_height: 18,
        navigation_height: 32,
        width: 320,
        height: 392,
        columns: 3,
        rows: 3,
        tile_gap: 10,
        tile_pad: 10,
        occupied_dot_size: 6,
    };
}

impl Default for WorkspaceSwitcher {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Geometry for compositor-owned server-side window decorations.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindowChrome {
    pub titlebar_height: i32,
    pub button_width: i32,
    pub button_icon_size: u32,
    pub button_icon_stroke: f32,
    pub button_hover_inset: i32,
    pub button_hover_radius: f32,
    pub separator_height: i32,
    pub resize_handle: i32,
}

impl WindowChrome {
    pub const DEFAULT: WindowChrome = WindowChrome {
        titlebar_height: 0,
        button_width: 38,
        button_icon_size: 13,
        button_icon_stroke: 1.25,
        button_hover_inset: 3,
        button_hover_radius: crate::Radius::DEFAULT.sm as f32,
        separator_height: 1,
        resize_handle: 8,
    };
}

impl Default for WindowChrome {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Launcher surface-overlay opacities (each applied over a `Palette` colour).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Launcher {
    /// Canonical launcher surface width in logical pixels.
    pub width: i32,
    /// Canonical launcher surface height in logical pixels.
    pub height: i32,
    /// Gap between the launcher and the panel reservation.
    pub panel_gap: i32,
    /// Raster size requested for application icons in logical pixels.
    pub app_icon_size: i32,
    pub header_height: i32,
    pub footer_height: i32,
    pub sidebar_width: i32,
    pub outer_pad: i32,
    pub content_pad: i32,
    pub search_height: i32,
    pub sidebar_heading_height: i32,
    pub favorite_row_height: i32,
    pub app_heading_height: i32,
    pub app_card_height: i32,
    pub grid_gap: i32,
    pub grid_columns: i32,
    pub footer_button_size: i32,
    pub footer_button_gap: i32,
    /// Outer band behind the grid (0 = fully transparent: the compositor glass shows).
    pub band_alpha: u8,
    /// Resting cell background (0 = transparent).
    pub cell_alpha: u8,
    /// Hovered cell overlay (over `Palette::surface`).
    pub hover_alpha: u8,
    /// Selected cell overlay over the neutral `surface_alt` colour.
    pub selected_alpha: u8,
    /// Search-field fill (over `Palette::surface`).
    pub search_field_alpha: u8,
    /// Quiet accent hairline while the launcher search owns keyboard focus.
    pub search_focus_alpha: u8,
    /// Bento accent strip (over `Palette::accent`).
    pub bento_accent_alpha: u8,
    /// Power button when "armed" (over `Palette::error`).
    pub power_armed_alpha: u8,
    /// Section divider hairline (over `Palette::accent`).
    pub divider_alpha: u8,
}

impl Launcher {
    /// Search-only launcher; Settings retains its independent larger viewport.
    pub const SEARCH: Launcher = Launcher {
        width: 640,
        height: 480,
        header_height: 96,
        footer_height: 40,
        app_card_height: 56,
        grid_gap: 4,
        grid_columns: 1,
        sidebar_width: 0,
        content_pad: 16,
        app_heading_height: 0,
        ..Self::DEFAULT
    };

    /// Shared outer geometry for Hub overview and its inline search state.
    pub const HUB: Launcher = Launcher {
        width: crate::Hub::DEFAULT.width,
        height: crate::Hub::DEFAULT.height,
        header_height: 104,
        footer_height: 48,
        app_card_height: 60,
        grid_gap: 4,
        grid_columns: 1,
        sidebar_width: 0,
        content_pad: 24,
        app_heading_height: 0,
        ..Self::DEFAULT
    };

    pub const DEFAULT: Launcher = Launcher {
        width: 880,
        height: 620,
        panel_gap: 2,
        app_icon_size: 32,
        header_height: 76,
        footer_height: 64,
        sidebar_width: 224,
        outer_pad: 16,
        content_pad: 24,
        search_height: 44,
        sidebar_heading_height: 36,
        favorite_row_height: 48,
        app_heading_height: 56,
        app_card_height: 68,
        grid_gap: 8,
        grid_columns: 2,
        footer_button_size: 36,
        footer_button_gap: 4,
        band_alpha: 0,
        cell_alpha: 0,
        hover_alpha: 42,
        selected_alpha: 56,
        search_field_alpha: 24,
        search_focus_alpha: 52,
        bento_accent_alpha: 105,
        power_armed_alpha: 46,
        divider_alpha: 44,
    };
}

impl Default for Launcher {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Geometry for the persistent power controls in the native greeter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Greeter {
    pub power_button_width: i32,
    pub power_button_height: i32,
    pub power_button_gap: i32,
    pub power_button_edge_pad: i32,
    pub power_button_label_size: u32,
    pub power_button_border_width: u32,
    pub power_button_emphasis_border_width: u32,
}

impl Greeter {
    pub const DEFAULT: Greeter = Greeter {
        power_button_width: 96,
        power_button_height: 32,
        power_button_gap: 10,
        power_button_edge_pad: 24,
        power_button_label_size: 13,
        power_button_border_width: 1,
        power_button_emphasis_border_width: 2,
    };
}

impl Default for Greeter {
    fn default() -> Self {
        Self::DEFAULT
    }
}

pub use crate::settings::Settings;

/// Geometry for the compact system-controls popover.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuickSettings {
    /// The card (approved draft, round 5); the height follows from the
    /// sections below.
    pub width: i32,
    pub height: i32,
    pub panel_gap: i32,
    pub padding: i32,
    pub section_gap: i32,
    /// A section heading ("TON") and the room below it.
    pub label_height: i32,
    pub label_gap: i32,
    /// The volume pill.
    pub slider_row_height: i32,
    pub slider_height: i32,
    pub slider_thumb_size: i32,
    /// Connection tiles, two per row, at most two rows.
    pub tile_height: i32,
    pub tile_gap: i32,
    pub tile_rows: i32,
    pub tile_padding: i32,
    /// The square behind a tile's or row's symbol.
    pub icon_box_size: i32,
    pub icon_box_radius: i32,
    pub icon_size: i32,
    /// The workspace row and the session tiles.
    pub row_height: i32,
    pub session_height: i32,
}

impl QuickSettings {
    pub const DEFAULT: QuickSettings = {
        let mut q = QuickSettings {
            width: 380,
            height: 0,
            panel_gap: 2,
            padding: 20,
            section_gap: 20,
            label_height: 16,
            label_gap: 12,
            slider_row_height: 44,
            slider_height: 6,
            slider_thumb_size: crate::Controls::THUMB_SIZE,
            tile_height: 64,
            tile_gap: 8,
            tile_rows: 2,
            tile_padding: 12,
            icon_box_size: 36,
            icon_box_radius: 10,
            icon_size: 20,
            row_height: 52,
            session_height: 76,
        };
        q.height = q.content_height();
        q
    };

    /// Padding, sound, connections, workspace, session, padding; the
    /// surface fits the most tile rows.
    pub const fn content_height(self) -> i32 {
        self.height_for(self.tile_rows)
    }

    /// The card's height with `rows` rows of connection tiles.
    pub const fn height_for(self, rows: i32) -> i32 {
        let label = self.label_height + self.label_gap;
        let tiles = rows * self.tile_height + (rows - 1) * self.tile_gap;
        2 * self.padding
            + label
            + self.slider_row_height
            + label
            + tiles
            + self.row_height
            + label
            + self.session_height
            + 3 * self.section_gap
    }
}

impl Default for QuickSettings {
    fn default() -> Self {
        Self::DEFAULT
    }
}

/// Dimming mask opacity (e.g. the region picker darkens the screen behind it).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Mask {
    pub dim_alpha: u8,
}

impl Mask {
    pub const DEFAULT: Mask = Mask { dim_alpha: 160 };
}

impl Default for Mask {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn defaults_locked() {
        // Changing these is fine — but it WILL move the look everywhere they
        // are used, so the change is deliberate and visible in one diff.
        assert_eq!(Scrollbar::DEFAULT.track_alpha, 25);
        assert_eq!(Scrollbar::DEFAULT.thumb_alpha, 180);
        assert_eq!(Launcher::DEFAULT.hover_alpha, 42);
        assert_eq!(Launcher::DEFAULT.width, 880);
        assert_eq!(Launcher::DEFAULT.height, 620);
        assert_eq!(Launcher::DEFAULT.panel_gap, 2);
        assert_eq!(Launcher::DEFAULT.app_icon_size, 32);
        assert_eq!(Launcher::DEFAULT.sidebar_width, 224);
        assert_eq!(Launcher::DEFAULT.grid_columns, 2);
        assert_eq!(Panel::DEFAULT.surface_height(), 86);
        assert_eq!(Panel::DEFAULT.window_reservation(), 54);
        // The approved draft: active with two windows 36, one window 18,
        // empty 8.
        assert_eq!(Panel::DEFAULT.pill_width(2, true), 36);
        assert_eq!(Panel::DEFAULT.pill_width(1, false), 18);
        assert_eq!(Panel::DEFAULT.pill_width(0, false), 8);
        assert_eq!(Panel::DEFAULT.control_height, 32);
        assert_eq!(Panel::DEFAULT.app_icon_size, 22);
        assert_eq!(Panel::DEFAULT.status_icon_size, 22);
        assert_eq!(Calendar::DEFAULT.width, 384);
        assert_eq!(Calendar::DEFAULT.height, 356);
        assert_eq!(Calendar::DEFAULT.columns, 7);
        assert_eq!(Calendar::DEFAULT.rows, 6);
        assert_eq!(WorkspaceSwitcher::DEFAULT.width, 320);
        assert_eq!(WorkspaceSwitcher::DEFAULT.height, 392);
        assert_eq!(WorkspaceSwitcher::DEFAULT.columns, 3);
        assert_eq!(WorkspaceSwitcher::DEFAULT.rows, 3);
        assert_eq!(WorkspaceSwitcher::DEFAULT.tile_pad, 10);
        assert_eq!(WorkspaceSwitcher::DEFAULT.occupied_dot_size, 6);
        assert_eq!(WindowChrome::DEFAULT.titlebar_height, 0);
        assert_eq!(WindowChrome::DEFAULT.button_width, 38);
        assert_eq!(WindowChrome::DEFAULT.button_icon_size, 13);
        assert_eq!(WindowChrome::DEFAULT.separator_height, 1);
        assert_eq!(Launcher::DEFAULT.selected_alpha, 56);
        assert_eq!(Launcher::DEFAULT.search_focus_alpha, 52);
        assert_eq!(Launcher::DEFAULT.divider_alpha, 44);
        assert_eq!(Greeter::DEFAULT.power_button_width, 96);
        assert_eq!(Greeter::DEFAULT.power_button_height, 32);
        assert_eq!(Greeter::DEFAULT.power_button_gap, 10);
        assert_eq!(Greeter::DEFAULT.power_button_edge_pad, 24);
        // The settings head holds the search pill and the title (Round 5).
        let s = Settings::DEFAULT;
        assert!(
            crate::Spacing::DEFAULT.xl + s.search_height + s.header_gap + s.heading_height
                <= s.header_height
        );
        assert_eq!(
            Settings::DEFAULT.sidebar_width,
            Launcher::DEFAULT.sidebar_width
        );
        assert_eq!(Settings::DEFAULT.sidebar_content_pad, 16);
        assert_eq!(Settings::DEFAULT.sidebar_back_height, 32);
        assert_eq!(Settings::DEFAULT.sidebar_brand_height, 48);
        assert_eq!(Settings::DEFAULT.heading_height, 32);
        assert_eq!(Settings::DEFAULT.sidebar_row_inset, 8);
        assert_eq!(Settings::DEFAULT.display_identity_height, 112);
        assert_eq!(Settings::DEFAULT.display_control_height, 64);
        assert_eq!(Settings::DEFAULT.card_alpha, 255);
        assert_eq!(Settings::DEFAULT.sidebar_alpha, 255);
        assert_eq!(
            Settings::DEFAULT.divider_alpha,
            Launcher::DEFAULT.divider_alpha
        );
        assert_eq!(Mask::DEFAULT.dim_alpha, 160);
        assert_eq!(QuickSettings::DEFAULT.width, 380);
        assert_eq!(QuickSettings::DEFAULT.height, 492);
        assert_eq!(QuickSettings::DEFAULT.slider_thumb_size, 16);
    }

    #[test]
    fn defaults_via_default_trait_match_consts() {
        assert_eq!(Scrollbar::default(), Scrollbar::DEFAULT);
        assert_eq!(Calendar::default(), Calendar::DEFAULT);
        assert_eq!(Launcher::default(), Launcher::DEFAULT);
        assert_eq!(Greeter::default(), Greeter::DEFAULT);
        assert_eq!(Settings::default(), Settings::DEFAULT);
        assert_eq!(Mask::default(), Mask::DEFAULT);
    }
}
