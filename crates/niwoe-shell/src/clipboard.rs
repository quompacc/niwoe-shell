//! The clipboard history: what was copied, newest first, in memory only.
//! Nothing is written to disk and it ends with the session. What a password
//! manager marks as secret never gets here (`wanted`). The Wayland side is
//! `wayland/clipboard.rs`.
use crate::hub_state::{find, Group, ResultRow, Target};
use niwoe_i18n::t;
use std::collections::VecDeque;
use std::sync::Arc;
use tiny_skia::Pixmap;

/// More entries than anyone looks through.
const MAX_CLIPS: usize = 50;
/// All entries together; the oldest go first.
const MAX_TOTAL: usize = 32 << 20;
/// A single format; larger ones are left out.
pub(crate) const MAX_TEXT: usize = 1 << 20;
pub(crate) const MAX_IMAGE: usize = 12 << 20;
/// Characters of a text the search looks at and the title is made of.
const SEARCHED: usize = 2000;
const TITLE: usize = 160;
/// Edge of an image's small picture: the row's icon at up to three times.
const THUMB: u32 = 96;
/// Larger pictures get no small one: decoding would take too much memory.
const MAX_PIXELS: u64 = 40_000_000;

/// Password managers (KeePassXC and others) add this type to a secret.
const SECRET: &str = "x-kde-passwordManagerHint";
/// Marks what the shell itself offers, so it is not read back.
pub(crate) const OWN: &str = "application/x-niwoe-history";
const PNG: &str = "image/png";
const HTML: &str = "text/html";
const URIS: &str = "text/uri-list";
/// Copied or cut files, as file managers exchange them.
const FILES: &str = "x-special/gnome-copied-files";
/// Names of plain UTF-8 text, best first; an entry is offered under all.
const TEXT: [&str; 5] = [
    "text/plain;charset=utf-8",
    "UTF8_STRING",
    "text/plain",
    "STRING",
    "TEXT",
];

/// What of an offer to read, by the types it comes in; nothing for a
/// secret, for the shell's own and for types the history does not know.
pub(crate) fn wanted(offered: &[String]) -> Vec<&'static str> {
    let has = |name: &str| offered.iter().any(|o| o == name);
    if has(SECRET) || has(OWN) {
        return Vec::new();
    }
    let text = TEXT.into_iter().find(|t| has(t));
    if has(URIS) || has(FILES) {
        let files = [URIS, FILES].into_iter().filter(|m| has(m));
        return files.chain(text).collect();
    }
    if let Some(text) = text {
        return std::iter::once(text)
            .chain(has(HTML).then_some(HTML))
            .collect();
    }
    has(PNG).then_some(PNG).into_iter().collect()
}

pub(crate) fn limit(mime: &str) -> usize {
    if mime == PNG {
        MAX_IMAGE
    } else {
        MAX_TEXT
    }
}

/// One format of an entry and the names it is offered under.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Format {
    pub(crate) names: Vec<&'static str>,
    pub(crate) data: Vec<u8>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Kind {
    Text { lines: usize },
    Image { size: Option<(u32, u32)> },
    Files { count: usize },
}

#[derive(Clone)]
pub(crate) struct Clip {
    id: u64,
    kind: Kind,
    title: String,
    searched: String,
    pub(crate) formats: Arc<[Format]>,
    thumb: Option<Arc<Pixmap>>,
}

