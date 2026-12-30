//! The store's catalogue: which packages of the official Arch repositories
//! are programs, under which German name, summary and category, and which
//! the start page recommends, kept by hand in `katalog.tsv` (see
//! `docs/STAND.md`, "Store"). Descriptions and icons come from Arch's
//! AppStream data (`extra`, made by `packaging/catalog/`).
//!
//! The crate also reads pacman's output (`pacman`), ranks search hits
//! (`search`) and reads the generated descriptions and icons (`extra`). It
//! runs no program itself; the shell does, on a worker.

pub mod extra;
pub mod flathub;
pub mod flatpak;
pub mod pacman;
pub mod search;

use niwoe_i18n::t;
use std::sync::OnceLock;

/// The built-in catalogue, as shipped.
const KATALOG: &str = include_str!("../katalog.tsv");
const KATALOG_EN: &str = include_str!("../katalog.en.tsv");
const TYPEN: &str = include_str!("../typen.tsv");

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
            Category::Internet => t!("Internet"),
            Category::Office => t!("Office"),
            Category::Multimedia => t!("Multimedia"),
            Category::Graphics => t!("Graphics"),
            Category::Development => t!("Development"),
            Category::Games => t!("Games"),
            Category::System => t!("System"),
            Category::Accessories => t!("Accessories"),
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
        } else if has(t!("System")) || has("Settings") {
            Category::System
        } else {
            Category::Accessories
        }
    }
}

/// One program of the catalogue.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    /// The package name.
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
        if !pacman::valid_package_name(fields[0]) {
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

/// Reads `typen.tsv`: a type (or `major/*`) and the packages that open
/// it, best first. Unknown packages are an error, like in [`parse`].
pub fn parse_types(text: &str, known: &[Entry]) -> Result<Vec<(String, Vec<String>)>, ParseError> {
    let mut out = Vec::new();
    for (index, raw) in text.lines().enumerate() {
        let fail = |reason| ParseError {
            line: index + 1,
            reason,
        };
        if raw.trim().is_empty() || raw.starts_with('#') {
            continue;
        }
        let Some((mime, packages)) = raw.split_once('\t') else {
            return Err(fail("expected a type and packages"));
        };
        let mime = mime.trim();
        if mime.is_empty() || !mime.contains('/') || mime.contains(char::is_whitespace) {
            return Err(fail("not a type"));
        }
        let packages: Vec<String> = packages.split(',').map(|p| p.trim().to_owned()).collect();
        if packages
            .iter()
            .any(|p| !known.iter().any(|e| &e.package == p))
        {
            return Err(fail("package not in the catalogue"));
        }
        out.push((mime.to_owned(), packages));
    }
    Ok(out)
}

fn types() -> &'static [(String, Vec<String>)] {
    static TYPES: OnceLock<Vec<(String, Vec<String>)>> = OnceLock::new();
    TYPES.get_or_init(|| parse_types(TYPEN, builtin()).unwrap_or_default())
}

/// Words for the types `package` opens, to find it by them in the store
/// ("zip", "pdf", "xcf" from `application/zip` …): the parts of each
/// subtype without `x-` and `vnd.`.
pub fn type_words(package: &str) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for (mime, packages) in types() {
        if !packages.iter().any(|p| p == package) {
            continue;
        }
        let Some((_, sub)) = mime.split_once('/') else {
            continue;
        };
        let sub = sub.trim_start_matches("x-").trim_start_matches("vnd.");
        for word in sub.split(['.', '+', '-']) {
            let word = word.to_lowercase();
            if word.len() >= 2 && word != "*" && !out.contains(&word) {
                out.push(word);
            }
        }
    }
    out
}

/// The programs of the catalogue that open `mime`, best first: those for
/// the type itself, then for its `ancestors` (most specific first), then
/// for its major type (`image/*`).
pub fn for_type(mime: &str, ancestors: &[&str]) -> Vec<&'static Entry> {
    let types = types();
    let mut wanted: Vec<String> = std::iter::once(mime)
        .chain(ancestors.iter().copied())
        .map(str::to_owned)
        .collect();
    let majors: Vec<String> = wanted
        .iter()
        .filter_map(|m| m.split_once('/').map(|(major, _)| format!("{major}/*")))
        .collect();
    wanted.extend(majors);
    let mut out: Vec<&'static Entry> = Vec::new();
    for want in &wanted {
        let Some((_, packages)) = types.iter().find(|(t, _)| t == want) else {
            continue;
        };
        for package in packages {
            let entry = builtin().iter().find(|e| &e.package == package);
            if let Some(entry) = entry.filter(|e| !out.iter().any(|o| o.package == e.package)) {
                out.push(entry);
            }
        }
    }
    out
}

/// The catalogue built into this version, in the current language.
pub fn builtin() -> &'static [Entry] {
    static GERMAN: OnceLock<Vec<Entry>> = OnceLock::new();
    static ENGLISH: OnceLock<Vec<Entry>> = OnceLock::new();
    let german = || parse(KATALOG).unwrap_or_default();
    match niwoe_i18n::current() {
        niwoe_i18n::Language::German => GERMAN.get_or_init(german),
        niwoe_i18n::Language::English => ENGLISH.get_or_init(|| in_english(german())),
    }
}

/// `entries` with the English names and descriptions.
fn in_english(mut entries: Vec<Entry>) -> Vec<Entry> {
    for line in KATALOG_EN.lines().filter(|line| !line.starts_with('#')) {
        let mut fields = line.split('\t');
        let (Some(package), Some(name), Some(summary)) =
            (fields.next(), fields.next(), fields.next())
        else {
            continue;
        };
        if let Some(entry) = entries.iter_mut().find(|e| e.package == package) {
            entry.name = name.to_string();
            entry.summary = summary.to_string();
        }
    }
    entries
}

/// Whether `repository` is one of Arch's own. pacman knows repositories by
/// name; the name says nothing about signatures (`pacman::must_be_signed`).
pub fn is_arch(repository: &str) -> bool {
    matches!(
        repository.trim_end_matches("-testing"),
        "core" | "extra" | "multilib"
    )
}

/// Where a package comes from, as the detail page says it.
pub fn source_label(repository: &str) -> &'static str {
    if is_arch(repository) {
        t!("Arch repositories")
    } else if repository == "niwoe" {
        t!("NIWOE repository")
    } else {
        t!("Other repository")
    }
}

#[cfg(test)]
mod tests;
