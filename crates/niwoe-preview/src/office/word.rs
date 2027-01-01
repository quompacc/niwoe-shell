//! The text of a Word file: headings, paragraphs, lists with the numbers
//! Word gives them, tables, pictures, notes at the end. Deleted text of a
//! tracked change is left out, inserted text is there.

use std::collections::HashMap;

use super::word_list::{self, Label, Numbering, LEVELS};
use super::xml::{nodes, Node, Nodes, Tag};
use super::{is_link, relations, say, Flow, Paper, Parts, Point, MOST_BLOCKS, MOST_BOXES};
use crate::mark::{Block, Run, Runs};

/// Tables within each other and styles based on each other, at most.
const DEEPEST: usize = 12;
/// English metric units to a logical pixel.
const EMU: f32 = 9525.0;

#[derive(Debug, Clone, Default)]
struct Style {
    parent: Option<String>,
    name: String,
    /// 0 for the first level of headings.
    outline: Option<usize>,
    number: Number,
    strong: Option<bool>,
    slanted: Option<bool>,
    struck: Option<bool>,
}

/// Which list and which level, as far as it is said.
#[derive(Debug, Clone, Copy, Default)]
struct Number {
    list: Option<u32>,
    level: Option<usize>,
}

#[derive(Default)]
struct Paragraph {
    runs: Runs,
    pictures: Vec<Block>,
    style: Option<String>,
    number: Number,
    outline: Option<usize>,
}

#[derive(Default)]
struct Table {
    rows: Vec<Vec<Vec<Block>>>,
    /// The first row is one, says the table; or its style may have one.
    head: bool,
    styled: bool,
    first: bool,
}

struct Reader<'a> {
    styles: HashMap<String, Style>,
    numbering: Numbering,
    relations: HashMap<String, (String, bool)>,
    /// Where an address is among the links.
    linked: HashMap<String, usize>,
    paper: Paper,
    /// Notes in the order they are named.
    notes: Vec<String>,
    all_notes: HashMap<String, Vec<Block>>,
    flows: Vec<Flow>,
    /// Cells of all tables so far.
    boxes: usize,
    tables: Vec<Table>,
    paragraphs: Vec<Paragraph>,
    look: Run,
    extent: Option<(f32, f32)>,
    parts: &'a Parts,
}

pub fn read(parts: &Parts) -> Option<Paper> {
    let main = main(parts)?;
    let folder = main.rsplit_once('/').map_or("", |s| s.0);
    let part = |name: &str| parts.get(&format!("{folder}/{name}"));
    let mut reader = Reader {
        styles: part("styles.xml").map_or_else(HashMap::new, |x| styles(x)),
        numbering: part("numbering.xml").map_or_else(Numbering::default, |x| word_list::read(x)),
        relations: HashMap::new(),
        linked: HashMap::new(),
        paper: Paper::default(),
        notes: Vec::new(),
        all_notes: HashMap::new(),
        flows: vec![Flow::default()],
        boxes: 0,
        tables: Vec::new(),
        paragraphs: Vec::new(),
        look: Run::default(),
        extent: None,
        parts,
    };
    for (kind, file) in [("f", "footnotes.xml"), ("e", "endnotes.xml")] {
        reader.read_notes(kind, &format!("{folder}/{file}"));
    }
    reader.relations = relations(parts, &main);
    let xml = parts.get(&main)?;
    if !xml.contains("body") {
        return None;
    }
    reader.body(&mut nodes(xml), None);
    let mut blocks = reader.flows.drain(..).next()?.done();
    let mut open: Vec<Block> = Vec::new();
    for (i, key) in reader.notes.iter().enumerate() {
        if let Some(note) = reader.all_notes.remove(key) {
            open.push(super::nested(vec![Point {
                level: 0,
                label: Some(format!("[{}]", i + 1)),
                blocks: note,
            }]));
        }
    }
    if !open.is_empty() {
        blocks.push(Block::Rule);
        blocks.append(&mut open);
    }
    reader.paper.text.blocks = blocks;
    Some(reader.paper)
}

