//! Finding a text, whatever its case.

use crate::edit::Pos;

/// More places than this are not collected.
pub const MOST: usize = 10_000;

fn low(c: char) -> char {
    match c.is_ascii() {
        true => c.to_ascii_lowercase(),
        false => c.to_lowercase().next().unwrap_or(c),
    }
}

/// Every place of `needle` in `text`, as bytes.
pub fn places<'a>(text: &'a str, needle: &str) -> impl Iterator<Item = (usize, usize)> + 'a {
    let needle: Vec<char> = needle.chars().map(low).collect();
    let mut from = 0;
    std::iter::from_fn(move || {
        let first = *needle.first()?;
        for (i, c) in text[from..].char_indices() {
            if low(c) != first {
                continue;
            }
            let at = from + i;
            let mut rest = text[at..].char_indices();
            let same = needle
                .iter()
                .all(|n| rest.next().is_some_and(|(_, c)| low(c) == *n));
            if same {
                let end = rest.next().map_or(text.len(), |(i, _)| at + i);
                from = end;
                return Some((at, end));
            }
        }
        from = text.len();
        None
    })
}

pub fn all(lines: &[String], needle: &str) -> Vec<(Pos, Pos)> {
    let found = lines.iter().enumerate().flat_map(|(line, text)| {
        places(text, needle).map(move |(a, b)| (Pos { line, at: a }, Pos { line, at: b }))
    });
    found.take(MOST).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn case_does_not_matter_and_places_do_not_overlap() {
        let found = |t, n| places(t, n).collect::<Vec<_>>();
        assert_eq!(found("Wände, WÄNDE", "wände"), [(0, 6), (8, 14)]);
        assert_eq!(found("aaaa", "aa"), [(0, 2), (2, 4)]);
        assert_eq!(found("abc", ""), []);
        assert_eq!(found("ab", "abc"), []);
        assert_eq!(found("aab", "ab"), [(1, 3)]);
    }
}
