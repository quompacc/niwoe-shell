//! File names when saving: what is wrong with a typed name and what to
//! take instead (board 09), the extension a filter stands for, and the
//! free name for "Beide behalten" ("Bericht (2).odt").

use super::filter::{Filter, Rule};
use niwoe_i18n::t;

/// What keeps a typed name from being saved.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    Empty,
    /// It contains "/"; the suggestion has "-" instead.
    Slash(String),
    /// "." or "..".
    Dots,
    /// Longer than `max` bytes; the suggestion is cut, extension kept.
    TooLong(String),
}

impl Problem {
    /// The hint under the files, with `name` as typed.
    pub fn text(&self, name: &str) -> String {
        match self {
            Problem::Empty => t!("Enter a name.").into(),
            Problem::Slash(s) => {
                t!(
                    "A name must not contain “/”. Suggestion: “{name}”.",
                    name = s
                )
            }
            Problem::Dots => t!("“{name}” is not a name for a file.", name = name),
            Problem::TooLong(_) => t!("The name is too long. Suggestion: shortened.").into(),
        }
    }

    /// The name to take instead, if there is one.
    pub fn suggestion(&self) -> Option<&str> {
        match self {
            Problem::Slash(s) | Problem::TooLong(s) => Some(s),
            _ => None,
        }
    }
}

/// What is wrong with `name` (at most `max` bytes), if anything.
pub fn check(name: &str, max: usize) -> Option<Problem> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Some(Problem::Empty);
    }
    if name.contains('/') {
        return Some(Problem::Slash(name.replace('/', "-")));
    }
    if trimmed == "." || trimmed == ".." {
        return Some(Problem::Dots);
    }
    if name.len() > max {
        let (stem, ext) = split(name);
        let mut cut = max.saturating_sub(ext.len());
        while !stem.is_char_boundary(cut.min(stem.len())) {
            cut -= 1;
        }
        return Some(Problem::TooLong(format!(
            "{}{ext}",
            &stem[..cut.min(stem.len())]
        )));
    }
    None
}

/// `name` split before its extension: "Bericht.odt" → ("Bericht",
/// ".odt"). A leading dot is no extension (".bashrc").
pub fn split(name: &str) -> (&str, &str) {
    match name.rfind('.') {
        Some(i) if i > 0 => name.split_at(i),
        _ => (name, ""),
    }
}

/// The extension a filter stands for: its first plain "*.ext" pattern.
/// GTK sends patterns case-blind ("*.[tT][xX][tT]"); those count as plain.
pub fn extension(filter: &Filter) -> Option<String> {
    filter.rules.iter().find_map(|rule| match rule {
        Rule::Glob(glob) => plain_extension(glob.trim().strip_prefix("*.")?),
        Rule::Mime(_) => None,
    })
}

/// Whether `ext` (".html") is one of the filter's plain extensions.
pub fn has_extension(filter: &Filter, ext: &str) -> bool {
    filter.rules.iter().any(|rule| match rule {
        Rule::Glob(glob) => glob
            .trim()
            .strip_prefix("*.")
            .and_then(plain_extension)
            .is_some_and(|e| e.eq_ignore_ascii_case(ext)),
        Rule::Mime(_) => false,
    })
}

/// ".txt" for "txt" or "[tT][xX][tT]"; nothing for other patterns.
fn plain_extension(glob: &str) -> Option<String> {
    let mut ext = String::from(".");
    let mut chars = glob.chars();
    while let Some(c) = chars.next() {
        match c {
            '[' => {
                let group: String = chars.by_ref().take_while(|&c| c != ']').collect();
                let mut letters = group.chars();
                let (a, b) = (letters.next()?, letters.next());
                // One letter in its two cases, or a lone character.
                let same = b.is_none_or(|b| a.to_lowercase().eq(b.to_lowercase()));
                if letters.next().is_some() || !same {
                    return None;
                }
                ext.extend(a.to_lowercase());
            }
            '*' | '?' | ']' | '.' | '/' => return None,
            c => ext.push(c),
        }
    }
    (ext.len() > 1).then_some(ext)
}

