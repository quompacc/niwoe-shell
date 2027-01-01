//! Word and Excel files and those of LibreOffice, to look at: what they
//! say, not how each printer would set it. They are ZIPs with XML in them;
//! 7-Zip unpacks them in a sandbox (`sandbox.rs`), the XML is read here.
//! CSV is a text and needs none of that (`plain.rs`).
//! Macros, links to other files and formulas are never followed or run.

mod excel;
mod format;
mod odf;
mod odf_style;
mod odf_table;
mod plain;
mod word;
mod word_list;
mod xml;

use std::collections::HashMap;
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

use niwoe_i18n::t;

use crate::book::Book;
use crate::file::Stamp;
use crate::mark::{Block, Document, Runs, Side};
use crate::sandbox::{boxed, run, FILE, MEMORY};

const SECONDS: u64 = 30;
/// Of all parts that are read, unpacked.
const MOST_BYTES: u64 = 384 << 20;
/// Of one picture, packed as PNG or JPEG.
const PICTURE_BYTES: u64 = 64 << 20;
const PARTS: usize = 8192;
/// Blocks of a text and cells of a table: enough to look at.
const MOST_BLOCKS: usize = 40_000;
const MOST_CELLS: usize = 1_500_000;
/// Cells of all tables in a text.
const MOST_BOXES: usize = 200_000;

/// The parts of a file by their names.
type Parts = HashMap<String, String>;

#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Word,
    Excel,
    /// A text or a table of LibreOffice.
    Text,
    Table,
    /// CSV, no ZIP.
    Plain,
}

/// A text with pictures: how large each is shown, by its name.
#[derive(Debug, Default)]
pub struct Paper {
    pub text: Document,
    pub sizes: HashMap<String, (f32, f32)>,
}

pub enum What {
    Paper(Paper),
    Book(Book),
}

pub struct Opened {
    pub what: What,
    pub stamp: Option<Stamp>,
}

#[derive(Debug, PartialEq)]
enum Trouble {
    /// It is none of these, damaged, or locked with a password.
    Empty,
    TooLarge,
    Tool,
}

fn kind(path: &Path) -> Option<Kind> {
    let end = path.extension()?.to_str()?.to_ascii_lowercase();
    Some(match end.as_str() {
        "docx" | "docm" | "dotx" | "dotm" => Kind::Word,
        "xlsx" | "xlsm" | "xltx" | "xltm" => Kind::Excel,
        "odt" | "ott" => Kind::Text,
        "ods" | "ots" => Kind::Table,
        "csv" | "tsv" => Kind::Plain,
        _ => return None,
    })
}

/// It is a table, not a text.
pub fn is_table(path: &Path) -> bool {
    matches!(kind(path), Some(Kind::Excel | Kind::Table | Kind::Plain))
}

/// Whether `path` is to be shown as a document of an office program.
pub fn is(path: &Path) -> bool {
    kind(path).is_some() && std::fs::metadata(path).is_ok_and(|m| m.is_file())
}

pub fn open(path: &Path) -> Result<Opened, String> {
    if kind(path) == Some(Kind::Plain) {
        let loaded = crate::file::load(path)?;
        return Ok(Opened {
            what: What::Book(plain::read(&loaded.text)),
            stamp: loaded.stamp,
        });
    }
    let stamp = Stamp::of(path);
    match kind(path).ok_or(Trouble::Empty).and_then(|k| read(path, k)) {
        Ok(what) => Ok(Opened { what, stamp }),
        Err(Trouble::Empty) => Err(t!("This file is damaged or protected with a password.").into()),
        Err(Trouble::TooLarge) => Err(t!("This file is too large to show.").into()),
        Err(Trouble::Tool) => Err(t!("This file could not be unpacked.").into()),
    }
}

fn read(path: &Path, kind: Kind) -> Result<What, Trouble> {
    let wanted: &[&str] = match kind {
        Kind::Word => &["_rels/.rels", "word/*.xml", "word/_rels/*.rels"],
        Kind::Excel => &["xl/*.xml", "xl/_rels/*.rels", "xl/worksheets/*.xml"],
        Kind::Text | Kind::Table => &["content.xml", "styles.xml"],
        Kind::Plain => return Err(Trouble::Empty),
    };
    let parts = unpack(path, wanted)?;
    let what = match kind {
        Kind::Word => word::read(&parts).map(What::Paper),
        Kind::Excel => excel::read(&parts).map(What::Book),
        Kind::Text => odf::text(&parts).map(What::Paper),
        Kind::Table => odf_table::read(&parts).map(What::Book),
        Kind::Plain => None,
    };
    what.ok_or(Trouble::Empty)
}

