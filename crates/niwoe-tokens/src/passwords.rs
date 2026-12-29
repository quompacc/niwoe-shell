//! The password manager (`niwoe-passwords`, approved draft
//! "Passwortmanager", 29.12.2026). Sizes in logical pixels; colours come
//! from the palette and from [`crate::FileDialog`]'s fills on glass.
//!
//! guard:allow-file: the one place that defines the grounds of the letters.

use crate::{Color, Radius, Spacing, Typography, WindowBar};

const S: Spacing = Spacing::DEFAULT;
const B: WindowBar = WindowBar::DEFAULT;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Passwords {
    /// The size it asks for and the smallest it works at.
    pub width: i32,
    pub height: i32,
    pub min_width: i32,
    pub min_height: i32,
    /// The column with search, folders and entries, and "Sperren" below.
    pub side: i32,
    pub side_pad: i32,
    pub search: i32,
    pub row: i32,
    pub row_pad: i32,
    pub indent: i32,
    pub head: i32,
    pub button: i32,
    pub button_icon: u32,
    pub icon: u32,
    pub radius: i32,
    pub text: f32,
    pub small: f32,
    pub title: f32,
    /// An entry: room around it, its sign, its cards and their lines.
    pub pad: i32,
    pub gap: i32,
    pub sign: i32,
    pub sign_radius: i32,
    pub caption: i32,
    pub card_radius: i32,
    pub card_pad: i32,
    pub line: i32,
    /// The names of the lines, and where these have little room.
    pub label: i32,
    pub label_small: i32,
    /// The one-time code, the ring that counts it down, the seconds beside
    /// it; from `last` on in the colour of a warning.
    pub code: f32,
    pub ring: f32,
    pub ring_width: f32,
    pub seconds: i32,
    pub last: u64,
    /// The facts at the right, and the least the lines keep beside them:
    /// else the facts go below.
    pub facts: i32,
    pub lines_min: i32,
    pub fact: i32,
    /// Entries in a list.
    pub item: i32,
    pub item_sign: i32,
    /// The card that opens a database.
    pub unlock: i32,
    pub field: i32,
    pub choice: i32,
    pub ok: i32,
    pub ok_pad: i32,
    /// The form of an entry: how wide at most, a field in a line, the least
    /// lines of the note and the most folders in the list.
    pub form_max: i32,
    pub input: i32,
    pub note_lines: usize,
    pub choices: usize,
    /// A sheet before the window, and how much that hides of it.
    pub sheet: i32,
    pub veil: u8,
    /// The card for a new database, and the room of a value in it with
    /// the buttons beside that.
    pub make: i32,
    pub value: i32,
    /// From this width on the head has room for "Change master password".
    pub rekey_from: i32,
    pub track: i32,
    pub knob: i32,
    /// The word at the lower edge, and how long it stays (milliseconds).
    pub toast: i32,
    pub told: u64,
    pub scrollbar: i32,
    pub scrollbar_min: i32,
    pub wheel: f64,
}

impl Passwords {
    pub const DEFAULT: Passwords = Passwords {
        width: 1320,
        height: 760,
        min_width: 644,
        min_height: 494,
        side: 264,
        side_pad: S.sm,
        search: 36,
        row: 32,
        row_pad: 10,
        indent: S.xl,
        head: B.height,
        button: B.button,
        button_icon: B.icon,
        icon: 16,
        radius: Radius::DEFAULT.md,
        text: Typography::DEFAULT.body_size as f32,
        small: Typography::DEFAULT.caption_size as f32,
        title: Typography::DEFAULT.display_size as f32,
        pad: 20,
        gap: 18,
        sign: 48,
        sign_radius: Radius::DEFAULT.lg,
        caption: 22,
        card_radius: Radius::DEFAULT.lg,
        card_pad: S.lg,
        line: 46,
        label: 150,
        label_small: 118,
        code: 18.0,
        ring: 16.0,
        ring_width: 3.0,
        seconds: 34,
        last: 5,
        facts: 280,
        lines_min: 420,
        fact: 32,
        item: 52,
        item_sign: 32,
        unlock: 400,
        field: 40,
        choice: 56,
        ok: 36,
        ok_pad: 18,
        form_max: 760,
        input: 32,
        note_lines: 5,
        choices: 6,
        sheet: 440,
        veil: 170,
        make: 520,
        value: 220,
        rekey_from: 900,
        track: 4,
        knob: 14,
        toast: 40,
        told: 3000,
        scrollbar: 6,
        scrollbar_min: 32,
        wheel: 60.0,
    };

    /// Grounds of the letter that stands for an entry; white is read on
    /// each of them.
    pub const SIGNS: [Color; 6] = [
        Color::rgb(0x2f, 0x63, 0xb8),
        Color::rgb(0x5b, 0x64, 0x75),
        Color::rgb(0x8a, 0x4b, 0x2a),
        Color::rgb(0x2c, 0x6e, 0x63),
        Color::rgb(0x7a, 0x43, 0x8c),
        Color::rgb(0x9a, 0x3b, 0x52),
    ];
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{contrast_ratio, Palette};

    #[test]
    fn letters_are_read_and_the_smallest_window_holds_the_lines() {
        for ground in Passwords::SIGNS {
            assert!(contrast_ratio(Palette::TEXT_ON_DARK, ground) >= 4.5);
        }
        let m = Passwords::DEFAULT;
        let room = m.min_width - m.side - 2 * m.pad - 2 * m.card_pad;
        assert!(room - m.label_small - 2 * m.button >= 120);
        assert!(m.width - m.side - 3 * m.pad - m.facts >= m.lines_min);
        assert!(m.unlock + 2 * m.pad < m.min_width);
    }
}
