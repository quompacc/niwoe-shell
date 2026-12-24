//! The password dialog of the polkit agent (`niwoe-polkit-agent`): a glass
//! card in the lock card's language (`LockScreen`): a round cushion with a
//! lock, the title and who confirms, polkit's message, the password pill
//! with its focus ring and button, one line below. Sizes in logical pixels; everything else comes from `LockScreen`.

use crate::{FileDialog, Palette, Spacing};

const S: Spacing = Spacing::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AuthDialog {
    pub card_width: i32,
    /// Between header, message and the password pill.
    pub block_gap: i32,
    pub title_size: f32,
    pub message_size: f32,
    /// Extra room between two lines of the message.
    pub message_line_gap: i32,
    /// The message is cut with "…" after this many lines.
    pub message_max_lines: usize,
    /// The lock in the header's cushion.
    pub header_icon_size: u32,
    /// Cover of the card's glass. Without blur, any translucency lets the
    /// window behind show through sharply: at the shared
    /// [`crate::chrome::SURFACE_ALPHA`] its text stayed readable at about
    /// 1.2:1. A password prompt must not show anything that could pass for
    /// part of it, so the card covers fully; frame and shadow keep the glass.
    pub cover_alpha: u8,
}

impl AuthDialog {
    pub const DEFAULT: AuthDialog = AuthDialog {
        card_width: 480,
        block_gap: S.lg,
        title_size: 18.0,
        message_size: 14.0,
        message_line_gap: S.xs,
        message_max_lines: 3,
        header_icon_size: 22,
        cover_alpha: u8::MAX,
    };
}

impl AuthDialog {
    /// The cover of the glass: like the file dialog's over the compositor's
    /// blur, everything without it. `on_glass` is the palette the text is
    /// drawn in ([`Palette::on_glass`]).
    pub fn cover(&self, on_glass: Palette, blurred: bool) -> u8 {
        if blurred {
            FileDialog::cover(on_glass, true)
        } else {
            self.cover_alpha
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::glass::composite;
    use crate::{contrast_ratio, Color, LockScreen, Palette};

    #[test]
    fn the_dialog_is_a_little_wider_than_the_lock_card() {
        let dialog = AuthDialog::DEFAULT;
        let lock = LockScreen::DEFAULT;
        assert!(dialog.card_width >= lock.card_width);
        assert!(dialog.card_width - 2 * lock.card_padding >= 400);
    }

    #[test]
    fn nothing_behind_the_card_shows_through_in_either_mode() {
        let cover = AuthDialog::DEFAULT.cover_alpha;
        for p in [Palette::DARK, Palette::LIGHT] {
            // Black text on white behind the card: the strongest ghost.
            let over_black = composite(p.surface, Color::rgb(0, 0, 0), cover);
            let over_white = composite(p.surface, Color::rgb(255, 255, 255), cover);
            assert_eq!(contrast_ratio(over_black, over_white), 1.0);
        }
    }

    #[test]
    fn over_blur_the_glass_shows_and_its_text_reads_on_any_wallpaper() {
        for p in [Palette::DARK.on_glass(), Palette::LIGHT.on_glass()] {
            let cover = AuthDialog::DEFAULT.cover(p, true);
            assert!(cover < u8::MAX);
            assert_eq!(AuthDialog::DEFAULT.cover(p, false), u8::MAX);
            for grey in [0, 128, 255] {
                let card = composite(p.surface, Color::rgb(grey, grey, grey), cover);
                assert!(contrast_ratio(p.text_dim, card) >= 4.5, "{grey}");
            }
        }
    }

    #[test]
    fn the_dialogs_text_reads_on_the_covered_card() {
        let cover = AuthDialog::DEFAULT.cover_alpha;
        for p in [Palette::DARK, Palette::LIGHT] {
            let card = composite(p.surface, Color::rgb(128, 128, 128), cover);
            for (role, fg) in [
                ("text", p.text),
                ("text_dim", p.text_dim),
                ("error", p.error),
            ] {
                let ratio = contrast_ratio(fg, card);
                assert!(ratio >= 4.5, "{role}: {ratio:.2}");
            }
            assert!(contrast_ratio(p.accent, card) >= 3.0);
        }
    }
}
