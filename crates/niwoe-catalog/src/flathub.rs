//! Flathub's own catalogue (AppStream XML, as `flatpak update --appstream`
//! puts it into the user's flatpak directory): the programs the store adds
//! to Arch's when the user turned Flathub on.
//!
//! The file has over 50 MB, so it is read as a stream and only what the
//! lists need is kept; a program's page reads it again for its one entry.
//! It is data from outside: texts are cleaned and cut like the generated
//! catalogue's (`extra::clean`).

use crate::extra::{clean, paragraphs, Paragraph};
use crate::Category;
use std::io::{self, BufRead};

/// Programs taken at most (Flathub has about 3500).
const MAX_APPS: usize = 20_000;
/// Bytes of one tag or one text kept at most; the rest is skipped.
const MAX_TOKEN: usize = 64 * 1024;
const MAX_NAME: usize = 80;
const MAX_SUMMARY: usize = 160;

/// One program of Flathub.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct App {
    /// "org.example.Program", which is also what flatpak is asked for.
    pub id: String,
    pub name: String,
    pub summary: String,
    pub categories: Vec<String>,
    /// Its desktop entry once installed.
    pub desktop_id: String,
    pub license: String,
    pub homepage: String,
    /// All its web addresses; only filled for the program asked for.
    pub urls: Vec<String>,
    pub developer: String,
    /// Flathub checked that it comes from its own developers.
    pub verified: bool,
    /// The base it needs, "org.gnome.Platform/x86_64/51".
    pub runtime: String,
    /// Only filled for the program asked for.
    pub description: Vec<Paragraph>,
}

impl App {
    pub fn category(&self) -> Category {
        Category::from_desktop(&self.categories)
    }

    /// Package names under which Arch may have the same program, likeliest
    /// first: "org.gnome.Calculator" → "gnome-calculator", "calculator".
    pub fn package_names(&self) -> Vec<String> {
        let last = self.id.rsplit('.').next().unwrap_or("").to_lowercase();
        let name = self.name.to_lowercase();
        let mut out = Vec::new();
        if self.id.starts_with("org.gnome.") {
            out.push(format!("gnome-{last}"));
        }
        out.extend([last, name.replace(' ', "-"), name.replace(' ', "")]);
        let mut seen = Vec::new();
        out.retain(|n| {
            let new = crate::pacman::valid_package_name(n) && !seen.contains(n);
            seen.push(n.clone());
            new
        });
        out
    }
}

/// Whether `id` can be handed to flatpak: at least three parts of letters,
/// digits, `-` and `_`, none starting with a digit or `-`.
pub fn valid_id(id: &str) -> bool {
    id.len() <= 255
        && id.split('.').count() >= 3
        && id.split('.').all(|part| {
            part.starts_with(|c: char| c.is_ascii_alphabetic() || c == '_')
                && part
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        })
}

/// A text in the wanted language, else in the original.
#[derive(Default)]
struct Local {
    original: String,
    translated: String,
}

impl Local {
    fn add(&mut self, lang: Option<&str>, want: &str, text: &str) {
        match lang {
            None if self.original.is_empty() => self.original = text.to_string(),
            Some(l) if l == want && self.translated.is_empty() => {
                self.translated = text.to_string();
            }
            _ => {}
        }
    }

    fn take(&mut self) -> String {
        let me = std::mem::take(self);
        if me.translated.is_empty() {
            me.original
        } else {
            me.translated
        }
    }
}

/// An open element: its name and the language that holds inside it.
struct Open {
    name: String,
    lang: Option<String>,
    /// What its own attributes say (`type`, `key`, `runtime`).
    note: String,
}

#[derive(Default)]
struct Reader {
    stack: Vec<Open>,
    app: App,
    /// A program, not a runtime or an add-on.
    wanted_type: bool,
    name: Local,
    summary: Local,
    description: [String; 2],
}

/// Whether a package with this homepage is the same program: one of the
/// program's own addresses is that page or lies below it.
pub fn same_project(homepage: &str, urls: &[String]) -> bool {
    let plain = |url: &str| {
        let url = url.trim().to_lowercase();
        let url = url.split_once("://").map_or("", |(_, rest)| rest);
        let parts: Vec<&str> = url.split('/').filter(|p| !p.is_empty()).collect();
        let url = parts.join("/");
        let url = url.strip_prefix("www.").unwrap_or(&url);
        url.strip_suffix(".git").unwrap_or(url).to_string()
    };
    let page = plain(homepage);
    !page.is_empty()
        && urls.iter().map(|u| plain(u)).any(|u| {
            u.strip_prefix(&page)
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
}

/// Reads every program; `language` is "de" or "en". With `only`, just that
/// one, with its description.
pub fn read(input: &mut impl BufRead, language: &str, only: Option<&str>) -> io::Result<Vec<App>> {
    let mut out = Vec::new();
    let mut reader = Reader::default();
    let (mut text, mut tag) = (Vec::new(), Vec::new());
    loop {
        let more = token(input, b'<', &mut text)?;
        reader.text(&text, language, only);
        if !more || !token(input, b'>', &mut tag)? {
            return Ok(out);
        }
        let Some(app) = reader.tag(&String::from_utf8_lossy(&tag)) else {
            continue;
        };
        match only {
            Some(id) if app.id != id => {}
            Some(_) => return Ok(vec![app]),
            None if out.len() == MAX_APPS => return Ok(out),
            None => out.push(app),
        }
    }
}

/// Bytes up to `end`, at most [`MAX_TOKEN`] kept; false at the end of the
/// file.
fn token(input: &mut impl BufRead, end: u8, out: &mut Vec<u8>) -> io::Result<bool> {
    out.clear();
    loop {
        let chunk = input.fill_buf()?;
        if chunk.is_empty() {
            return Ok(false);
        }
        let at = chunk.iter().position(|b| *b == end);
        let part = &chunk[..at.unwrap_or(chunk.len())];
        let room = MAX_TOKEN - out.len();
        out.extend_from_slice(&part[..part.len().min(room)]);
        let used = part.len() + usize::from(at.is_some());
        input.consume(used);
        if at.is_some() {
            return Ok(true);
        }
    }
}

/// The value of `key="…"` in a tag.
fn attribute<'a>(tag: &'a str, key: &str) -> Option<&'a str> {
    let mut rest = tag;
    while let Some(at) = rest.find(key) {
        let before = rest[..at].ends_with(char::is_whitespace);
        rest = &rest[at + key.len()..];
        if let Some(value) = rest.strip_prefix("=\"").filter(|_| before) {
            return value.split('"').next();
        }
    }
    None
}

