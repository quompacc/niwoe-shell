//! Markdown as blocks of text. Raw HTML is never run: its tags are left
//! out, what stands between them stays. Nothing is fetched.

use pulldown_cmark::{Alignment, CodeBlockKind, Event, HeadingLevel, Options, Parser, Tag, TagEnd};

/// Lists and quotes within each other, at most: deeper ones stay at this
/// depth. A file made of `>` alone must not exhaust the stack.
const DEEPEST: usize = 12;

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Run {
    pub text: String,
    pub strong: bool,
    pub slanted: bool,
    pub struck: bool,
    pub code: bool,
    /// Which of the links it belongs to.
    pub link: Option<usize>,
}

impl Run {
    /// Whether both look the same, whatever they say.
    pub fn same(&self, other: &Run) -> bool {
        let look = |r: &Run| (r.strong, r.slanted, r.struck, r.code, r.link);
        look(self) == look(other)
    }
}

pub type Runs = Vec<Run>;

#[derive(Debug, PartialEq)]
pub enum Block {
    /// Level from 1.
    Head(u8, Runs),
    Text(Runs),
    Code(String, String),
    Quote(Vec<Block>),
    /// Its first number, if it is a numbered one.
    List(Option<u64>, Vec<Item>),
    Table(Vec<Side>, Vec<Vec<Runs>>),
    /// Address and the text that stands for it.
    Picture(String, String),
    Rule,
}

#[derive(Debug, Default, PartialEq)]
pub struct Item {
    /// A box to tick: done or not.
    pub done: Option<bool>,
    /// Its number as an office document writes it: "2.1", "b)".
    pub label: Option<String>,
    pub blocks: Vec<Block>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    Left,
    Middle,
    Right,
}

#[derive(Debug, Default)]
pub struct Document {
    pub blocks: Vec<Block>,
    pub links: Vec<String>,
}

enum Open {
    Quote,
    List(Option<u64>, Vec<Item>),
    Item(Option<bool>),
}

#[derive(Default)]
struct Builder {
    done: Document,
    /// What is open, with the blocks it has so far.
    open: Vec<(Open, Vec<Block>)>,
    /// Containers too deep to be built.
    skipped: Vec<()>,
    runs: Runs,
    look: Run,
    strong: u32,
    slanted: u32,
    struck: u32,
    head: Option<u8>,
    code: Option<(String, String)>,
    table: Option<(Vec<Side>, Vec<Vec<Runs>>)>,
    picture: Option<(String, String)>,
    meta: bool,
}

pub fn read(text: &str) -> Document {
    let options = Options::ENABLE_TABLES
        | Options::ENABLE_TASKLISTS
        | Options::ENABLE_STRIKETHROUGH
        | Options::ENABLE_YAML_STYLE_METADATA_BLOCKS;
    let mut b = Builder::default();
    for event in Parser::new_ext(text, options) {
        b.event(event);
    }
    b.text_block();
    while !b.open.is_empty() {
        b.close();
    }
    b.done
}

impl Builder {
    fn put(&mut self, block: Block) {
        match self.open.last_mut() {
            Some((_, blocks)) => blocks.push(block),
            None => self.done.blocks.push(block),
        }
    }

    fn say(&mut self, text: &str, code: bool) {
        if let Some((_, alt)) = &mut self.picture {
            alt.push_str(text);
            return;
        }
        let look = Run {
            text: String::new(),
            strong: self.strong > 0,
            slanted: self.slanted > 0,
            struck: self.struck > 0,
            code,
            link: self.look.link,
        };
        match self.runs.last_mut() {
            Some(last) if last.same(&look) => {
                last.text.push_str(text);
            }
            _ => self.runs.push(Run {
                text: text.to_owned(),
                ..look
            }),
        }
    }

    /// The text so far is a paragraph.
    fn text_block(&mut self) {
        let runs = std::mem::take(&mut self.runs);
        if runs.iter().any(|r| !r.text.trim().is_empty()) {
            self.put(Block::Text(runs));
        }
    }

    fn enter(&mut self, open: Open) {
        self.text_block();
        if self.open.len() >= DEEPEST * 2 {
            self.skipped.push(());
        } else {
            self.open.push((open, Vec::new()));
        }
    }