impl Clip {
    /// Makes an entry of what was read. Slow for pictures: for a worker.
    pub(crate) fn new(read: Vec<(&'static str, Vec<u8>)>) -> Option<Self> {
        let mut formats: Vec<Format> = Vec::new();
        for (mime, data) in read.into_iter().filter(|(_, d)| !d.is_empty()) {
            let names = if TEXT.contains(&mime) {
                std::str::from_utf8(&data).ok()?;
                TEXT.to_vec()
            } else {
                vec![mime]
            };
            formats.push(Format { names, data });
        }
        let of = |name: &str| {
            let format = formats.iter().find(|f| f.names.contains(&name))?;
            std::str::from_utf8(&format.data).ok()
        };
        let (kind, title, searched, thumb) = if let Some(list) = of(URIS).or_else(|| of(FILES)) {
            let names = file_names(list);
            let first = names.first()?;
            (
                Kind::Files { count: names.len() },
                first.clone(),
                names.join("\n"),
                None,
            )
        } else if let Some(text) = of(TEXT[0]) {
            let title = title_of(text)?;
            let lines = text.trim().lines().count();
            (Kind::Text { lines }, title, text.to_string(), None)
        } else {
            let png = formats.iter().find(|f| f.names == [PNG])?;
            let (size, thumb) = picture(&png.data);
            (Kind::Image { size }, String::new(), String::new(), thumb)
        };
        Some(Self {
            id: 0,
            kind,
            title,
            searched: searched.chars().take(SEARCHED).collect(),
            formats: formats.into(),
            thumb,
        })
    }

    fn bytes(&self) -> usize {
        let thumb = self.thumb.as_ref().map_or(0, |t| t.data().len());
        self.formats.iter().map(|f| f.data.len()).sum::<usize>() + thumb
    }

    fn title(&self) -> String {
        match self.kind {
            Kind::Image { size: Some((w, h)) } => t!("Image {w} × {h}", w = w, h = h),
            Kind::Image { size: None } => t!("Image").into(),
            _ => self.title.clone(),
        }
    }

    fn detail(&self) -> String {
        let bytes = || crate::updates::text::size(self.formats[0].data.len() as u64);
        match self.kind {
            Kind::Image { .. } => bytes(),
            Kind::Text { lines: 1 } => t!("Text").into(),
            Kind::Text { lines } => t!("Text · {count} lines", count = lines),
            Kind::Files { count: 1 } => t!("File").into(),
            Kind::Files { count } => t!("{count} files", count = count),
        }
    }
}

/// The first line with something in it, blanks joined.
fn title_of(text: &str) -> Option<String> {
    let line = text.lines().find(|l| !l.trim().is_empty())?;
    let mut out = String::new();
    for word in line.split_whitespace() {
        if out.len() >= TITLE {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.extend(word.chars().filter(|c| !c.is_control()).take(TITLE));
    }
    (!out.is_empty()).then_some(out)
}

/// The names in a list of file addresses; "copy", "cut" and comments are
/// not files.
fn file_names(list: &str) -> Vec<String> {
    list.lines()
        .map(str::trim)
        .filter(|l| l.contains("://"))
        .map(|uri| {
            let name = uri.trim_end_matches('/').rsplit('/').next().unwrap_or(uri);
            decoded(name)
        })
        .collect()
}

/// `%20` and the like as characters.
fn decoded(name: &str) -> String {
    let mut out = Vec::with_capacity(name.len());
    let bytes = name.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let hex = (bytes[i] == b'%')
            .then(|| name.get(i + 1..i + 3))
            .flatten()
            .and_then(|h| u8::from_str_radix(h, 16).ok());
        out.push(hex.unwrap_or(bytes[i]));
        i += if hex.is_some() { 3 } else { 1 };
    }
    String::from_utf8_lossy(&out)
        .chars()
        .filter(|c| !c.is_control())
        .collect()
}

/// Size and small picture of a PNG.
fn picture(png: &[u8]) -> (Option<(u32, u32)>, Option<Arc<Pixmap>>) {
    use image::{ImageFormat, ImageReader};
    let reader = || ImageReader::with_format(std::io::Cursor::new(png), ImageFormat::Png);
    let Ok((w, h)) = reader().into_dimensions() else {
        return (None, None);
    };
    if u64::from(w) * u64::from(h) > MAX_PIXELS {
        return (Some((w, h)), None);
    }
    let thumb = reader().decode().ok().and_then(|image| {
        let small = image.thumbnail(THUMB, THUMB).to_rgba8();
        let mut pixmap = Pixmap::new(small.width(), small.height())?;
        for (to, from) in pixmap.pixels_mut().iter_mut().zip(small.pixels()) {
            let [r, g, b, a] = from.0;
            *to = tiny_skia::ColorU8::from_rgba(r, g, b, a).premultiply();
        }
        Some(Arc::new(pixmap))
    });
    (Some((w, h)), thumb)
}

/// The entries, newest first.
#[derive(Default)]
pub(crate) struct History {
    clips: VecDeque<Clip>,
    last_id: u64,
}

impl History {
    /// Adds an entry; the same content again moves to the top. Returns its
    /// id.
    pub(crate) fn add(&mut self, mut clip: Clip) -> u64 {
        self.clips
            .retain(|c| c.kind != clip.kind || c.formats[0].data != clip.formats[0].data);
        self.last_id += 1;
        clip.id = self.last_id;
        self.clips.push_front(clip);
        let mut total = 0;
        let keep = self
            .clips
            .iter()
            .take(MAX_CLIPS)
            .take_while(|c| {
                total += c.bytes();
                total <= MAX_TOTAL
            })
            .count();
        self.clips.truncate(keep.max(1));
        self.last_id
    }

