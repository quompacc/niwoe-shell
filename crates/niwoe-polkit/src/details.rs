//! polkit's message is untrusted display text from the requesting
//! process. Control characters and invisible formatting (bidi overrides,
//! zero-width marks) are made visible as escapes, so the text cannot hide
//! or reorder parts of what it says. Done once per request, never in the
//! render loop.

/// Replace every character that could hide or reorder text by a visible
/// escape (`\n`, `\t`, `\r`, otherwise `\u{…}`).
pub fn sanitize(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        match c {
            '\n' => out.push_str("\\n"),
            '\t' => out.push_str("\\t"),
            '\r' => out.push_str("\\r"),
            c if niwoe_sys::words::hidden(c) => out.push_str(&format!("\\u{{{:x}}}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_makes_controls_and_bidi_visible() {
        assert_eq!(sanitize("a\nb\tc\rd"), "a\\nb\\tc\\rd");
        assert_eq!(sanitize("x\u{1b}[2Jy"), "x\\u{1b}[2Jy");
        assert_eq!(sanitize("evil\u{202e}txt.sh"), "evil\\u{202e}txt.sh");
        assert_eq!(sanitize("a\u{2066}b\u{200b}c"), "a\\u{2066}b\\u{200b}c");
        assert_eq!(sanitize("/usr/bin/ls -l äöü"), "/usr/bin/ls -l äöü");
    }
}
