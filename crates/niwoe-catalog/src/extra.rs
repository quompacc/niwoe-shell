//! The catalogue's extra data, made by the catalogue generator (see
//! `packaging/catalog/`) and installed to `/usr/share/niwoe/catalog/`:
//!
//! - `details.tsv`: UTF-8, tab-separated `paket`, `homepage`,
//!   `metadata_license`, `beschreibung`, `sprache` (`de` or `en`).
//!   Paragraphs of the description are split by the two characters `\n`;
//!   a paragraph starting with "• " is a bullet. At most 1200 characters.
//! - `icons/<paket>.svg` or `icons/<paket>.png`.
//!
//! Without the directory the store works as before. The files are data
//! from a package, read once on a worker: lengths are bounded, control and
//! invisible formatting characters dropped, bad lines skipped.

use std::collections::HashMap;
use std::io::Read;
use std::path::{Path, PathBuf};

/// Where the package `niwoe-catalog` installs the data.
pub const SYSTEM_DIR: &str = "/usr/share/niwoe/catalog";
/// Another directory, for tests and a development tree.
pub const DIR_ENV: &str = "NIWOE_CATALOG_DIR";

/// Bytes read at most from `details.tsv`.
const MAX_FILE_BYTES: u64 = 8 << 20;
/// Lines and icons taken at most.
const MAX_ENTRIES: usize = 50_000;
/// Characters of a description, as the contract says.
pub const MAX_DESCRIPTION: usize = 1200;
const MAX_PARAGRAPHS: usize = 24;
const MAX_HOMEPAGE: usize = 512;
const MAX_LICENSE: usize = 128;

/// The language of a description.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Language {
    German,
    English,
}

/// One paragraph of a description.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Paragraph {
    Text(String),
    /// A bullet point, without its "• ".
    Bullet(String),
}

impl Paragraph {
    pub fn text(&self) -> &str {
        match self {
            Paragraph::Text(t) | Paragraph::Bullet(t) => t,
        }
    }
}

/// What the generator knows about one package.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Extra {
    /// An `http(s)` address, else empty.
    pub homepage: String,
    /// The licence of the metadata (AppStream `metadata_license`).
    pub metadata_license: String,
    pub description: Vec<Paragraph>,
    pub language: Language,
}

/// All extra data: descriptions by package and icon files by package.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Data {
    pub details: HashMap<String, Extra>,
    pub icons: HashMap<String, PathBuf>,
}

/// The directory to read: [`DIR_ENV`] when set, else [`SYSTEM_DIR`].
pub fn dir() -> PathBuf {
    std::env::var_os(DIR_ENV)
        .filter(|d| !d.is_empty())
        .map_or_else(|| PathBuf::from(SYSTEM_DIR), PathBuf::from)
}

/// Reads the data in `dir`; whatever is missing or unreadable is empty.
pub fn load(dir: &Path) -> Data {
    let details = read_bounded(&dir.join("details.tsv"))
        .map(|text| parse_details(&text))
        .unwrap_or_default();
    Data {
        details,
        icons: list_icons(&dir.join("icons")),
    }
}

fn read_bounded(path: &Path) -> Option<String> {
    let file = std::fs::File::open(path).ok()?;
    if !file.metadata().ok()?.is_file() {
        return None;
    }
    let mut bytes = Vec::new();
    file.take(MAX_FILE_BYTES).read_to_end(&mut bytes).ok()?;
    Some(String::from_utf8_lossy(&bytes).into_owned())
}

/// Reads `details.tsv`. A `#` line, the header line (`paket …`) and any
/// line that is not five fields with a package name and a known language
/// are skipped; a package listed twice keeps its first line.
pub fn parse_details(text: &str) -> HashMap<String, Extra> {
    let mut out = HashMap::new();
    for raw in text.lines().take(MAX_ENTRIES) {
        if raw.starts_with('#') || raw.trim().is_empty() {
            continue;
        }
        let fields: Vec<&str> = raw.split('\t').collect();
        let [package, homepage, license, description, language] = fields[..] else {
            continue;
        };
        let package = package.trim();
        if !crate::pacman::valid_package_name(package) || out.contains_key(package) {
            continue;
        }
        let language = match language.trim() {
            "de" => Language::German,
            "en" => Language::English,
            _ => continue,
        };
        let homepage = clean(homepage, MAX_HOMEPAGE);
        let web = homepage.starts_with("https://") || homepage.starts_with("http://");
        out.insert(
            package.to_string(),
            Extra {
                homepage: if web && !homepage.contains(' ') {
                    homepage
                } else {
                    String::new()
                },
                metadata_license: clean(license, MAX_LICENSE),
                description: paragraphs(description),
                language,
            },
        );
    }
    out
}

/// The description in paragraphs: split at the two characters `\n`, each
/// cleaned, empty ones dropped, at most [`MAX_DESCRIPTION`] characters in
/// all (the last one cut with "…").
pub fn paragraphs(text: &str) -> Vec<Paragraph> {
    let mut out = Vec::new();
    let mut left = MAX_DESCRIPTION;
    for part in text.split("\\n") {
        if left == 0 || out.len() == MAX_PARAGRAPHS {
            break;
        }
        let part = clean(part, usize::MAX);
        let (bullet, body) = match part.strip_prefix('•') {
            Some(rest) => (true, rest.trim_start()),
            None => (false, part.as_str()),
        };
        if body.is_empty() {
            continue;
        }
        let count = body.chars().count();
        let body = if count > left {
            let mut cut: String = body.chars().take(left.saturating_sub(1)).collect();
            cut.truncate(cut.trim_end().len());
            cut.push('…');
            left = 0;
            cut
        } else {
            left -= count;
            body.to_string()
        };
        out.push(if bullet {
            Paragraph::Bullet(body)
        } else {
            Paragraph::Text(body)
        });
    }
    out
}

/// Drops control and invisible formatting characters (bidi overrides,
/// zero-width marks), folds runs of white space, trims, and keeps at most
/// `max` characters.
pub fn clean(text: &str, max: usize) -> String {
    let mut out = String::with_capacity(text.len().min(max.saturating_mul(4)));
    let mut space = false;
    let mut count = 0;
    for c in text.chars() {
        if count == max {
            break;
        }
        if c.is_whitespace() {
            space = !out.is_empty();
            continue;
        }
        if hidden(c) {
            continue;
        }
        if space {
            out.push(' ');
            count += 1;
            space = false;
            if count == max {
                break;
            }
        }
        out.push(c);
        count += 1;
    }
    out
}

fn hidden(c: char) -> bool {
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

/// `<paket>.svg` and `<paket>.png` in `dir` (an SVG wins), regular files
/// only.
fn list_icons(dir: &Path) -> HashMap<String, PathBuf> {
    let mut out: HashMap<String, PathBuf> = HashMap::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return out;
    };
    for entry in entries.flatten().take(MAX_ENTRIES) {
        let name = entry.file_name();
        let Some(name) = name.to_str() else {
            continue;
        };
        let Some((package, svg)) = name
            .strip_suffix(".svg")
            .map(|p| (p, true))
            .or_else(|| name.strip_suffix(".png").map(|p| (p, false)))
        else {
            continue;
        };
        if !crate::pacman::valid_package_name(package)
            || !entry.file_type().is_ok_and(|t| t.is_file())
            || (!svg && out.contains_key(package))
        {
            continue;
        }
        out.insert(package.to_string(), entry.path());
    }
    out
}

#[cfg(test)]
#[path = "extra_tests.rs"]
mod tests;