/// `name` with `ext` (".pdf") instead of its own extension.
pub fn with_extension(name: &str, ext: &str) -> String {
    let (stem, _) = split(name);
    format!("{stem}{ext}")
}

/// The first of "Name (2).ext", "Name (3).ext", … that `taken` says is
/// free.
pub fn keep_both(name: &str, taken: impl Fn(&str) -> bool) -> String {
    let (stem, ext) = split(name);
    // "Notizen (2)" goes on with 3, not to "Notizen (2) (2)".
    let (stem, first) = stem
        .strip_suffix(')')
        .and_then(|s| s.rsplit_once(" ("))
        .and_then(|(base, n)| Some((base, n.parse::<u32>().ok()? + 1)))
        .unwrap_or((stem, 2));
    (first..)
        .map(|n| format!("{stem} ({n}){ext}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| name.to_owned())
}

/// The first of t!("New folder"), "Neuer Ordner 2", … that is free.
pub fn new_folder(taken: impl Fn(&str) -> bool) -> String {
    let base = t!("New folder");
    if !taken(base) {
        return base.into();
    }
    (2..)
        .map(|n| format!("{base} {n}"))
        .find(|candidate| !taken(candidate))
        .unwrap_or_else(|| base.into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_are_checked_with_a_suggestion() {
        assert_eq!(check("Bericht.odt", 255), None);
        assert_eq!(check("  ", 255), Some(Problem::Empty));
        assert_eq!(
            check("Bericht/Entwurf.odt", 255),
            Some(Problem::Slash("Bericht-Entwurf.odt".into()))
        );
        assert_eq!(check("..", 255), Some(Problem::Dots));
        let long = format!("{}.odt", "ä".repeat(10));
        match check(&long, 12) {
            Some(Problem::TooLong(s)) => {
                assert_eq!(s, "ääää.odt");
                assert!(s.len() <= 12);
            }
            other => panic!("{other:?}"),
        }
    }

    #[test]
    fn extensions_follow_the_filter() {
        assert_eq!(split("a.tar.gz"), ("a.tar", ".gz"));
        assert_eq!(split(".bashrc"), (".bashrc", ""));
        let pdf = Filter::new("PDF", [(0, "*.pdf".into()), (1, "application/pdf".into())]);
        assert_eq!(extension(&pdf).as_deref(), Some(".pdf"));
        let any = Filter::new("Alle", [(0, "*".into())]);
        let gtk = Filter::new("Text", [(0, "*.[tT][xX][tT]".into())]);
        assert_eq!(extension(&gtk).as_deref(), Some(".txt"));
        let odd = Filter::new("Bilder", [(0, "*.[jp][pn]g".into())]);
        assert_eq!(extension(&odd), None);
        let web = Filter::new("Web", [(0, "*.htm".into()), (0, "*.html".into())]);
        assert!(has_extension(&web, ".html") && !has_extension(&web, ".txt"));
        assert_eq!(extension(&any), None);
        assert_eq!(with_extension("Bericht.odt", ".pdf"), "Bericht.pdf");
        assert_eq!(with_extension("Bericht", ".pdf"), "Bericht.pdf");
    }

    #[test]
    fn both_are_kept_under_a_free_name() {
        let taken = |n: &str| ["a (2).pdf", "Neuer Ordner"].contains(&n);
        assert_eq!(keep_both("a.pdf", taken), "a (3).pdf");
        assert_eq!(keep_both("Notizen (2).txt", |_| false), "Notizen (3).txt");
        assert_eq!(
            keep_both("Liste (alt).txt", |_| false),
            "Liste (alt) (2).txt"
        );
        assert_eq!(new_folder(taken), "Neuer Ordner 2");
    }
}
