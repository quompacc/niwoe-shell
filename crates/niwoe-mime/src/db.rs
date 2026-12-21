//! The shared-mime-info database: which type a file has, how types relate
//! and what they are called.

use std::collections::{HashMap, HashSet};
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::glob::Globs;
use crate::magic::{Magic, SNIFF_LEN};
use crate::XdgDirs;

pub const OCTET_STREAM: &str = "application/octet-stream";
pub const TEXT_PLAIN: &str = "text/plain";
pub const DIRECTORY: &str = "inode/directory";
pub const ZERO_SIZE: &str = "application/x-zerosize";

/// Types, read once from the `mime` folders (the user's first). Lookups
/// read only the loaded tables, except [`MimeDb::comment`] and
/// [`MimeDb::type_of_path`], which read the file in question.
#[derive(Debug, Default)]
pub struct MimeDb {
    globs: Globs,
    magic: Magic,
    /// Alias → canonical type.
    aliases: HashMap<String, String>,
    /// Type → its direct parents.
    parents: HashMap<String, Vec<String>>,
    /// Type → generic icon name.
    generic_icons: HashMap<String, String>,
    /// The `mime` folders, for the per-type XML (names).
    dirs: Vec<PathBuf>,
    locales: Vec<String>,
}

impl MimeDb {
    pub fn load(dirs: &XdgDirs) -> Self {
        Self::load_from(&dirs.mime_dirs(), &dirs.locales)
    }

    /// From explicit `mime` folders, most important first.
    pub fn load_from(dirs: &[PathBuf], locales: &[String]) -> Self {
        let mut db = MimeDb {
            dirs: dirs.to_vec(),
            locales: locales.to_vec(),
            ..Self::default()
        };
        let mut dropped = HashSet::new();
        for dir in dirs {
            if let Ok(text) = std::fs::read_to_string(dir.join("globs2")) {
                db.globs.add_file(&text, &mut dropped);
            }
            if let Ok(bytes) = std::fs::read(dir.join("magic")) {
                db.magic.add_file(&bytes);
            }
            pairs(&dir.join("aliases"), ' ', |alias, canonical| {
                db.aliases.entry(alias.into()).or_insert(canonical.into());
            });
            pairs(&dir.join("subclasses"), ' ', |child, parent| {
                let parents = db.parents.entry(child.into()).or_default();
                if !parents.iter().any(|p| p == parent) {
                    parents.push(parent.into());
                }
            });
            pairs(&dir.join("generic-icons"), ':', |mime, icon| {
                db.generic_icons.entry(mime.into()).or_insert(icon.into());
            });
        }
        if db.globs.is_empty() && db.magic.is_empty() {
            tracing::info!("no shared-mime-info data found; every file is {OCTET_STREAM}");
        }
        db
    }

    /// The canonical name of `mime` (aliases resolved).
    pub fn unalias<'a>(&'a self, mime: &'a str) -> &'a str {
        self.aliases.get(mime).map(String::as_str).unwrap_or(mime)
    }

    /// The type a file name suggests, if its patterns decide alone.
    pub fn type_of_name(&self, name: &str) -> Option<&str> {
        match self.globs.matches(name).as_slice() {
            [one] => Some(one),
            _ => None,
        }
    }

    /// The type for `name` with its first bytes `data` (spec, "Recommended
    /// checking order"): one clear name match wins; when the name says
    /// nothing or is ambiguous, the content decides; a name match that is
    /// the content's type or a subtype of it beats the content.
    pub fn type_of(&self, name: &str, data: &[u8]) -> &str {
        let by_name = self.globs.matches(name);
        if let [one] = by_name.as_slice() {
            return one;
        }
        if data.is_empty() {
            return by_name.first().copied().unwrap_or(ZERO_SIZE);
        }
        if let Some((sniffed, _)) = self.magic.sniff(data) {
            if let Some(refined) = by_name.iter().find(|m| self.is_a(m, sniffed)) {
                return refined;
            }
            if by_name.is_empty() {
                return sniffed;
            }
        }
        if let Some(first) = by_name.first() {
            return first;
        }
        if looks_like_text(data) {
            TEXT_PLAIN
        } else {
            OCTET_STREAM
        }
    }

