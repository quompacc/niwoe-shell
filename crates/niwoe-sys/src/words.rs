//! Words of strangers: which characters hide something, and what a package
//! may be called. In one place, so that no program is less careful.

/// Control characters, and those nobody sees: they could turn a text
/// around or hide a part of it.
pub fn hidden(c: char) -> bool {
    c.is_control()
        || matches!(
            c,
            '\u{00ad}'
                | '\u{061c}'
                | '\u{180e}'
                | '\u{200b}'..='\u{200f}'
                | '\u{2028}'..='\u{202e}'
                | '\u{2060}'..='\u{206f}'
                | '\u{feff}'
                | '\u{fff9}'..='\u{fffb}'
        )
}

/// A text of strangers in one line without what hides or turns it. The
/// joiners stay: some scripts and many emoji are written with them.
pub fn shown(text: &str) -> String {
    let joiner = |c| matches!(c, '\u{200c}' | '\u{200d}');
    text.chars()
        .filter(|c| c.is_control() || joiner(*c) || !hidden(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect()
}

/// The longest name of a package.
pub const PACKAGE_LEN: usize = 96;

/// A name the package service accepts: ASCII letters and digits plus
/// `@ + - . _`, starting with a letter or digit, no package file.
pub fn package(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= PACKAGE_LEN
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'+' | b'-' | b'.' | b'_'))
        && !name.contains("..")
        && !name.ends_with(".pkg.tar.zst")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_title_keeps_its_emoji_and_loses_what_hides() {
        assert_eq!(shown("Donau\u{ad}dampf\u{202e}"), "Donaudampf");
        assert_eq!(shown("a\nb"), "a b");
        let family = "👨\u{200d}👩\u{200d}👧";
        assert_eq!(shown(family), family);
    }
}
