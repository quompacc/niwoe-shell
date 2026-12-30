//! Finding programs by what was typed: the same rules for the store's own
//! search and its rows in the Hub search, kept generic so other lists
//! (the file dialog later) can rank their items the same way.

/// How well an item matched; lower is better. Items sort by rank, then by
/// name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rank {
    /// The name starts with the query.
    NameStart,
    /// A word of the name starts with the query.
    NameWord,
    /// The name contains the query.
    NameInside,
    /// The package name contains the query.
    Package,
    /// A word of the summary or a keyword starts with the query.
    Summary,
}

/// A hit: its rank and the matched part of the name (byte range), if the
/// name matched and can be highlighted.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hit {
    pub rank: Rank,
    pub matched: Option<(usize, usize)>,
}

/// The texts an item is searched by.
pub struct Fields<'a> {
    pub name: &'a str,
    pub package: &'a str,
    pub summary: &'a str,
    pub keywords: &'a [String],
}

/// `query` must be lowercase and trimmed; an empty query matches nothing.
pub fn rank(fields: &Fields<'_>, query: &str) -> Option<Hit> {
    if query.is_empty() {
        return None;
    }
    if let Some((start, end)) = find(fields.name, query) {
        let rank = if start == 0 {
            Rank::NameStart
        } else if fields.name[..start].ends_with(|c: char| !c.is_alphanumeric()) {
            Rank::NameWord
        } else {
            Rank::NameInside
        };
        let matched = (end > start).then_some((start, end));
        return Some(Hit { rank, matched });
    }
    if fields.package.to_lowercase().contains(query) {
        return Some(Hit {
            rank: Rank::Package,
            matched: None,
        });
    }
    let summary = fields.summary.to_lowercase();
    let in_summary = summary
        .split(|c: char| !c.is_alphanumeric())
        .any(|word| word.starts_with(query));
    let in_keywords = fields.keywords.iter().any(|k| k.starts_with(query));
    (in_summary || in_keywords).then_some(Hit {
        rank: Rank::Summary,
        matched: None,
    })
}

/// Where `query` (lowercase) occurs in `text`, as a byte range of `text`.
/// When lowercasing changes the length (rare letters), the match counts
/// with an empty range: found, but not highlighted.
pub fn find(text: &str, query: &str) -> Option<(usize, usize)> {
    let lower = text.to_lowercase();
    let start = lower.find(query)?;
    if lower.len() == text.len() {
        Some((start, start + query.len()))
    } else {
        Some((0, 0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fields<'a>(name: &'a str, package: &'a str, summary: &'a str) -> Fields<'a> {
        Fields {
            name,
            package,
            summary,
            keywords: &[],
        }
    }

    #[test]
    fn names_rank_before_packages_and_summaries() {
        let gimp = fields("GIMP", "gimp", "Bildbearbeitung");
        let viewer = fields("Bildbetrachter", "loupe", "Bilder ansehen");
        let dark = fields("darktable", "darktable", "Fotos entwickeln, Rohbilder");
        assert_eq!(rank(&viewer, "bild").unwrap().rank, Rank::NameStart);
        assert_eq!(rank(&viewer, "bild").unwrap().matched, Some((0, 4)));
        assert_eq!(rank(&gimp, "bild").unwrap().rank, Rank::Summary);
        assert_eq!(rank(&gimp, "gim").unwrap().rank, Rank::NameStart);
        assert!(
            rank(&dark, "bild").is_none(),
            "inside a word of the summary"
        );
        assert_eq!(rank(&dark, "roh").unwrap().rank, Rank::Summary);
        assert_eq!(
            rank(&fields("Tabellen", "gnumeric", "Editor"), "gnum")
                .unwrap()
                .rank,
            Rank::Package
        );
        assert_eq!(
            rank(
                &fields("Virtual Machine Manager", "virt-manager", ""),
                "mach"
            )
            .unwrap()
            .rank,
            Rank::NameWord
        );
        assert_eq!(
            rank(&fields("Thunderbird", "thunderbird", ""), "bird")
                .unwrap()
                .rank,
            Rank::NameInside
        );
        assert!(rank(&gimp, "").is_none());
    }

    #[test]
    fn keywords_are_searched_by_their_start() {
        let keywords = vec!["browser".to_string()];
        let f = Fields {
            name: "Firefox",
            package: "firefox",
            summary: "Webbrowser",
            keywords: &keywords,
        };
        assert_eq!(rank(&f, "brow").unwrap().rank, Rank::Summary);
        assert!(rank(&f, "rowser").is_none());
    }

    #[test]
    fn highlights_survive_umlauts_where_lengths_match() {
        assert_eq!(find("Büro", "bü"), Some((0, 3)));
        assert_eq!(find("Straße", "ss"), None);
    }
}
