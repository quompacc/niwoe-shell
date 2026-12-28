//! Notifications: toasts below the bar and the history behind the bell
//! (DESIGN.md, "Benachrichtigungen"; approved draft, round 3).

use crate::FileDialog;

/// Geometry and behaviour of toasts and the history.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Notifications {
    /// Width of a toast and of the history card.
    pub width: i32,
    /// Gap from the islands' lower edge and from the right screen edge.
    pub edge_gap: i32,
    /// Corner radius of a toast and of the history card.
    pub card_radius: i32,
    pub card_padding: i32,
    /// Vertical gap between the rows of a card and between stacked toasts.
    pub row_gap: i32,
    /// Older toasts slide below the newest one as compact cards.
    pub compact_height: i32,
    pub max_compact: usize,
    /// Round close button in a toast and an entry.
    pub close_size: i32,
    /// Remaining-time bar at the bottom of a toast.
    pub progress_height: i32,
    /// Steps of the remaining-time bar over a toast's lifetime; the bar is
    /// redrawn once per step, not per frame.
    pub progress_steps: u32,
    /// The history: card padding, entry radius and padding, the height of
    /// an entry and of the "Nicht stören" row, the switch, and the tallest
    /// the card may grow.
    pub history_padding: i32,
    pub entry_radius: i32,
    pub entry_padding: i32,
    pub entry_height: i32,
    /// Unread entries and the "Nicht stören" row are backed by the text
    /// colour at this opacity: lighter in the dark mode, darker in the light.
    pub entry_fill_alpha: u8,
    pub dnd_row_height: i32,
    pub switch_width: i32,
    pub switch_height: i32,
    pub history_max_height: i32,
    /// Entries kept in the history; the oldest go first.
    pub history_limit: usize,
    /// Toast lifetime when the sender leaves it to the server.
    pub default_expire_ms: u64,
    /// Unread count badge on the bell.
    pub badge_size: i32,
    /// The picture of a toast (a screenshot, an `image-data` hint): at
    /// most the card's inner width wide and this tall, with this radius.
    pub preview_max_height: i32,
    pub preview_radius: i32,
    /// Action buttons: the height of every button in a dialog, inner padding and the gap between them.
    pub action_height: i32,
    pub action_padding: i32,
    pub action_gap: i32,
    /// At most this many buttons; the rest of a sender's actions are left
    /// out.
    pub max_actions: usize,
}

impl Notifications {
    pub const DEFAULT: Notifications = Notifications {
        width: 384,
        edge_gap: 10,
        card_radius: 20,
        card_padding: 16,
        row_gap: 8,
        compact_height: 64,
        max_compact: 2,
        close_size: 28,
        progress_height: 3,
        progress_steps: 24,
        history_padding: 18,
        entry_radius: 14,
        entry_padding: 12,
        entry_height: 76,
        entry_fill_alpha: 18,
        dnd_row_height: 44,
        switch_width: 36,
        switch_height: 20,
        history_max_height: 560,
        history_limit: 50,
        default_expire_ms: 6_000,
        badge_size: 16,
        preview_max_height: 198,
        preview_radius: 12,
        action_height: FileDialog::DEFAULT.button_height,
        action_padding: 14,
        action_gap: 8,
        max_actions: 3,
    };

    /// Height of the surface that holds the toasts or the history.
    pub const fn surface_height(self) -> i32 {
        self.history_max_height
    }
}

impl Default for Notifications {
    fn default() -> Self {
        Self::DEFAULT
    }
}

#[cfg(test)]
mod tests {
    use super::Notifications;

    #[test]
    fn notification_geometry_matches_the_approved_draft() {
        let n = Notifications::DEFAULT;
        assert_eq!(n.width, 384);
        assert_eq!(n.card_radius, 20);
        assert_eq!(n.edge_gap, crate::Panel::DEFAULT.side_margin as i32);
        // A full toast and the compact ones fit the surface.
        assert!(n.compact_height * (n.max_compact as i32 + 2) < n.surface_height());
    }
}