    fn close(&mut self) {
        self.text_block();
        if self.skipped.pop().is_some() {
            return;
        }
        let Some((open, blocks)) = self.open.pop() else {
            return;
        };
        match open {
            Open::Quote => self.put(Block::Quote(blocks)),
            Open::List(first, items) => self.put(Block::List(first, items)),
            Open::Item(done) => {
                let item = Item {
                    done,
                    blocks,
                    ..Item::default()
                };
                match self.open.last_mut() {
                    Some((Open::List(_, items), _)) => items.push(item),
                    _ => item.blocks.into_iter().for_each(|b| self.put(b)),
                }
            }
        }
    }

    fn event(&mut self, event: Event) {
        match event {
            Event::Start(tag) => self.start(tag),
            Event::End(tag) => self.end(tag),
            Event::Text(text) => match &mut self.code {
                Some((_, code)) => code.push_str(&text),
                None if self.meta => {}
                None => self.say(&text, false),
            },
            Event::Code(text) => self.say(&text, true),
            Event::SoftBreak => self.say(" ", false),
            Event::HardBreak => self.say("\n", false),
            Event::Rule => {
                self.text_block();
                self.put(Block::Rule);
            }
            Event::TaskListMarker(done) => {
                if let Some((Open::Item(mark), _)) = self.open.last_mut() {
                    *mark = Some(done);
                }
            }
            Event::InlineHtml(tag) if tag.starts_with("<br") => self.say("\n", false),
            Event::Html(html) => {
                let text = between_tags(&html);
                self.say(&text, false);
            }
            _ => {}
        }
    }

    fn start(&mut self, tag: Tag) {
        match tag {
            Tag::Heading { level, .. } => {
                self.text_block();
                self.head = Some(match level {
                    HeadingLevel::H1 => 1,
                    HeadingLevel::H2 => 2,
                    HeadingLevel::H3 => 3,
                    _ => 4,
                });
            }
            Tag::BlockQuote(_) => self.enter(Open::Quote),
            Tag::List(first) => self.enter(Open::List(first, Vec::new())),
            Tag::Item => self.enter(Open::Item(None)),
            Tag::CodeBlock(kind) => {
                self.text_block();
                let lang = match kind {
                    CodeBlockKind::Fenced(lang) => lang.to_string(),
                    CodeBlockKind::Indented => String::new(),
                };
                self.code = Some((lang, String::new()));
            }
            Tag::Table(sides) => {
                self.text_block();
                let side = |a: &Alignment| match a {
                    Alignment::Center => Side::Middle,
                    Alignment::Right => Side::Right,
                    _ => Side::Left,
                };
                self.table = Some((sides.iter().map(side).collect(), Vec::new()));
            }
            Tag::TableHead | Tag::TableRow => {
                if let Some((_, rows)) = &mut self.table {
                    rows.push(Vec::new());
                }
            }
            Tag::Strong => self.strong += 1,
            Tag::Emphasis => self.slanted += 1,
            Tag::Strikethrough => self.struck += 1,
            Tag::Link { dest_url, .. } => {
                self.look.link = Some(self.done.links.len());
                self.done.links.push(dest_url.to_string());
            }
            Tag::Image { dest_url, .. } => {
                self.picture = Some((dest_url.to_string(), String::new()));
            }
            Tag::MetadataBlock(_) => self.meta = true,
            _ => {}
        }
    }