/// The text is where the package says, mostly `word/document.xml`.
fn main(parts: &Parts) -> Option<String> {
    const USUAL: &str = "word/document.xml";
    let said = parts.get("_rels/.rels").and_then(|xml| {
        nodes(xml).find_map(|node| match node {
            Node::Open(tag) if tag.name == "Relationship" => {
                let kind = tag.get("Type")?;
                let target = tag.get("Target")?;
                let own = kind.ends_with("/officeDocument");
                own.then(|| super::within("", &target))
            }
            _ => None,
        })
    });
    said.filter(|s| parts.contains_key(s))
        .or_else(|| parts.contains_key(USUAL).then(|| USUAL.to_owned()))
}

fn styles(xml: &str) -> HashMap<String, Style> {
    let mut out = HashMap::new();
    let mut open: Option<(String, Style)> = None;
    let mut all = nodes(xml);
    while let Some(node) = all.next() {
        match node {
            Node::Open(tag) if tag.name == "style" => {
                open = tag.get("styleId").map(|id| (id.into(), Style::default()));
            }
            Node::Close("style") => out.extend(open.take()),
            Node::Open(tag) => {
                let Some((_, style)) = &mut open else {
                    continue;
                };
                match tag.name {
                    "name" => style.name = tag.get("val").unwrap_or_default().to_lowercase(),
                    "basedOn" => style.parent = tag.get("val").map(Into::into),
                    "outlineLvl" => style.outline = tag.number("val"),
                    "ilvl" => style.number.level = tag.number("val"),
                    "numId" => style.number.list = tag.number("val"),
                    "b" => style.strong = Some(tag.on()),
                    "i" => style.slanted = Some(tag.on()),
                    "strike" => style.struck = Some(tag.on()),
                    // Looks of parts of a table are not those of its text.
                    "tblStylePr" => all.leave(),
                    _ => {}
                }
            }
            _ => {}
        }
    }
    out
}