/// The parts that `wanted` names.
fn unpack(path: &Path, wanted: &[&str]) -> Result<Parts, Trouble> {
    let command = |what: &[&str]| {
        let mut command = boxed(path, "7z", SECONDS, MEMORY)?;
        command.args(what).args(["-tzip", "-bd", "-p"]);
        command.args(wanted.iter().map(|w| format!("-i!{w}")));
        command.arg(FILE);
        Some(command)
    };
    let list = command(&["l", "-slt", "-ba"]).ok_or(Trouble::Tool)?;
    let (running, out) = run(list).ok_or(Trouble::Tool)?;
    let mut said = String::new();
    out.take(PARTS as u64 * 1024)
        .read_to_string(&mut said)
        .map_err(|_| Trouble::Empty)?;
    drop(running);
    let listed = listed(&said);
    let all = listed.iter().map(|p| p.1).fold(0, u64::saturating_add);
    if all > MOST_BYTES || listed.len() > PARTS {
        return Err(Trouble::TooLarge);
    }
    let (_running, mut out) =
        run(command(&["x", "-so"]).ok_or(Trouble::Tool)?).ok_or(Trouble::Tool)?;
    let mut parts = Parts::new();
    for (name, size) in listed {
        let mut bytes = Vec::with_capacity(size as usize);
        let read = out.by_ref().take(size).read_to_end(&mut bytes);
        read.map_err(|_| Trouble::Tool)?;
        parts.insert(name, text_of(bytes));
    }
    match parts.is_empty() {
        true => Err(Trouble::Empty),
        false => Ok(parts),
    }
}

/// XML is UTF-8, or says with its first bytes that it is UTF-16.
fn text_of(bytes: Vec<u8>) -> String {
    match crate::file::decode(bytes) {
        Some((text, _)) => text,
        None => String::new(),
    }
}

/// `Path = word/document.xml`, further down `Size = 4711`.
fn listed(said: &str) -> Vec<(String, u64)> {
    let mut out: Vec<(String, u64)> = Vec::new();
    for line in said.lines() {
        if let Some(name) = line.strip_prefix("Path = ") {
            out.push((name.to_owned(), 0));
        } else if let Some(size) = line.strip_prefix("Size = ") {
            if let (Some(last), Ok(size)) = (out.last_mut(), size.trim().parse()) {
                last.1 = size;
            }
        }
    }
    out
}

/// A picture of the document, by its name in it.
pub fn picture(path: &Path, name: &str) -> Option<Arc<tiny_skia::Pixmap>> {
    // What stands in the file must not choose more than this one.
    if name.contains(['*', '?']) || name.is_empty() {
        return None;
    }
    let mut command = boxed(path, "7z", SECONDS, MEMORY)?;
    command.args([
        "x",
        "-so",
        "-tzip",
        "-bd",
        "-p",
        &format!("-i!{name}"),
        FILE,
    ]);
    let (_running, out) = run(command)?;
    let mut bytes = Vec::new();
    out.take(PICTURE_BYTES).read_to_end(&mut bytes).ok()?;
    crate::picture::small(&bytes, crate::ui::PICTURE_PX).map(Arc::new)
}

/// Where `target` leads, seen from the folder of a part: `media/a.png` of
/// `word` is `word/media/a.png`.
fn within(folder: &str, target: &str) -> String {
    if let Some(whole) = target.strip_prefix('/') {
        return whole.to_owned();
    }
    let mut parts: Vec<&str> = folder.split('/').filter(|p| !p.is_empty()).collect();
    for part in target.split('/') {
        match part {
            "" | "." => {}
            ".." => drop(parts.pop()),
            _ => parts.push(part),
        }
    }
    parts.join("/")
}

/// The relations of a part: where each leads, and whether outside.
fn relations(parts: &Parts, of: &str) -> HashMap<String, (String, bool)> {
    let (folder, name) = of.rsplit_once('/').unwrap_or(("", of));
    let sep = if folder.is_empty() { "" } else { "/" };
    let file = format!("{folder}{sep}_rels/{name}.rels");
    let Some(xml) = parts.get(&file) else {
        return HashMap::new();
    };
    let mut out = HashMap::new();
    for node in xml::nodes(xml) {
        let xml::Node::Open(tag) = node else { continue };
        if tag.name != "Relationship" {
            continue;
        }
        if let (Some(id), Some(target)) = (tag.get("Id"), tag.get("Target")) {
            let outside = tag.get("TargetMode").as_deref() == Some("External");
            let target = match outside {
                true => target.into_owned(),
                false => within(folder, &target),
            };
            out.insert(id.into_owned(), (target, outside));
        }
    }
    out
}

/// Only what a browser or the mail program opens.
fn is_link(address: &str) -> bool {
    // No browser takes more.
    if address.len() > 8192 {
        return false;
    }
    let low = address.to_ascii_lowercase();
    ["http://", "https://", "mailto:"]
        .iter()
        .any(|s| low.starts_with(s))
}

/// As a table says it.
fn truth(yes: bool) -> &'static str {
    match yes {
        true => t!("TRUE"),
        false => t!("FALSE"),
    }
}

/// A table of a text. One of a single column only frames what is in it.
fn table(mut rows: Vec<Vec<Vec<Block>>>, head: bool) -> Vec<Block> {
    let columns = rows.iter().map(Vec::len).max().unwrap_or(0);
    if columns <= 1 {
        return rows.into_iter().flatten().flatten().collect();
    }
    let mut pictures = Vec::new();
    let mut lines: Vec<Vec<Runs>> = Vec::with_capacity(rows.len() + 1);
    if !head {
        lines.push(Vec::new());
    }
    for row in rows.drain(..) {
        let cell = |blocks: Vec<Block>| {
            let mut runs = Runs::new();
            said(blocks, &mut runs, &mut pictures);
            runs
        };
        lines.push(row.into_iter().map(cell).collect());
    }
    let mut out = vec![Block::Table(vec![Side::Left; columns], lines)];
    out.append(&mut pictures);
    out
}