    fn end(&mut self, tag: TagEnd) {
        match tag {
            TagEnd::Paragraph | TagEnd::HtmlBlock => self.text_block(),
            TagEnd::Heading(_) => {
                let level = self.head.take().unwrap_or(1);
                let runs = std::mem::take(&mut self.runs);
                self.put(Block::Head(level, runs));
            }
            TagEnd::BlockQuote(_) | TagEnd::List(_) | TagEnd::Item => self.close(),
            TagEnd::CodeBlock => {
                if let Some((lang, mut code)) = self.code.take() {
                    if code.ends_with('\n') {
                        code.pop();
                    }
                    self.put(Block::Code(lang, code));
                }
            }
            TagEnd::Table => {
                if let Some((sides, rows)) = self.table.take() {
                    self.put(Block::Table(sides, rows));
                }
            }
            TagEnd::TableCell => {
                let runs = std::mem::take(&mut self.runs);
                if let Some(row) = self.table.as_mut().and_then(|t| t.1.last_mut()) {
                    row.push(runs);
                }
            }
            TagEnd::Strong => self.strong = self.strong.saturating_sub(1),
            TagEnd::Emphasis => self.slanted = self.slanted.saturating_sub(1),
            TagEnd::Strikethrough => self.struck = self.struck.saturating_sub(1),
            TagEnd::Link => self.look.link = None,
            TagEnd::Image => {
                if let Some((address, alt)) = self.picture.take() {
                    // In a table or a heading only its name has room.
                    if self.table.is_some() || self.head.is_some() {
                        self.say(&alt, false);
                    } else {
                        self.text_block();
                        self.put(Block::Picture(address, alt));
                    }
                }
            }
            TagEnd::MetadataBlock(_) => self.meta = false,
            _ => {}
        }
    }
}

/// What a line of HTML says without its tags.
fn between_tags(html: &str) -> String {
    let mut out = String::new();
    let mut rest = html;
    while let Some(i) = rest.find('<') {
        out.push_str(&rest[..i]);
        let end = match rest[i..].starts_with("<!--") {
            true => rest[i..].find("-->").map(|e| e + 3),
            false => rest[i..].find('>').map(|e| e + 1),
        };
        rest = end.map_or("", |e| &rest[i + e..]);
    }
    out.push_str(rest);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(runs: &Runs) -> String {
        runs.iter().map(|r| r.text.as_str()).collect()
    }

    #[test]
    fn the_blocks_of_a_file() {
        let d = read(
            "---\ntitel: x\n---\n# Regal\n\nVon **acht *Haltern***.\nWeiter\n\n- [x] a\n- [ ] b\n\n\
             > Zitat\n\n```sh\nls\n```\n\n3. drei\n   - tiefer\n\n---\n\n![Bild](a.png)",
        );
        assert!(matches!(&d.blocks[0], Block::Head(1, r) if plain(r) == "Regal"));
        let Block::Text(runs) = &d.blocks[1] else {
            panic!("{:?}", d.blocks)
        };
        assert_eq!(plain(runs), "Von acht Haltern. Weiter");
        assert!(runs[1].strong && !runs[1].slanted && runs[2].strong && runs[2].slanted);
        let Block::List(None, items) = &d.blocks[2] else {
            panic!("{:?}", d.blocks)
        };
        assert_eq!((items[0].done, items[1].done), (Some(true), Some(false)));
        assert!(matches!(&d.blocks[3], Block::Quote(b) if b.len() == 1));
        assert_eq!(d.blocks[4], Block::Code("sh".into(), "ls".into()));
        let Block::List(Some(3), items) = &d.blocks[5] else {
            panic!("{:?}", d.blocks)
        };
        assert!(matches!(items[0].blocks[1], Block::List(None, _)));
        assert_eq!(d.blocks[6], Block::Rule);
        assert_eq!(d.blocks[7], Block::Picture("a.png".into(), "Bild".into()));
    }

    #[test]
    fn tables_links_and_html() {
        let d = read("|a|b|\n|-|-:|\n|1|[x](http://y.z)|\n\n<p align=x>Text<!-- weg --></p>\n");
        let Block::Table(sides, rows) = &d.blocks[0] else {
            panic!("{:?}", d.blocks)
        };
        assert_eq!(sides, &[Side::Left, Side::Right]);
        assert_eq!(rows[1][1][0].link, Some(0));
        assert_eq!(d.links, ["http://y.z"]);
        assert!(matches!(&d.blocks[1], Block::Text(r) if plain(r).trim() == "Text"));
    }

    #[test]
    fn endless_nesting_stays_flat() {
        let d = read(&(">".repeat(20_000) + " a"));
        assert_eq!(d.blocks.len(), 1);
        read(&"- ".repeat(5_000));
        read(&"[".repeat(5_000));
        read(&"*a **b ".repeat(3_000));
    }
}
