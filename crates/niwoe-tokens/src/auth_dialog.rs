//! The password dialog of the polkit agent (`niwoe-polkit-agent`): a glass
//! card in the lock card's language (`LockScreen`): a round cushion with a
//! lock, the title and who confirms, polkit's message, what will run in a
//! quiet box, the password pill with its focus ring and button, one line
//! below. Sizes in logical pixels; everything else comes from `LockScreen`.

use crate::Spacing;

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuthDialog {
    pub card_width: i32,
    /// Between header, message, detail box and the password pill.
    pub block_gap: i32,
    pub title_size: f32,
    pub message_size: f32,
    /// Extra room between two lines of the message.
    pub message_line_gap: i32,
    /// The message is cut with "…" after this many lines.
    pub message_max_lines: usize,
    /// The box with command and action.
    pub detail_padding: i32,
    pub detail_label_size: f32,
    pub detail_value_size: f32,
    pub detail_line_gap: i32,
    /// Between "Befehl" and "Aktion".
    pub detail_section_gap: i32,
    /// The lock in the header's cushion.
    pub header_icon_size: u32,
}

impl AuthDialog {
    pub const DEFAULT: AuthDialog = AuthDialog {
        card_width: 480,
        block_gap: S.lg,
        title_size: 18.0,
        message_size: 14.0,
        message_line_gap: S.xs,
        message_max_lines: 3,
        detail_padding: S.md,
        detail_label_size: 12.0,
        detail_value_size: 14.0,
        detail_line_gap: 2,
        detail_section_gap: S.sm,
        header_icon_size: 22,
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::LockScreen;

    #[test]
    fn the_dialog_is_a_little_wider_than_the_lock_card() {
        let dialog = AuthDialog::DEFAULT;
        let lock = LockScreen::DEFAULT;
        assert!(dialog.card_width >= lock.card_width);
        assert!(dialog.card_width - 2 * lock.card_padding >= 400);
    }
}
