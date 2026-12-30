//! Plain text from untrusted sources: hidden characters, whitespace, length.

/// Control characters and invisible characters that can reorder, hide or
/// fake text: bidi overrides and isolates (U+202E), zero-width characters,
/// soft hyphen, BOM, invisible fillers, tag characters.
pub(super) fn is_hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00AD}'
                | '\u{034F}'
                | '\u{061C}'
                | '\u{115F}'
                | '\u{1160}'
                | '\u{17B4}'
                | '\u{17B5}'
                | '\u{180B}'..='\u{180F}'
                | '\u{200B}'..='\u{200F}'
                | '\u{202A}'..='\u{202E}'
                | '\u{2060}'..='\u{206F}'
                | '\u{3164}'
                | '\u{FE00}'..='\u{FE0E}'
                | '\u{FEFF}'
                | '\u{FFA0}'
                | '\u{FFF9}'..='\u{FFFB}'
                | '\u{1BCA0}'..='\u{1BCA3}'
                | '\u{1D173}'..='\u{1D17A}'
                | '\u{E0000}'..='\u{E0FFF}'
        )
}

/// Strips control characters, bidi overrides/isolates and zero-width
/// characters, collapses whitespace, limits length.
///
/// Line breaks and tabs count as whitespace, so the result is one line. When
/// the text is cut, the last kept character is replaced by an ellipsis.
pub fn clean_text(raw: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(raw.len().min(max_chars.saturating_mul(4)));
    let mut count = 0;
    let mut pending_space = false;
    for c in raw.chars() {
        // Whitespace controls separate words; other hidden characters vanish.
        if c.is_whitespace() {
            pending_space = count > 0;
            continue;
        }
        if is_hidden(c) {
            continue;
        }
        let needed = if pending_space { 2 } else { 1 };
        if count + needed > max_chars {
            if max_chars > 0 {
                while count >= max_chars {
                    out.pop();
                    count -= 1;
                }
                out.push('…');
            }
            return out;
        }
        if pending_space {
            out.push(' ');
            count += 1;
            pending_space = false;
        }
        out.push(c);
        count += 1;
    }
    out
}

/// Like [`clean_text`] for text of several lines (a quoted message): line
/// breaks are kept (CRLF and CR become LF), tabs too; other hidden
/// characters vanish. Whitespace is not collapsed. At most `max_chars`
/// characters are kept; nothing is added when the text is cut.
pub fn clean_lines(raw: &str, max_chars: usize) -> String {
    let mut out = String::with_capacity(raw.len().min(max_chars.saturating_mul(4)));
    let mut count = 0;
    let mut chars = raw.chars().peekable();
    while let Some(c) = chars.next() {
        if count >= max_chars {
            break;
        }
        let keep = match c {
            '\r' => {
                if chars.peek() == Some(&'\n') {
                    chars.next();
                }
                Some('\n')
            }
            '\n' | '\t' => Some(c),
            // Line and paragraph separators would split a quote line.
            '\u{2028}' | '\u{2029}' => Some('\n'),
            c if is_hidden(c) => None,
            c => Some(c),
        };
        if let Some(c) = keep {
            out.push(c);
            count += 1;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_keep_their_breaks_but_lose_hidden_characters() {
        assert_eq!(clean_lines("a\r\nb\rc\nd\te", 100), "a\nb\nc\nd\te");
        assert_eq!(clean_lines("x\u{202E}y\u{0}z\u{200B}", 100), "xyz");
        assert_eq!(clean_lines("a\u{2028}b", 100), "a\nb");
        assert_eq!(clean_lines("abcdef", 3), "abc");
        assert_eq!(clean_lines("  two  spaces ", 100), "  two  spaces ");
    }

    #[test]
    fn hidden_characters_and_whitespace() {
        assert_eq!(clean_text("  a\r\n\tb\u{0}c  ", 100), "a bc");
        assert_eq!(clean_text("Pay\u{202E}lapyap\u{202C}", 100), "Paylapyap");
        assert_eq!(clean_text("zero\u{200B}width\u{FEFF}", 100), "zerowidth");
        assert_eq!(clean_text("a\u{2028}b\u{00A0}c", 100), "a b c");
        assert_eq!(clean_text("\u{3164}\u{115F}", 100), "");
        assert_eq!(clean_text("Grüße, 日本", 100), "Grüße, 日本");
    }

    #[test]
    fn length_limit() {
        assert_eq!(clean_text("abcdef", 6), "abcdef");
        assert_eq!(clean_text("abcdefg", 6), "abcde…");
        assert_eq!(clean_text("abc def", 4), "abc…");
        assert_eq!(clean_text("abcd ef", 4), "abc…");
        assert_eq!(clean_text("abc", 0), "");
        assert_eq!(clean_text("äöüß", 2), "ä…");
    }
}