    /// The type of the file at `path`: folders are `inode/directory`,
    /// other files by name, and by content when the name does not decide.
    /// Reads at most [`SNIFF_LEN`] bytes. Unreadable files go by name.
    pub fn type_of_path(&self, path: &Path) -> String {
        let Ok(meta) = std::fs::metadata(path) else {
            return OCTET_STREAM.into();
        };
        if meta.is_dir() {
            return DIRECTORY.into();
        }
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy())
            .unwrap_or_default();
        if let Some(mime) = self.type_of_name(&name) {
            return mime.into();
        }
        if meta.len() == 0 {
            return self.type_of(&name, &[]).into();
        }
        let mut head = [0u8; SNIFF_LEN];
        let read = std::fs::File::open(path)
            .map(|file| {
                let mut n = 0;
                let mut file = file.take(SNIFF_LEN as u64);
                while let Ok(k) = file.read(&mut head[n..]) {
                    if k == 0 {
                        break;
                    }
                    n += k;
                }
                n
            })
            .unwrap_or(0);
        if read == 0 {
            return self
                .globs
                .matches(&name)
                .first()
                .copied()
                .unwrap_or(OCTET_STREAM)
                .into();
        }
        self.type_of(&name, &head[..read]).into()
    }

    /// The direct parents of `mime`, with the implicit ones of the spec:
    /// every `text/*` is `text/plain`, every other non-`inode` type is
    /// `application/octet-stream`.
    pub fn parents<'a>(&'a self, mime: &'a str) -> Vec<&'a str> {
        let mime = self.unalias(mime);
        let mut out: Vec<&str> = self
            .parents
            .get(mime)
            .map(|p| p.iter().map(String::as_str).collect())
            .unwrap_or_default();
        if mime.starts_with("text/") && mime != TEXT_PLAIN && !out.contains(&TEXT_PLAIN) {
            out.push(TEXT_PLAIN);
        }
        if !mime.starts_with("inode/") && mime != OCTET_STREAM && !out.contains(&OCTET_STREAM) {
            out.push(OCTET_STREAM);
        }
        out
    }

    /// `mime` and all its ancestors, nearest first, each once.
    pub fn ancestors<'a>(&'a self, mime: &'a str) -> Vec<&'a str> {
        let mut out = vec![self.unalias(mime)];
        let mut i = 0;
        while i < out.len() {
            for parent in self.parents(out[i]) {
                let parent = self.unalias(parent);
                if !out.contains(&parent) {
                    out.push(parent);
                }
            }
            i += 1;
        }
        out
    }

    /// Whether `mime` is `ancestor` or a subtype of it.
    pub fn is_a(&self, mime: &str, ancestor: &str) -> bool {
        let ancestor = self.unalias(ancestor);
        self.ancestors(mime).contains(&ancestor)
    }

    /// The icon names to try for `mime`, best first: the type's own
    /// (`application-pdf`), its generic icon, then `<media>-x-generic`.
    pub fn icon_names(&self, mime: &str) -> Vec<String> {
        let mime = self.unalias(mime);
        let mut out = vec![mime.replace('/', "-")];
        if let Some(generic) = self.generic_icons.get(mime) {
            out.push(generic.clone());
        }
        if let Some((media, _)) = mime.split_once('/') {
            let fallback = format!("{media}-x-generic");
            if !out.contains(&fallback) {
                out.push(fallback);
            }
        }
        out
    }

    /// The patterns of `mime` (`*.pdf`), as registered.
    pub fn patterns<'a>(&'a self, mime: &'a str) -> Vec<&'a str> {
        self.globs.patterns_of(self.unalias(mime)).collect()
    }

    /// The type's name in the user's language ("PDF-Dokument"), from
    /// `<mime dir>/<type>.xml`; English when there is no translation.
    pub fn comment(&self, mime: &str) -> Option<String> {
        let mime = self.unalias(mime);
        if mime.contains("..") || mime.split('/').count() != 2 {
            return None;
        }
        self.dirs.iter().find_map(|dir| {
            let xml = std::fs::read_to_string(dir.join(format!("{mime}.xml"))).ok()?;
            comment_in(&xml, &self.locales)
        })
    }
}

