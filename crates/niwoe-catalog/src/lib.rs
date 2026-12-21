//! The store's catalogue: which packages of the official Void repositories
//! are programs, under which German name, summary and category, and which
//! the start page recommends. Void ships no AppStream catalogue, so the
//! list is kept by hand in `katalog.tsv` (see `docs/STAND.md`, "Store").
//!
//! The crate also reads xbps's output (`xbps`), ranks search hits
//! (`search`) and reads the generated descriptions and icons (`extra`). It
//! runs no program itself; the shell does, on a worker.

pub mod extra;
pub mod search;
pub mod xbps;

use std::sync::OnceLock;

/// The built-in catalogue, as shipped.
const KATALOG: &str = include_str!("../katalog.tsv");

/// The sidebar's categories, in the order of the draft.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Category {
    Internet,
    Office,
    Multimedia,
    Graphics,
    Development,
    Games,
    System,
    Accessories,
}

impl Category {
    pub const ALL: [Category; 8] = [
        Category::Internet,
        Category::Office,
        Category::Multimedia,
        Category::Graphics,
        Category::Development,
        Category::Games,
        Category::System,
        Category::Accessories,
    ];

    pub fn label(self) -> &'static str {
        match self {
            Category::Internet => "Internet",
            Category::Office => "Büro",
            Category::Multimedia => "Multimedia",
            Category::Graphics => "Grafik",
            Category::Development => "Entwicklung",
            Category::Games => "Spiele",
            Category::System => "System",
            Category::Accessories => "Zubehör",
        }
    }

    /// The key used in `katalog.tsv`.
    pub fn key(self) -> &'static str {
        match self {
            Category::Internet => "internet",
            Category::Office => "buero",
            Category::Multimedia => "multimedia",
            Category::Graphics => "grafik",
            Category::Development => "entwicklung",
            Category::Games => "spiele",
            Category::System => "system",
            Category::Accessories => "zubehoer",
        }
    }

    pub fn from_key(key: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|c| c.key() == key)
    }

    /// The category of an installed program from its desktop entry's
    /// `Categories=` (freedesktop main categories); `Utility` and anything
    /// unknown count as accessories.
    pub fn from_desktop(categories: &[String]) -> Self {
        let has = |name: &str| categories.iter().any(|c| c == name);
        if has("Game") {
            Category::Games
        } else if has("Development") {
            Category::Development
        } else if has("Graphics") {
            Category::Graphics
        } else if has("AudioVideo") || has("Audio") || has("Video") {
            Category::Multimedia
        } else if has("Network") {
            Category::Internet
        } else if has("Office") {
            Category::Office
        } else if has("System") || has("Settings") {
            Category::System
        } else {
            Category::Accessories
        }
    }
}

/// One program of the catalogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The xbps package name.
    pub package: String,
    pub category: Category,
    /// The name shown, German where the program has one.
    pub name: String,
    /// A few German words on what it is for.
    pub summary: String,
    /// On the start page under "Empfohlen".
    pub recommended: bool,
    /// On the start page under "Beliebt".
    pub popular: bool,
}

/// Why a line of the catalogue was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub line: usize,
    pub reason: &'static str,
}

/// Reads `katalog.tsv`: tab-separated package, category, name, summary and
/// optional marks; `#` starts a comment line. A package listed twice, an
/// unknown category or mark, or an empty field is an error, so a broken
/// catalogue is caught by the tests and never shipped.
pub fn parse(text: &str) -> Result<Vec<Entry>, ParseError> {
    let mut entries: Vec<Entry> = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let line = index + 1;
        let fail = |reason| ParseError { line, reason };
        if raw.trim().is_empty() || raw.starts_with('#') {
            continue;
        }
        let fields: Vec<&str> = raw.split('\t').map(str::trim).collect();
        if !(4..=5).contains(&fields.len()) {
            return Err(fail("expected 4 or 5 tab-separated fields"));
        }
        if fields[..4].iter().any(|f| f.is_empty()) {
            return Err(fail("empty field"));
        }
        if !xbps::valid_package_name(fields[0]) {
            return Err(fail("not a package name"));
        }
        let category = Category::from_key(fields[1]).ok_or(fail("unknown category"))?;
        let (mut recommended, mut popular) = (false, false);
        for mark in fields.get(4).into_iter().flat_map(|m| m.split(',')) {
            match mark.trim() {
                "empfohlen" => recommended = true,
                "beliebt" => popular = true,
                "" => {}
                _ => return Err(fail("unknown mark")),
            }
        }
        if entries.iter().any(|e| e.package == fields[0]) {
            return Err(fail("package listed twice"));
        }
        entries.push(Entry {
            package: fields[0].to_string(),
            category,
            name: fields[2].to_string(),
            summary: fields[3].to_string(),
            recommended,
            popular,
        });
    }
    Ok(entries)
}

/// The catalogue built into this version.
pub fn builtin() -> &'static [Entry] {
    static ENTRIES: OnceLock<Vec<Entry>> = OnceLock::new();
    ENTRIES.get_or_init(|| parse(KATALOG).unwrap_or_default())
}

/// Where a package comes from, as the detail page says it.
pub fn source_label(repository: &str) -> &'static str {
    if repository.contains("voidlinux") {
        "Void-Paketquellen"
    } else if repository.contains("niwoe") {
        "NIWOE-Paketquelle"
    } else {
        "Weitere Paketquelle"
    }
}

#[cfg(test)]
mod tests;