impl Reader<'_> {
    /// `f` or `e` and the number are the key of a note.
    fn read_notes(&mut self, kind: &str, file: &str) {
        let Some(xml) = self.parts.get(file) else {
            return;
        };
        self.relations = relations(self.parts, file);
        let mut all = nodes(xml);
        while let Some(node) = all.next() {
            let Node::Open(tag) = node else { continue };
            // Those with a type are lines between text and notes.
            let own = matches!(tag.name, "footnote" | "endnote") && tag.get("type").is_none();
            if let (true, Some(id)) = (own, tag.get("id")) {
                self.body(&mut all, Some(tag.name));
                let flow = self.flows.first_mut().map(std::mem::take);
                let blocks = flow.map_or_else(Vec::new, Flow::done);
                self.all_notes.insert(format!("{kind}{id}"), blocks);
            }
        }
    }

    /// Read until `end` closes.
    fn body(&mut self, all: &mut Nodes, end: Option<&str>) {
        while let Some(node) = all.next() {
            match node {
                Node::Open(tag) => self.open(tag, all),
                Node::Close(name) if Some(name) == end => break,
                Node::Close(name) => self.close(name),
                Node::Text(_) => {}
            }
            let blocks = self.flows.iter().map(Flow::len).sum::<usize>();
            if blocks > MOST_BLOCKS || self.boxes > MOST_BOXES {
                break;
            }
        }
        // What was left open belongs to the text all the same.
        while !self.paragraphs.is_empty() {
            self.close("p");
        }
        while !self.tables.is_empty() {
            self.close("tc");
            self.close("tbl");
        }
        self.flows.truncate(1);
    }

    fn open(&mut self, tag: Tag, all: &mut Nodes) {
        match tag.name {
            "p" => self.paragraphs.push(Paragraph::default()),
            "pPr" => self.paragraph(all),
            "r" => self.look = self.base(),
            "rPr" => self.run(all),
            "t" => {
                let text = all.text();
                self.say(&text);
            }
            "tab" | "ptab" => self.say("\u{a0}\u{a0}\u{a0} "),
            "br" | "cr" if tag.get("type").is_none() => self.say("\n"),
            "noBreakHyphen" => self.say("\u{2011}"),
            "hyperlink" => {
                let id = tag.get("id");
                let target = id.and_then(|id| self.relations.get(&*id));
                let target = target.filter(|t| t.1 && is_link(&t.0));
                if let Some((address, _)) = target {
                    // The same one may be used a million times.
                    let links = &mut self.paper.text.links;
                    let at = *self.linked.entry(address.clone()).or_insert_with(|| {
                        links.push(address.clone());
                        links.len() - 1
                    });
                    self.look.link = Some(at);
                }
            }
            "footnoteReference" | "endnoteReference" => {
                let kind = &tag.name[..1];
                if let Some(id) = tag.get("id") {
                    let key = format!("{kind}{id}");
                    if self.all_notes.contains_key(&key) {
                        self.notes.push(key);
                        self.say(&format!("[{}]", self.notes.len()));
                    }
                }
            }
            "extent" => {
                let side = |name| tag.number::<f32>(name).map(|v| v / EMU);
                self.extent = side("cx").zip(side("cy"));
            }
            "blip" => self.picture(tag.get("embed").as_deref()),
            "imagedata" => self.picture(tag.get("id").as_deref()),
            "tbl" if self.tables.len() < DEEPEST => self.tables.push(Table::default()),
            "tbl" => all.leave(),
            "tblStyle" => {
                let plain = tag.get("val").and_then(|id| {
                    let name = &self.styles.get(&*id)?.name;
                    Some(matches!(
                        name.as_str(),
                        "table grid" | "normal table" | "table grid light"
                    ))
                });
                if let Some(table) = self.tables.last_mut() {
                    table.styled = plain == Some(false);
                }
            }
            "tblLook" => {
                let bits = tag.get("val");
                let bits = bits.and_then(|v| u32::from_str_radix(&v, 16).ok());
                let first = match tag.get("firstRow") {
                    Some(v) => &*v == "1",
                    None => bits.is_some_and(|b| b & 0x20 != 0),
                };
                if let Some(table) = self.tables.last_mut() {
                    table.first = first;
                }
            }
            "tblHeader" => {
                if let Some(table) = self.tables.last_mut() {
                    table.head |= tag.on();
                }
            }
            "tr" => {
                if let Some(table) = self.tables.last_mut() {
                    table.rows.push(Vec::new());
                }
            }
            "tc" if !self.tables.is_empty() => {
                self.boxes += 1;
                self.flows.push(Flow::default());
            }
            "gridSpan" => {
                let more = tag.number("val").unwrap_or(1usize).clamp(1, 64) - 1;
                let row = self.tables.last_mut().and_then(|t| t.rows.last_mut());
                // Goes before the cell it belongs to and is put behind it.
                if let Some(row) = row {
                    self.boxes += more;
                    row.extend(std::iter::repeat_with(Vec::new).take(more));
                    let at = row.len() - more;
                    self.spans(at);
                }
            }
            "del" | "moveFrom" | "Fallback" | "instrText" | "delText" | "sectPr" | "sdtPr"
            | "sdtEndPr" | "tblPrChange" | "trPrChange" | "tcPrChange" => all.leave(),
            _ => {}
        }
    }

    /// The cell being read goes to this place of its row.
    fn spans(&mut self, at: usize) {
        if let Some(flow) = self.flows.last_mut() {
            flow.at = Some(at);
        }
    }

    fn close(&mut self, name: &str) {
        match name {
            "p" => self.end_paragraph(),
            "r" => {
                let link = self.look.link;
                self.look = Run {
                    link,
                    ..Run::default()
                };
            }
            "hyperlink" => self.look.link = None,
            "tc" if self.flows.len() > 1 => {
                let Some(flow) = self.flows.pop() else { return };
                let row = self.tables.last_mut().and_then(|t| t.rows.last_mut());
                if let Some(row) = row {
                    let at = flow.at.unwrap_or(row.len()).min(row.len());
                    row.insert(at, flow.done());
                }
            }
            "tbl" => {
                let Some(table) = self.tables.pop() else {
                    return;
                };
                let strong = table.rows.first().is_some_and(|r| super::strong(r));
                let head = table.head || strong || table.first && table.styled;
                let blocks = super::table(table.rows, head);
                if let Some(flow) = self.flows.last_mut() {
                    blocks.into_iter().for_each(|b| flow.put(b));
                }
            }
            _ => {}
        }
    }

    fn say(&mut self, text: &str) {
        if let Some(paragraph) = self.paragraphs.last_mut() {
            say(&mut paragraph.runs, &self.look, text);
        }
    }

    fn picture(&mut self, id: Option<&str>) {
        let extent = self.extent.take();
        let target = id.and_then(|id| self.relations.get(id)).filter(|t| !t.1);
        let (Some((name, _)), Some(paragraph)) = (target, self.paragraphs.last_mut()) else {
            return;
        };
        if let Some(size) = extent {
            self.paper.sizes.entry(name.clone()).or_insert(size);
        }
        let picture = super::picture_of(name.clone());
        paragraph.pictures.push(picture);
    }

    /// The first of `of` that a style or one it is based on says.
    fn styled<T>(&self, id: Option<&str>, of: impl Fn(&Style) -> Option<T>) -> Option<T> {
        let mut style = self.styles.get(id?);
        for _ in 0..DEEPEST {
            let own = style?;
            if let Some(found) = of(own) {
                return Some(found);
            }
            style = self.styles.get(own.parent.as_deref()?);
        }
        None
    }

    fn looks(&self, id: Option<&str>, look: &mut Run) {
        if let Some(on) = self.styled(id, |s| s.strong) {
            look.strong = on;
        }
        if let Some(on) = self.styled(id, |s| s.slanted) {
            look.slanted = on;
        }
        if let Some(on) = self.styled(id, |s| s.struck) {
            look.struck = on;
        }
    }

    /// How a run of this paragraph looks when it says nothing itself.
    fn base(&self) -> Run {
        let mut look = Run {
            link: self.look.link,
            ..Run::default()
        };
        let paragraph = self.paragraphs.last();
        self.looks(paragraph.and_then(|p| p.style.as_deref()), &mut look);
        look
    }

    fn run(&mut self, all: &mut Nodes) {
        while let Some(node) = all.next() {
            match node {
                Node::Close("rPr") => return,
                Node::Open(tag) => match tag.name {
                    "rStyle" => {
                        let mut look = self.look.clone();
                        self.looks(tag.get("val").as_deref(), &mut look);
                        self.look = look;
                    }
                    "b" => self.look.strong = tag.on(),
                    "i" => self.look.slanted = tag.on(),
                    "strike" | "dstrike" => self.look.struck = tag.on(),
                    "rPrChange" => all.leave(),
                    _ => {}
                },
                _ => {}
            }
        }
    }

    fn paragraph(&mut self, all: &mut Nodes) {
        let mut own = self.paragraphs.pop().unwrap_or_default();
        while let Some(node) = all.next() {
            match node {
                Node::Close("pPr") => break,
                Node::Open(tag) => match tag.name {
                    "pStyle" => own.style = tag.get("val").map(Into::into),
                    "ilvl" => own.number.level = tag.number("val"),
                    "numId" => own.number.list = tag.number("val"),
                    "outlineLvl" => own.outline = tag.number("val"),
                    "rPr" | "pPrChange" | "sectPr" => all.leave(),
                    _ => {}
                },
                _ => {}
            }
        }
        self.paragraphs.push(own);
    }

    fn end_paragraph(&mut self) {
        let Some(own) = self.paragraphs.pop() else {
            return;
        };
        let style = own.style.as_deref();
        let list = own.number.list.or(self.styled(style, |s| s.number.list));
        let level = own.number.level.or(self.styled(style, |s| s.number.level));
        let level = level.unwrap_or(0).min(LEVELS - 1);
        let outline = own.outline.or(self.styled(style, |s| s.outline));
        let title = style
            .and_then(|s| self.styles.get(s))
            .is_some_and(|s| s.name == "title");
        let head = match outline {
            Some(level) if level < LEVELS => Some(level as u8 + 1),
            _ => title.then_some(1),
        };
        let label = list
            .filter(|l| *l > 0)
            .map(|l| self.numbering.next(l, level));
        let Some(flow) = self.flows.last_mut() else {
            return;
        };
        let mut runs = own.runs;
        if runs.iter().any(|r| !r.text.trim().is_empty()) {
            match (head, label) {
                (Some(level), label) => {
                    if let Some(Label::Number(label)) = label {
                        runs.insert(0, plain(label + "\u{a0} "));
                    }
                    flow.put(Block::Head(level, runs));
                }
                (None, Some(Label::Dot)) => flow.point(Point {
                    level,
                    label: None,
                    blocks: vec![Block::Text(runs)],
                }),
                (None, Some(Label::Number(label))) => flow.point(Point {
                    level,
                    label: Some(label),
                    blocks: vec![Block::Text(runs)],
                }),
                (None, _) => flow.put(Block::Text(runs)),
            }
        }
        own.pictures.into_iter().for_each(|p| flow.put(p));
    }
}

fn plain(text: String) -> Run {
    Run {
        text,
        ..Run::default()
    }
}