fn unescape(text: &str) -> String {
    if !text.contains('&') {
        return text.to_string();
    }
    text.replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}

impl Reader {
    /// A tag without its brackets; the finished program at its end tag.
    fn tag(&mut self, tag: &str) -> Option<App> {
        if tag.starts_with(['?', '!']) {
            return None;
        }
        if let Some(name) = tag.strip_prefix('/') {
            // Down to the element that ends; a missing end tag is mended.
            if let Some(at) = self.stack.iter().rposition(|o| o.name == name.trim()) {
                self.stack.truncate(at);
            }
            return (name.trim() == "component")
                .then(|| self.finish())
                .flatten();
        }
        let name = tag
            .split(|c: char| c.is_whitespace() || c == '/')
            .next()
            .unwrap_or("");
        if name == "component" {
            self.stack.clear();
            *self = Reader {
                stack: std::mem::take(&mut self.stack),
                wanted_type: matches!(
                    attribute(tag, "type"),
                    Some("desktop-application" | "desktop" | "console-application")
                ),
                ..Reader::default()
            };
        } else if self.stack.is_empty() {
            return None;
        }
        if tag.ends_with('/') {
            return None;
        }
        let lang = attribute(tag, "xml:lang")
            .map(str::to_string)
            .or_else(|| self.stack.last().and_then(|o| o.lang.clone()));
        let note = ["type", "key", "runtime"].map(|k| attribute(tag, k).unwrap_or(""));
        let note = if name == "bundle" {
            note[2]
        } else if name == "value" {
            note[1]
        } else {
            note[0]
        };
        self.stack.push(Open {
            name: name.to_string(),
            lang,
            note: note.to_string(),
        });
        None
    }

    fn text(&mut self, raw: &[u8], want: &str, only: Option<&str>) {
        if !self.wanted_type || raw.iter().all(u8::is_ascii_whitespace) {
            return;
        }
        let [_, path @ ..] = &self.stack[..] else {
            return;
        };
        let Some(first) = path.first() else { return };
        let last = &path[path.len() - 1];
        let lang = last.lang.as_deref();
        if first.name == "description" {
            // Kept for one program only, the original and the translation.
            if only != Some(self.app.id.as_str()) || (lang.is_some() && lang != Some(want)) {
                return;
            }
            let into = &mut self.description[usize::from(lang.is_some())];
            let text = unescape(&String::from_utf8_lossy(raw));
            // `<em>` and `<code>` stay inside their paragraph.
            if matches!(last.name.as_str(), "p" | "li")
                && !into.is_empty()
                && !text.starts_with([',', '.', ' '])
            {
                into.push_str("\\n");
            }
            if last.name == "li" && (into.is_empty() || into.ends_with("\\n")) {
                into.push_str("• ");
            }
            into.push_str(&text.replace("\\n", " "));
            return;
        }
        let text = || clean(&unescape(&String::from_utf8_lossy(raw)), 512);
        let names: [&str; 2] = [&first.name, path.get(1).map_or("", |o| &o.name)];
        let app = &mut self.app;
        match names {
            ["id", ""] => app.id = text(),
            ["name", ""] => self.name.add(lang, want, &text()),
            ["summary", ""] => self.summary.add(lang, want, &text()),
            ["project_license", ""] => app.license = text(),
            ["developer", "name"] if lang.is_none() => app.developer = text(),
            ["categories", "category"] => app.categories.push(text()),
            ["url", ""] => {
                if first.note == "homepage" {
                    app.homepage = text();
                }
                if only.is_some() && app.urls.len() < 16 {
                    app.urls.push(text());
                }
            }
            ["launchable", ""] if app.desktop_id.is_empty() => app.desktop_id = text(),
            ["custom", "value"] if last.note == "flathub::verification::verified" => {
                app.verified = text() == "true";
            }
            ["bundle", ""] => app.runtime = clean(&first.note, 200),
            _ => {}
        }
    }

    fn finish(&mut self) -> Option<App> {
        let mut app = std::mem::take(&mut self.app);
        app.id = app.id.trim_end_matches(".desktop").to_string();
        app.name = clean(&self.name.take(), MAX_NAME);
        app.summary = clean(&self.summary.take(), MAX_SUMMARY);
        if app.desktop_id.is_empty() {
            app.desktop_id = format!("{}.desktop", app.id);
        }
        let [original, translated] = std::mem::take(&mut self.description);
        app.description = paragraphs(if translated.is_empty() {
            &original
        } else {
            &translated
        });
        let good = std::mem::take(&mut self.wanted_type) && valid_id(&app.id);
        (good && !app.name.is_empty()).then_some(app)
    }
}

#[cfg(test)]
#[path = "flathub_tests.rs"]
mod tests;
