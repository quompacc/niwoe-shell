//! The texts of LibreOffice (ODT): one file of XML, its looks in another.

use super::odf_style::{length, Styles, DEEPEST};
use super::xml::{nodes, Node, Nodes, Tag};
use super::{format, is_link, say, within, Flow, Paper, Parts, Point, MOST_BLOCKS};
use crate::mark::{Block, Run, Runs};

#[derive(Default)]
struct List {
    style: Option<String>,
    count: Option<u32>,
    /// What its point is called, until its first paragraph.
    label: Option<Option<String>>,
}

#[derive(Default)]
struct Paragraph {
    head: Option<u8>,
    runs: Runs,
    looks: Vec<Run>,
    pictures: Vec<Block>,
}

#[derive(Default)]
struct Table {
    rows: Vec<Vec<Vec<Block>>>,
    head: bool,
}

#[derive(Default)]
struct Reader {
    styles: Styles,
    paper: Paper,
    flows: Vec<Flow>,
    lists: Vec<List>,
    paragraphs: Vec<Paragraph>,
    tables: Vec<Table>,
    /// Lists around a table or a note do not go on within it.
    outer: Vec<Vec<List>>,
    notes: Vec<Vec<Block>>,
    /// The frame's size, until its first picture.
    frame: Option<Option<(f32, f32)>>,
}

pub fn text(parts: &Parts) -> Option<Paper> {
    let xml = parts.get("content.xml")?;
    let mut reader = Reader {
        styles: Styles::read(parts),
        flows: vec![Flow::default()],
        ..Reader::default()
    };
    let mut all = nodes(xml);
    all.find(|n| matches!(n, Node::Open(t) if t.name == "body"))?;
    while let Some(node) = all.next() {
        match node {
            Node::Open(tag) => reader.open(tag, &mut all),
            Node::Close(name) => reader.close(name),
            Node::Text(text) => reader.say(&text),
        }
        if reader.flows.iter().map(Flow::len).sum::<usize>() > MOST_BLOCKS {
            break;
        }
    }
    while !reader.paragraphs.is_empty() {
        reader.close("p");
    }
    let mut blocks = reader.flows.drain(..).next()?.done();
    if !reader.notes.is_empty() {
        blocks.push(Block::Rule);
    }
    for (i, note) in reader.notes.into_iter().enumerate() {
        blocks.push(super::nested(vec![Point {
            level: 0,
            label: Some(format!("[{}]", i + 1)),
            blocks: note,
        }]));
    }
    reader.paper.text.blocks = blocks;
    Some(reader.paper)
}

impl Reader {
    fn open(&mut self, tag: Tag, all: &mut Nodes) {
        match tag.name {
            "p" | "h" => self.begin(&tag),
            "span" => {
                let mut look = self.look();
                if let Some(name) = tag.get("style-name") {
                    self.styles.look("text", &name, &mut look);
                }
                self.push(look);
            }
            "a" => {
                let mut look = self.look();
                if let Some(address) = tag.get("href").filter(|a| is_link(a)) {
                    self.paper.text.links.push(address.into_owned());
                    look.link = Some(self.paper.text.links.len() - 1);
                }
                self.push(look);
            }
            "s" => {
                let blanks = tag.number("c").unwrap_or(1usize).min(64);
                self.say(&"\u{a0}".repeat(blanks));
            }
            "tab" => self.say("\u{a0}\u{a0}\u{a0} "),
            "line-break" => self.put("\n"),
            "list" => {
                let above = self.lists.last().and_then(|l| l.style.clone());
                let goes_on = tag.get("continue-numbering").as_deref() == Some("true");
                let style = tag.get("style-name").map(String::from).or(above);
                self.lists.push(List {
                    count: goes_on.then(|| self.last_count(style.as_deref())).flatten(),
                    style,
                    label: None,
                });
            }
            "list-item" => self.item(tag.number("start-value")),
            "frame" => {
                let side = |name| tag.get(name).and_then(|v| length(&v));
                self.frame = Some(side("width").zip(side("height")));
            }
            "image" => self.picture(&tag),
            "table" if self.tables.len() < DEEPEST => {
                self.tables.push(Table::default());
                self.outer.push(std::mem::take(&mut self.lists));
            }
            "table" => all.leave(),
            "table-header-rows" => {
                if let Some(table) = self.tables.last_mut() {
                    table.head |= table.rows.is_empty();
                }
            }
            "table-row" => {
                if let Some(table) = self.tables.last_mut() {
                    table.rows.push(Vec::new());
                }
            }
            "table-cell" | "covered-table-cell" if !self.tables.is_empty() => {
                self.flows.push(Flow::default());
            }
            "note-body" => {
                self.flows.push(Flow::default());
                self.outer.push(std::mem::take(&mut self.lists));
            }
            "tracked-changes"
            | "annotation"
            | "note-citation"
            | "title"
            | "desc"
            | "object"
            | "sequence-decls"
            | "forms"
            | "bibliography-configuration"
            | "index-title-template"
            | "table-of-content-source" => all.leave(),
            _ => {}
        }
    }