/// All texts of a row are strong: it is a head.
fn strong(row: &[Vec<Block>]) -> bool {
    let mut any = false;
    for block in row.iter().flatten() {
        let Block::Text(runs) = block else {
            return false;
        };
        let mut said = runs.iter().filter(|r| !r.text.trim().is_empty());
        any |= said.clone().next().is_some();
        if !said.all(|r| r.strong) {
            return false;
        }
    }
    any
}

fn picture_of(name: String) -> Block {
    Block::Picture(name, t!("Picture").into())
}

/// The texts of `blocks` as one, each on a line of its own.
fn said(blocks: Vec<Block>, runs: &mut Runs, pictures: &mut Vec<Block>) {
    let mut add = |mut more: Runs| {
        if !runs.is_empty() && !more.is_empty() {
            runs.push(crate::mark::Run {
                text: "\n".into(),
                ..Default::default()
            });
        }
        runs.append(&mut more);
    };
    for block in blocks {
        match block {
            Block::Head(_, more) | Block::Text(more) => add(more),
            Block::List(_, items) => {
                for item in items {
                    let mut own = Runs::new();
                    said(item.blocks, &mut own, pictures);
                    let label = item.label.unwrap_or_else(|| "•".into());
                    own.insert(
                        0,
                        crate::mark::Run {
                            text: label + "\u{a0}",
                            ..Default::default()
                        },
                    );
                    add(own);
                }
            }
            Block::Table(_, rows) => {
                for row in rows {
                    let mut line = Runs::new();
                    for (i, mut cell) in row.into_iter().enumerate() {
                        if i > 0 {
                            line.push(crate::mark::Run {
                                text: " · ".into(),
                                ..Default::default()
                            });
                        }
                        line.append(&mut cell);
                    }
                    add(line);
                }
            }
            Block::Quote(blocks) => {
                let mut own = Runs::new();
                said(blocks, &mut own, pictures);
                add(own);
            }
            Block::Picture(..) => pictures.push(block),
            Block::Code(..) | Block::Rule => {}
        }
    }
}

/// A point of a list, before the lists are put into each other.
#[derive(Debug)]
struct Point {
    level: usize,
    /// Its number as it is written; `None` for a dot.
    label: Option<String>,
    blocks: Vec<Block>,
}

/// Points that follow each other as lists within lists.
fn nested(points: Vec<Point>) -> Block {
    fn build(points: &mut std::iter::Peekable<std::vec::IntoIter<Point>>, level: usize) -> Block {
        let mut items: Vec<crate::mark::Item> = Vec::new();
        while let Some(next) = points.peek().map(|p| p.level) {
            if next < level {
                break;
            }
            if next > level && !items.is_empty() {
                let inner = build(points, next);
                if let Some(last) = items.last_mut() {
                    last.blocks.push(inner);
                }
                continue;
            }
            if let Some(point) = points.next() {
                items.push(crate::mark::Item {
                    done: None,
                    label: point.label,
                    blocks: point.blocks,
                });
            }
        }
        Block::List(None, items)
    }
    let level = points.first().map_or(0, |p| p.level);
    let mut points = points.into_iter().peekable();
    let mut list = build(&mut points, level);
    // Points further out than the first one follow it.
    while points.peek().is_some() {
        let level = points.peek().map_or(0, |p| p.level);
        if let (Block::List(_, all), Block::List(_, mut more)) =
            (&mut list, build(&mut points, level))
        {
            all.append(&mut more);
        }
    }
    list
}

/// Blocks as they come; points of lists wait until the list ends.
#[derive(Default)]
struct Flow {
    blocks: Vec<Block>,
    points: Vec<Point>,
    /// Of a cell: its place in the row, when others follow already.
    at: Option<usize>,
}

impl Flow {
    fn put(&mut self, block: Block) {
        self.end_list();
        self.blocks.push(block);
    }

    fn point(&mut self, point: Point) {
        self.points.push(point);
    }

    fn end_list(&mut self) {
        if !self.points.is_empty() {
            let points = std::mem::take(&mut self.points);
            self.blocks.push(nested(points));
        }
    }

    fn len(&self) -> usize {
        self.blocks.len() + self.points.len()
    }

    fn done(mut self) -> Vec<Block> {
        self.end_list();
        self.blocks
    }
}

/// Add to the last run when it looks the same.
fn say(runs: &mut Runs, look: &crate::mark::Run, text: &str) {
    if text.is_empty() {
        return;
    }
    match runs.last_mut() {
        Some(last) if last.same(look) => last.text.push_str(text),
        _ => runs.push(crate::mark::Run {
            text: text.to_owned(),
            ..look.clone()
        }),
    }
}

#[cfg(test)]
#[path = "tests.rs"]
pub mod tests;
