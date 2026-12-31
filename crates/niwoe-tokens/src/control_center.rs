//! The window of the settings and the store: its size and navigation.

use crate::{Radius, Spacing};

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ControlCenter {
    pub canvas_min_width: u32,
    pub canvas_min_height: u32,
    pub sidebar_width: i32,
    pub outer_pad: i32,
    pub card_gap: i32,
    pub card_pad: i32,
    /// The navigation on the window's left: groups with a
    /// caps heading, one row per page.
    pub nav_pad_x: i32,
    pub nav_pad_y: i32,
    pub nav_heading_height: i32,
    pub nav_group_gap: i32,
    pub nav_item_height: i32,
    pub nav_item_min_height: i32,
    pub nav_item_gap: i32,
    pub nav_item_pad: i32,
    pub nav_item_radius: i32,
    /// The window of the settings and the store when it first opens; less
    /// on a small monitor.
    pub window_width: u32,
    pub window_height: u32,
}

impl ControlCenter {
    pub const DEFAULT: ControlCenter = ControlCenter {
        canvas_min_width: 1040,
        canvas_min_height: 700,
        sidebar_width: 216,
        outer_pad: 24,
        card_gap: 16,
        card_pad: 20,
        nav_pad_x: S.sm,
        nav_pad_y: S.md + 2,
        nav_heading_height: 24,
        nav_group_gap: S.md + 2,
        nav_item_height: 32,
        nav_item_min_height: 24,
        nav_item_gap: 0,
        nav_item_pad: 10,
        nav_item_radius: Radius::DEFAULT.md,
        window_width: 1200,
        window_height: 820,
    };

    /// The size a window's page is laid out in, for painting and pointing
    /// alike. A window below the least size shows its page smaller, in the
    /// same proportions.
    pub fn canvas_size(self, width: u32, height: u32) -> (u32, u32) {
        let short = |least: u32, has: u32| f64::from(least) / f64::from(has.max(1));
        let by = short(self.canvas_min_width, width)
            .max(short(self.canvas_min_height, height))
            .max(1.0);
        let side = |v: u32, least: u32| ((f64::from(v) * by).round() as u32).max(least);
        (
            side(width, self.canvas_min_width),
            side(height, self.canvas_min_height),
        )
    }
}

impl Default for ControlCenter {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::ControlCenter;

    #[test]
    fn the_window_opens_with_room_for_its_pages() {
        let c = ControlCenter::DEFAULT;
        let size = (c.window_width, c.window_height);
        assert_eq!(c.canvas_size(size.0, size.1), size);
        let least = (c.canvas_min_width, c.canvas_min_height);
        assert_eq!(c.canvas_size(least.0 / 2, least.1 / 2), least);
        // Too low: wider than the least, so nothing is squeezed.
        assert_eq!(c.canvas_size(1040, 350), (2080, 700));
    }
}