    fn close(&mut self, name: &str) {
        match name {
            "p" | "h" => self.end(),
            "span" | "a" => {
                if let Some(own) = self.paragraphs.last_mut() {
                    if own.looks.len() > 1 {
                        own.looks.pop();
                    }
                }
            }
            "list" => {
                if let Some(list) = self.lists.pop() {
                    self.keep_count(&list);
                }
            }
            "frame" => self.frame = None,
            "table-cell" | "covered-table-cell" if self.flows.len() > 1 => {
                let Some(flow) = self.flows.pop() else { return };
                if let Some(row) = self.tables.last_mut().and_then(|t| t.rows.last_mut()) {
                    row.push(flow.done());
                }
            }
            "table" => {
                let Some(table) = self.tables.pop() else {
                    return;
                };
                self.lists = self.outer.pop().unwrap_or_default();
                let head = table.head || table.rows.first().is_some_and(|r| super::strong(r));
                let blocks = super::table(table.rows, head);
                if let Some(flow) = self.flows.last_mut() {
                    blocks.into_iter().for_each(|b| flow.put(b));
                }
            }
            "note-body" if self.flows.len() > 1 => {
                let Some(flow) = self.flows.pop() else { return };
                self.lists = self.outer.pop().unwrap_or_default();
                self.notes.push(flow.done());
                let named = format!("[{}]", self.notes.len());
                self.put(&named);
            }
            _ => {}
        }
    }

    fn begin(&mut self, tag: &Tag) {
        let name = tag.get("style-name").unwrap_or_default();
        let mut look = Run::default();
        self.styles.look("paragraph", &name, &mut look);
        let title = self
            .styles
            .find("paragraph", &name, |s| s.title.then_some(1));
        let head = match tag.name {
            "h" => Some(tag.number("outline-level").unwrap_or(1u8).clamp(1, 9)),
            _ if &*name == "Title" => Some(1),
            _ => title,
        };
        self.paragraphs.push(Paragraph {
            head,
            looks: vec![look],
            ..Paragraph::default()
        });
    }

    fn end(&mut self) {
        let Some(own) = self.paragraphs.pop() else {
            return;
        };
        let level = self.lists.len();
        let Some(flow) = self.flows.last_mut() else {
            return;
        };
        let empty = own.runs.iter().all(|r| r.text.trim().is_empty());
        let label = self.lists.last_mut().and_then(|l| l.label.take());
        let mut runs = own.runs;
        match (own.head, label) {
            // The point is still to come.
            (_, Some(label)) if empty => {
                if let Some(list) = self.lists.last_mut() {
                    list.label = Some(label);
                }
            }
            _ if empty => {}
            (Some(head), label) => {
                if let Some(label) = label.flatten() {
                    let text = label + "\u{a0} ";
                    runs.insert(
                        0,
                        Run {
                            text,
                            ..Run::default()
                        },
                    );
                }
                flow.put(Block::Head(head, runs));
            }
            (None, Some(label)) => flow.point(Point {
                level: level - 1,
                label,
                blocks: vec![Block::Text(runs)],
            }),
            (None, None) => match flow.points.last_mut().filter(|_| level > 0) {
                // Another paragraph of the same point.
                Some(point) => point.blocks.push(Block::Text(runs)),
                None => flow.put(Block::Text(runs)),
            },
        }
        own.pictures.into_iter().for_each(|p| flow.put(p));
    }

    fn look(&self) -> Run {
        let own = self.paragraphs.last();
        own.and_then(|p| p.looks.last().cloned())
            .unwrap_or_default()
    }

    fn push(&mut self, look: Run) {
        if let Some(own) = self.paragraphs.last_mut() {
            own.looks.push(look);
        }
    }

    /// Line ends within the XML are blanks.
    fn say(&mut self, text: &str) {
        match text.contains(['\n', '\r', '\t']) {
            true => self.put(&text.replace(['\n', '\r', '\t'], " ")),
            false => self.put(text),
        }
    }

    fn put(&mut self, text: &str) {
        let look = self.look();
        if let Some(own) = self.paragraphs.last_mut() {
            say(&mut own.runs, &look, text);
        }
    }

    fn picture(&mut self, tag: &Tag) {
        // A frame may hold the same picture in several formats.
        let Some(size) = self.frame.take() else {
            return;
        };
        let name = tag.get("href").map(|h| within("", &h));
        let name = name.filter(|n| n.starts_with("Pictures/"));
        let (Some(name), Some(own)) = (name, self.paragraphs.last_mut()) else {
            return;
        };
        if let Some(size) = size {
            self.paper.sizes.entry(name.clone()).or_insert(size);
        }
        own.pictures.push(super::picture_of(name));
    }

    // ---- numbers of points ----

    fn item(&mut self, start: Option<u32>) {
        let depth = self.lists.len().min(DEEPEST);
        let style = self.lists.last().and_then(|l| l.style.as_deref());
        let levels = style.and_then(|s| self.styles.lists.get(s)).cloned();
        let own = levels.as_ref().and_then(|l| l.get(depth.checked_sub(1)?));
        let first = own.map_or(1, |l| l.start);
        let Some(list) = self.lists.last_mut() else {
            return;
        };
        list.count = Some(match (start, list.count) {
            (Some(start), _) => start,
            (None, Some(n)) => n.saturating_add(1),
            (None, None) => first,
        });
        let label = own.and_then(|level| {
            let kind = level.kind.as_ref()?;
            let from = depth.saturating_sub(level.shown.max(1));
            let mut parts = Vec::new();
            for (i, list) in self.lists.iter().enumerate().take(depth).skip(from) {
                let above = levels.as_ref().and_then(|l| l.get(i)?.kind.as_deref());
                let kind = above.unwrap_or(kind);
                parts.push(format::counted(list.count.unwrap_or(1), kind));
            }
            parts.retain(|p| !p.is_empty());
            let label = format!("{}{}{}", level.before, parts.join("."), level.after);
            Some(label.trim().to_owned()).filter(|l| !l.is_empty())
        });
        if let Some(list) = self.lists.last_mut() {
            list.label = Some(label);
        }
    }

    fn keep_count(&mut self, list: &List) {
        if let (Some(style), Some(count), true) = (&list.style, list.count, self.lists.is_empty()) {
            self.styles.counts.insert(style.clone(), count);
        }
    }

    fn last_count(&self, style: Option<&str>) -> Option<u32> {
        self.styles.counts.get(style?).copied()
    }
}
