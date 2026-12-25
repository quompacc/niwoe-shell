//! The app's filters (`filters`, `current_filter` of OpenFile): a name
//! ("PDF-Dokumente") and patterns (`*.pdf`) or types (`application/pdf`,
//! `image/*`). Folders always pass.

use niwoe_mime::MimeDb;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Rule {
    /// A shell pattern, matched without regard to case.
    Glob(String),
    /// A type, `media/*`, or `*/*`; subtypes pass too.
    Mime(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Filter {
    pub name: String,
    pub rules: Vec<Rule>,
}

/// The most filters a dialog keeps (one bit each in [`super::Entry`]).
pub const MAX: usize = 64;

impl Filter {
    /// From the portal's `(sa(us))`: 0 is a pattern, 1 a type.
    pub fn new(name: &str, rules: impl IntoIterator<Item = (u32, String)>) -> Self {
        Filter {
            name: name.to_owned(),
            rules: rules
                .into_iter()
                .filter_map(|(kind, text)| match kind {
                    0 => Some(Rule::Glob(text.to_lowercase())),
                    1 => Some(Rule::Mime(text.to_ascii_lowercase())),
                    _ => None,
                })
                .collect(),
        }
    }

    /// Whether a file `name` (lower case) of type `mime` passes.
    pub fn matches(&self, name: &str, mime: &str, db: &MimeDb) -> bool {
        self.rules.iter().any(|rule| match rule {
            Rule::Glob(pattern) => niwoe_mime::fnmatch(pattern.as_bytes(), name.as_bytes()),
            Rule::Mime(wanted) => mime_matches(wanted, mime, db),
        })
    }
}

fn mime_matches(wanted: &str, mime: &str, db: &MimeDb) -> bool {
    if wanted == "*/*" || wanted == "*" {
        return true;
    }
    if let Some(media) = wanted.strip_suffix("/*") {
        return db
            .ancestors(mime)
            .iter()
            .any(|m| m.split('/').next() == Some(media));
    }
    db.is_a(mime, wanted)
}

/// The bits of the filters that let a file through.
pub fn mask(filters: &[Filter], name: &str, mime: &str, db: &MimeDb) -> u64 {
    let lower = name.to_lowercase();
    filters
        .iter()
        .take(MAX)
        .enumerate()
        .filter(|(_, f)| f.matches(&lower, mime, db))
        .fold(0, |bits, (i, _)| bits | 1 << i)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn patterns_ignore_case_and_types_take_subtypes() {
        let db = MimeDb::default();
        let pdf = Filter::new("PDF", [(0, "*.PDF".into())]);
        assert!(pdf.matches("handbuch.pdf", "application/pdf", &db));
        assert!(!pdf.matches("handbuch.txt", "text/plain", &db));
        let images = Filter::new("Bilder", [(1, "image/*".into())]);
        assert!(images.matches("a.png", "image/png", &db));
        assert!(!images.matches("a.pdf", "application/pdf", &db));
        let all = Filter::new("Alle", [(1, "*/*".into()), (7, "x".into())]);
        assert_eq!(all.rules.len(), 1);
        assert_eq!(
            mask(&[pdf, images, all], "A.PDF", "application/pdf", &db),
            0b101
        );
    }
}
