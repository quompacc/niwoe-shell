//! The bar at the bottom of the screen (DESIGN.md, "Leiste"): one floating
//! island from side to side with the programs as symbols. Its height and
//! its buttons are those of the bar at the top (`Panel`).

use crate::Panel;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taskbar {
    /// To the edge of the screen below it and to both sides.
    pub edge_gap: i32,
    pub radius: i32,
    /// Room above it for its shadow, which falls downwards.
    pub shadow_room: i32,
    /// One program and its symbol.
    pub task_width: i32,
    pub task_icon_size: i32,
    /// The veil on a program stays this far from the bar's edges.
    pub task_inset: i32,
    pub task_radius: i32,
    /// The mark at a button's lower edge: long while its window is active, short while the program only runs, a
    /// dot while it runs on another workspace.
    pub mark_height: i32,
    pub mark_active: i32,
    pub mark_width: i32,
    pub mark_dot: i32,
    /// Between the bar or a screen edge and a card.
    pub card_gap: i32,
    /// The name of a button, above it.
    pub hint_height: i32,
    pub hint_padding: i32,
    pub hint_max_width: i32,
    /// The small picture of a window above its program.
    pub preview_width: i32,
    pub preview_height: i32,
    /// The title over it, with the button that closes the window.
    pub preview_head: i32,
    /// The cross on its button.
    pub preview_close_icon: u32,
    pub preview_close: i32,
    pub preview_padding: i32,
    /// The pointer moves this far before a press becomes a drag.
    pub drag_threshold: i32,
    /// Between windows side by side and around them: a breath, so each is
    /// told from the next.
    pub window_gap: i32,
    /// Between free windows that would open exactly on each other.
    pub cascade: i32,
}

impl Taskbar {
    pub const DEFAULT: Taskbar = Taskbar {
        edge_gap: 6,
        radius: crate::Radius::DEFAULT.lg,
        shadow_room: 16,
        task_inset: 3,
        task_radius: 10,
        mark_active: 24,
        task_width: 46,
        task_icon_size: 24,
        mark_height: 3,
        mark_width: 16,
        mark_dot: 5,
        card_gap: 8,
        hint_height: 32,
        hint_padding: 12,
        hint_max_width: 320,
        preview_width: 192,
        preview_height: 120,
        preview_head: 36,
        preview_close_icon: 16,
        preview_close: 24,
        preview_padding: 8,
        drag_threshold: 8,
        window_gap: 4,
        cascade: 32,
    };

    /// Height of the bar's surface.
    pub const fn surface_height(self) -> i32 {
        self.shadow_room + Panel::DEFAULT.height as i32 + self.edge_gap
    }

    /// The strip windows leave free.
    pub const fn window_reservation(self) -> i32 {
        Panel::DEFAULT.height as i32 + self.edge_gap
    }
}

impl Default for Taskbar {
    fn default() -> Self {
        Self::DEFAULT
    }
}
