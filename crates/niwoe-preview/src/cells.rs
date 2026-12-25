//! How many cells of the fixed grid a character takes, as terminals count
//! them, and which characters belong to the one before.

/// Cells between two tab stops.
pub const TAB: u32 = 4;

const JOINS: [(u32, u32); 9] = [
    (0x300, 0x36f),
    (0x483, 0x489),
    (0x1ab0, 0x1aff),
    (0x1dc0, 0x1dff),
    (0x200b, 0x200f),
    (0x20d0, 0x20ff),
    (0xfe00, 0xfe0f),
    (0xfe20, 0xfe2f),
    (0x1f3fb, 0x1f3ff),
];

const WIDE: [(u32, u32); 14] = [
    (0x1100, 0x115f),
    (0x231a, 0x231b),
    (0x23e9, 0x23ec),
    (0x2705, 0x2705),
    (0x274c, 0x274e),
    (0x2b50, 0x2b55),
    (0x2e80, 0x303e),
    (0x3041, 0xa4cf),
    (0xac00, 0xd7a3),
    (0xf900, 0xfaff),
    (0xfe30, 0xfe6f),
    (0xff00, 0xff60),
    (0x1f300, 0x1faff),
    (0x20000, 0x3fffd),
];

fn within(table: &[(u32, u32)], c: char) -> bool {
    let c = u32::from(c);
    table.iter().any(|(from, to)| (*from..=*to).contains(&c))
}

/// It is drawn over the character before it: the caret never stands
/// between the two.
pub fn joins(c: char) -> bool {
    u32::from(c) >= 0x300 && within(&JOINS, c)
}

/// Cells of `c` that begins in cell `at`.
pub fn of(c: char, at: u32) -> u32 {
    match c {
        '\t' => TAB - at % TAB,
        _ if u32::from(c) < 0x300 => 1,
        _ if joins(c) => 0,
        _ if within(&WIDE, c) => 2,
        _ => 1,
    }
}

/// Cells of a text that begins in cell 0.
pub fn width(s: &str) -> u32 {
    s.chars().fold(0, |at, c| at + of(c, at))
}

/// The byte of `s` nearest to cell `x`.
pub fn at(s: &str, x: f32) -> usize {
    let mut cell = 0;
    for (i, c) in s.char_indices() {
        let wide = of(c, cell);
        if wide > 0 && x < cell as f32 + wide as f32 / 2.0 {
            return i;
        }
        cell += wide;
    }
    s.len()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn widths_follow_the_grid() {
        assert_eq!(width("Grüße"), 5);
        assert_eq!(width("a\tb"), 5);
        assert_eq!(width("日本"), 4);
        assert_eq!(width("e\u{301}"), 1);
        assert_eq!(at("abc", 1.4), 1);
        assert_eq!(at("abc", 1.6), 2);
        assert_eq!(at("e\u{301}x", 0.9), 3);
        assert_eq!(at("abc", 99.0), 3);
        assert_eq!(at("abc", -5.0), 0);
    }
}
