//! The flat taskbar of the compact layout (DESIGN.md, "Kompakt"): edge to
//! edge at the bottom, square, programs as symbols only.

use crate::{glass_alpha_from, Backdrop, ControlCenter, Palette, StartMenu};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Taskbar {
    pub height: i32,
    /// The button of the start menu, in the corner.
    pub start_width: i32,
    /// One program and its symbol.
    pub task_width: i32,
    pub task_icon_size: i32,
    /// The mark at a button's lower edge: as wide as the button while it is
    /// active or its window is open, short while the program only runs, a
    /// dot while it runs on another workspace.
    pub mark_height: i32,
    pub mark_width: i32,
    pub mark_dot: i32,
    /// Bell and session.
    pub control_width: i32,
    pub clock_padding: i32,
    /// The time; the date stands before it, `clock_gap` away.
    pub clock_size: i32,
    pub clock_gap: i32,
    /// Between the bar or a screen edge and a card.
    pub card_gap: i32,
    /// The name of a button, above it.
    pub hint_height: i32,
    pub hint_padding: i32,
    pub hint_max_width: i32,
    /// The pointer moves this far before a press becomes a drag.
    pub drag_threshold: i32,
    /// Between windows side by side and around them: a breath, so each is
    /// told from the next.
    pub window_gap: i32,
    /// Between free windows that would open exactly on each other.
    pub cascade: i32,
    /// Design cover of the bar's glass. Thinner than the cards': the bar
    /// carries little text, and only its own strip lies behind it.
    pub glass_dark: u8,
    pub glass_light: u8,
}

impl Taskbar {
    pub const DEFAULT: Taskbar = Taskbar {
        height: 44,
        start_width: 52,
        task_width: 46,
        task_icon_size: 24,
        mark_height: 3,
        mark_width: 16,
        mark_dot: 5,
        control_width: 40,
        clock_padding: 16,
        clock_size: 17,
        clock_gap: 10,
        card_gap: 8,
        hint_height: 32,
        hint_padding: 12,
        hint_max_width: 320,
        drag_threshold: 8,
        window_gap: 4,
        cascade: 32,
        glass_dark: 112,
        glass_light: 84,
    };

    /// The cover of the bar's glass over `backdrop`; more than designed
    /// where text would be hard to read.
    pub fn glass_alpha(self, palette: Palette, backdrop: Backdrop) -> u8 {
        let floor = if palette.is_light() {
            self.glass_light
        } else {
            self.glass_dark
        };
        glass_alpha_from(palette, backdrop, floor)
    }

    /// The start menu on a `width` x `height` monitor: in the corner, right
    /// on its button. x, y, w, h.
    pub fn hub_rect(self, width: u32, height: u32) -> (i32, i32, u32, u32) {
        let w = StartMenu::DEFAULT.width.min(width as i32).max(1);
        let h = StartMenu::DEFAULT
            .height
            .min(height as i32 - self.height)
            .max(1);
        let y = (height as i32 - self.height - h).max(0);
        (0, y, w as u32, h as u32)
    }

    /// The settings and the store: in the middle of the room above the bar.
    pub fn settings_rect(self, width: u32, height: u32) -> (i32, i32, u32, u32) {
        let (room_w, room_h) = self.room(width, height);
        let c = ControlCenter::DEFAULT;
        let w = c.card_max_width.min(room_w);
        let h = c.card_max_height.min(room_h);
        let x = (width as i32 - w).max(0) / 2;
        let y = (height as i32 - self.height - h).max(0) / 2;
        (x, y, w as u32, h as u32)
    }

    fn room(self, width: u32, height: u32) -> (i32, i32) {
        (
            (width as i32 - 2 * self.card_gap).max(1),
            (height as i32 - self.height - 2 * self.card_gap).max(1),
        )
    }
}

impl Default for Taskbar {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_is_thinner_glass_than_the_cards_but_never_unreadable() {
        let t = Taskbar::DEFAULT;
        for (palette, kind, unkind) in [(Palette::DARK, 20, 250), (Palette::LIGHT, 200, 10)] {
            let palette = palette.on_glass();
            let over = |grey| Backdrop::Blurred {
                darkest: grey,
                brightest: grey,
            };
            let bar = t.glass_alpha(palette, over(kind));
            assert!(bar < crate::glass_alpha(palette, over(kind)));
            assert!(bar < t.glass_alpha(palette, over(unkind)));
        }
        let closed = Palette::LIGHT_CONTRAST;
        assert_eq!(t.glass_alpha(closed, Backdrop::Unblurred), u8::MAX);
    }

    #[test]
    fn cards_stay_on_the_monitor_and_above_the_bar() {
        let t = Taskbar::DEFAULT;
        for (w, h) in [(1280, 720), (1280, 800), (1920, 1080), (3840, 2160)] {
            let (x, y, cw, ch) = t.settings_rect(w, h);
            assert!(x >= t.card_gap && y >= t.card_gap, "{w}x{h}");
            assert!(x + cw as i32 + t.card_gap <= w as i32);
            assert!(y + ch as i32 + t.card_gap <= h as i32 - t.height);
            // The start menu stands on the bar, in the corner.
            let (x, y, cw, ch) = t.hub_rect(w, h);
            assert!(x == 0 && y >= 0 && cw <= w, "{w}x{h}");
            assert_eq!(y + ch as i32, h as i32 - t.height);
        }
        let (x, y, w, h) = t.hub_rect(0, 0);
        assert!(x >= 0 && y >= 0 && w >= 1 && h >= 1);
    }
}