    pub(crate) fn get(&self, id: u64) -> Option<&Clip> {
        self.clips.iter().find(|c| c.id == id)
    }

    /// Moves a chosen entry to the top.
    pub(crate) fn raise(&mut self, id: u64) {
        if let Some(i) = self.clips.iter().position(|c| c.id == id) {
            if let Some(clip) = self.clips.remove(i) {
                self.clips.push_front(clip);
            }
        }
    }

    pub(crate) fn remove(&mut self, id: u64) {
        self.clips.retain(|c| c.id != id);
    }

    pub(crate) fn clear(&mut self) {
        self.clips.clear();
    }

    pub(crate) fn thumb(&self, id: u64) -> Option<&Pixmap> {
        self.get(id)?.thumb.as_deref()
    }

    /// The Hub's list: the entries with `query`; without one also what can
    /// be done with the history. `on`: it is being kept.
    pub(crate) fn rows(&self, query: &str, on: bool) -> Vec<ResultRow> {
        let q = query.trim().to_lowercase();
        let mut rows: Vec<ResultRow> = self
            .clips
            .iter()
            .filter_map(|clip| {
                let title = clip.title();
                let matched = (!q.is_empty()).then(|| find(&title, &q)).flatten();
                let hit = q.is_empty() || matched.is_some() || find(&clip.searched, &q).is_some();
                hit.then(|| ResultRow {
                    target: Target::Clip(clip.id),
                    group: Group::Clipboard,
                    detail: clip.detail(),
                    title,
                    matched,
                })
            })
            .collect();
        if !q.is_empty() {
            return rows;
        }
        let mut option = |target, title: &str, detail: &str| {
            rows.push(ResultRow {
                target,
                group: Group::ClipboardOptions,
                title: title.into(),
                detail: detail.into(),
                matched: None,
            });
        };
        if !self.clips.is_empty() {
            option(
                Target::ClipClear,
                t!("Clear history"),
                t!("Forgets everything listed above"),
            );
        }
        if on {
            option(
                Target::ClipSwitch,
                t!("Turn history off"),
                t!("Kept in memory only, until you log out. Passwords from password managers are left out."),
            );
        } else {
            option(
                Target::ClipSwitch,
                t!("Turn history on"),
                t!("The history is off: nothing you copy is kept."),
            );
        }
        rows
    }

    /// The icon of an entry without a small picture.
    pub(crate) fn symbol(&self, id: u64) -> niwoe_ui::effect::Symbol {
        use niwoe_ui::effect::Symbol;
        match self.get(id).map(|c| c.kind) {
            Some(Kind::Image { .. }) => Symbol::Image,
            Some(Kind::Files { .. }) => Symbol::Folder,
            _ => Symbol::TextLines,
        }
    }
}

#[cfg(test)]
#[path = "clipboard_tests.rs"]
pub(crate) mod tests;