/// Lines `a<sep>b` of a small table file.
fn pairs(path: &Path, sep: char, mut f: impl FnMut(&str, &str)) {
    let Ok(text) = std::fs::read_to_string(path) else {
        return;
    };
    for line in text.lines() {
        if line.starts_with('#') {
            continue;
        }
        if let Some((a, b)) = line.split_once(sep) {
            let (a, b) = (a.trim(), b.trim());
            if !a.is_empty() && !b.is_empty() {
                f(a, b);
            }
        }
    }
}

/// The best `<comment>` of a type's XML for `locales`: the first locale
/// that has one, else the untranslated one.
fn comment_in(xml: &str, locales: &[String]) -> Option<String> {
    let mut plain = None;
    let mut best: Option<(usize, String)> = None;
    let mut rest = xml;
    while let Some(start) = rest.find("<comment") {
        rest = &rest[start + "<comment".len()..];
        let Some(close) = rest.find('>') else { break };
        let attrs = &rest[..close];
        let body_start = close + 1;
        let Some(end) = rest[body_start..].find("</comment>") else {
            break;
        };
        let body = unescape_xml(rest[body_start..body_start + end].trim());
        rest = &rest[body_start + end..];
        match lang_of(attrs) {
            None => {
                plain.get_or_insert(body);
            }
            Some(lang) => {
                let lang = lang.replace('-', "_");
                if let Some(rank) = locales.iter().position(|l| *l == lang) {
                    if best.as_ref().is_none_or(|(r, _)| rank < *r) {
                        best = Some((rank, body));
                    }
                }
            }
        }
    }
    best.map(|(_, body)| body).or(plain)
}

fn lang_of(attrs: &str) -> Option<&str> {
    let at = attrs.find("xml:lang=")?;
    let rest = &attrs[at + "xml:lang=".len()..];
    let quote = rest.chars().next()?;
    let rest = &rest[1..];
    rest.find(quote).map(|end| &rest[..end])
}

fn unescape_xml(s: &str) -> String {
    s.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&amp;", "&")
}

/// Text when the bytes hold no NUL and decode as UTF-8 (a multi-byte
/// sequence cut at the end of the sample still counts).
fn looks_like_text(data: &[u8]) -> bool {
    if data.contains(&0) {
        return false;
    }
    match std::str::from_utf8(data) {
        Ok(_) => true,
        Err(e) => e.error_len().is_none() && data.len() - e.valid_up_to() < 4,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_follow_the_locales() {
        let xml = r#"<mime-type type="application/pdf">
  <comment>PDF document</comment>
  <comment xml:lang="de">PDF-Dokument</comment>
  <comment xml:lang="pt_BR">Documento PDF</comment>
</mime-type>"#;
        let de = vec!["de_DE".to_string(), "de".to_string()];
        assert_eq!(comment_in(xml, &de).as_deref(), Some("PDF-Dokument"));
        assert_eq!(comment_in(xml, &[]).as_deref(), Some("PDF document"));
        let quoted = r#"<comment>A &amp; B</comment>"#;
        assert_eq!(comment_in(quoted, &[]).as_deref(), Some("A & B"));
    }

    #[test]
    fn text_is_recognised_without_magic() {
        assert!(looks_like_text("Grüße\n".as_bytes()));
        assert!(looks_like_text(&"ü".as_bytes()[..1]));
        assert!(!looks_like_text(b"a\0b"));
        assert!(!looks_like_text(b"\xff\xfe\xfd\xfc\xfb"));
    }
}
