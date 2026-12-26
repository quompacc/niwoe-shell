//! Markdown laid out as a page: rows of words, and the shapes between
//! them. Everything in logical pixels from the page's upper left.

use std::ops::Range;

use niwoe_scene::kit::Rect;
use niwoe_tokens::Preview;

use crate::faces::{Face, Faces};
use crate::mark::{Block, Document, Item, Run, Runs, Side};

const M: Preview = Preview::DEFAULT;

/// Words set in one look at one place.
#[derive(Debug, Clone)]
pub struct Piece {
    pub x: f32,
    pub width: f32,
    pub face: Face,
    pub size: f32,
    /// Its bytes in [`Page::plain`].
    pub at: Range<usize>,
    pub look: Look,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Look {
    pub dim: bool,
    pub code: bool,
    pub struck: bool,
    pub link: Option<usize>,
}

#[derive(Debug, Clone)]
pub struct Row {
    pub top: f32,
    pub height: f32,
    pub baseline: f32,
    pub pieces: Range<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Shape {
    /// The box behind a quote or code.
    Box(Rect),
    /// The head of a table.
    Head(Rect),
    Line(Rect),
    Dot(Rect),
    Check(Rect, bool),
    /// A picture by its number.
    Picture(Rect, usize),
}

/// How large a picture is, once it is known: `None` while it is read,
/// zero when there is none.
pub type Sizes<'a> = &'a dyn Fn(&str) -> Option<(f32, f32)>;

#[derive(Debug, Default)]
pub struct Page {
    pub plain: String,
    pub rows: Vec<Row>,
    pub pieces: Vec<Piece>,
    pub shapes: Vec<Shape>,
    pub links: Vec<String>,
    pub pictures: Vec<String>,
    /// Headings as links name them, and where they are.
    pub heads: Vec<(String, f32)>,
    pub height: f32,
}

pub struct Setter<'a> {
    pub page: Page,
    pub faces: &'a mut Faces,
    sizes: Sizes<'a>,
    pub y: f32,
}

/// How a paragraph is set.
#[derive(Clone, Copy)]
pub struct Style {
    pub size: f32,
    pub leading: f32,
    pub strong: bool,
    pub dim: bool,
}

pub const BODY: Style = Style {
    size: M.body,
    leading: M.leading,
    strong: false,
    dim: false,
};

/// Set `doc` into `width` pixels.
pub fn set(doc: &Document, width: f32, faces: &mut Faces, sizes: Sizes) -> Page {
    let mut setter = Setter {
        page: Page {
            links: doc.links.clone(),
            ..Page::default()
        },
        faces,
        sizes,
        y: 0.0,
    };
    setter.blocks(&doc.blocks, 0.0, width.max(80.0), false);
    setter.page.height = setter.y;
    setter.page
}

impl Setter<'_> {
    fn blocks(&mut self, blocks: &[Block], x: f32, room: f32, dim: bool) {
        for (i, block) in blocks.iter().enumerate() {
            if i > 0 {
                self.y += match block {
                    Block::Head(..) => M.head_gap as f32,
                    // A list within a point belongs to it.
                    Block::List(..) if matches!(blocks[i - 1], Block::Text(_)) => M.item_gap as f32,
                    _ => M.gap as f32,
                };
            }
            self.block(block, x, room, dim);
        }
    }

    fn block(&mut self, block: &Block, x: f32, room: f32, dim: bool) {
        match block {
            Block::Head(level, runs) => {
                let from = self.page.plain.len();
                let style = Style {
                    size: M.heads[usize::from(*level - 1).min(3)],
                    leading: M.head_leading,
                    strong: true,
                    dim,
                };
                let top = self.y;
                self.text(runs, x, room, style, Side::Left);
                let name = slug(&self.page.plain[from..]);
                self.page.heads.push((name, top));
            }
            Block::Text(runs) => self.text(runs, x, room, Style { dim, ..BODY }, Side::Left),
            Block::Quote(blocks) => self.boxed(x, room, |s, x, room| {
                s.blocks(blocks, x, room, true);
            }),
            Block::Code(_, code) => self.boxed(x, room, |s, x, room| s.code(code, x, room)),
            Block::List(first, items) => self.list(*first, items, x, room, dim),
            Block::Table(sides, rows) => self.table(sides, rows, x, room),
            Block::Rule => {
                let line = Rect::new(x, self.y + 4.0, room, 1.0);
                self.page.shapes.push(Shape::Line(line));
                self.y += 9.0;
            }
            Block::Picture(address, alt) => self.picture(address, alt, x, room),
        }
    }

    /// `inner` with a filled box behind it.
    fn boxed(&mut self, x: f32, room: f32, inner: impl FnOnce(&mut Self, f32, f32)) {
        let (pad, side) = (M.box_pad as f32, M.box_side as f32);
        let (top, slot) = (self.y, self.page.shapes.len());
        self.page.shapes.push(Shape::Box(Rect::default()));
        self.y += pad;
        inner(self, x + side, (room - 2.0 * side).max(40.0));
        self.y += pad;
        let area = Rect::new(x, top, room, self.y - top);
        self.page.shapes[slot] = Shape::Box(area);
    }

    fn code(&mut self, code: &str, x: f32, room: f32) {
        let runs = |line: &str| {
            vec![Run {
                text: line.replace('\t', "    "),
                ..Run::default()
            }]
        };
        let cell = self.faces.width(Face::Fixed, "0", M.code).max(1.0);
        let most = (room / cell).max(8.0) as usize;
        for line in code.split('\n') {
            let run = &runs(line)[0];
            // Long lines go on below; the blanks of code stay.
            let mut rest = run.text.as_str();
            loop {
                let cut = rest.char_indices().nth(most).map_or(rest.len(), |(i, _)| i);
                self.fixed_row(&rest[..cut], x);
                rest = &rest[cut..];
                if rest.is_empty() {
                    break;
                }
            }
            self.page.plain.push('\n');
        }
    }

    fn fixed_row(&mut self, text: &str, x: f32) {
        let from = self.page.plain.len();
        self.page.plain.push_str(text);
        let width = self.faces.width(Face::Fixed, text, M.code);
        let first = self.page.pieces.len();
        self.page.pieces.push(Piece {
            x,
            width,
            face: Face::Fixed,
            size: M.code,
            at: from..self.page.plain.len(),
            look: Look::default(),
        });
        self.row(first, M.code, M.leading);
    }

    /// What was put since `first` is a row; go on below it.
    fn row(&mut self, first: usize, size: f32, leading: f32) {
        let height = (size * leading).round();
        let (ascent, descent) = self.faces.line(Face::Body, size);
        self.page.rows.push(Row {
            top: self.y,
            height,
            baseline: self.y + (height - ascent - descent) / 2.0 + ascent,
            pieces: first..self.page.pieces.len(),
        });
        self.y += height;
    }

    fn list(&mut self, first: Option<u64>, items: &[Item], x: f32, room: f32, dim: bool) {
        let mut indent = M.indent as f32;
        let number = |i: usize| match &items[i].label {
            Some(label) => Some(label.clone()),
            None => first.map(|f| format!("{}.", f.saturating_add(i as u64))),
        };
        let labelled = items.iter().any(|i| i.label.is_some());
        // Counted ones only get wider; labels are of any width.
        let from = match labelled {
            true => 0,
            false => items.len().saturating_sub(1),
        };
        for label in (from..items.len()).filter_map(number) {
            let width = self.faces.width(Face::Body, &label, M.body);
            indent = indent.max((width + M.item_gap as f32).min(room / 3.0));
        }
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                self.y += M.item_gap as f32;
            }
            let top = self.y;
            let (rows, height) = (self.page.rows.len(), (M.body * M.leading).round());
            let middle = |side: i32| top + (height - side as f32) / 2.0;
            let mut left = indent;
            if let Some(done) = item.done {
                let side = M.check;
                let area = Rect::new(x, middle(side).round(), side as f32, side as f32);
                self.page.shapes.push(Shape::Check(area, done));
                left = left.max(side as f32 + 10.0);
            } else if first.is_none() && item.label.is_none() {
                let side = M.dot;
                let area = Rect::new(x + 4.0, middle(side).round(), side as f32, side as f32);
                self.page.shapes.push(Shape::Dot(area));
            }
            let number = number(i).filter(|_| item.done.is_none());
            let marked = usize::from(number.is_some());
            if let Some(number) = number {
                self.number(&number, x + left - M.item_gap as f32);
            }
            self.blocks(&item.blocks, x + left, (room - left).max(40.0), dim);
            match self.page.rows.get(rows + marked).map(|r| r.baseline) {
                // The number stands on the line of its text.
                Some(baseline) if marked > 0 => self.page.rows[rows].baseline = baseline,
                Some(_) => {}
                None => self.y = self.y.max(top + height),
            }
        }
    }

    /// The number of a point, right against its text.
    fn number(&mut self, number: &str, end: f32) {
        let from = self.page.plain.len();
        let first = self.page.pieces.len();
        let width = self.faces.width(Face::Body, number, M.body);
        self.page.plain.push_str(number);
        self.page.pieces.push(Piece {
            x: end - width,
            width,
            face: Face::Body,
            size: M.body,
            at: from..self.page.plain.len(),
            look: Look {
                dim: true,
                ..Look::default()
            },
        });
        self.page.plain.push(' ');
        let top = self.y;
        self.row(first, M.body, M.leading);
        self.y = top;
    }

    fn picture(&mut self, address: &str, alt: &str, x: f32, room: f32) {
        match (self.sizes)(address) {
            Some((w, h)) if w > 0.0 && h > 0.0 => {
                let shrink = (room / w).min(1.0);
                let area = Rect::new(x, self.y.round(), w * shrink, h * shrink);
                let known = self.page.pictures.iter().position(|p| p == address);
                let i = known.unwrap_or(self.page.pictures.len());
                if known.is_none() {
                    self.page.pictures.push(address.to_owned());
                }
                self.page.shapes.push(Shape::Picture(area, i));
                self.y = area.bottom();
            }
            _ => {
                let known = self.page.pictures.iter().any(|p| p == address);
                if !known {
                    self.page.pictures.push(address.to_owned());
                }
                let said = if alt.is_empty() { address } else { alt };
                let runs = vec![Run {
                    text: said.to_owned(),
                    slanted: true,
                    ..Run::default()
                }];
                self.text(&runs, x, room, Style { dim: true, ..BODY }, Side::Left);
            }
        }
    }

    // ---- paragraphs ----

    pub fn text(&mut self, runs: &Runs, x: f32, room: f32, style: Style, side: Side) {
        let first_row = self.page.rows.len();
        let mut first = self.page.pieces.len();
        let mut pen = 0.0f32;
        // Pieces of the word that is being put together.
        let mut word = first;
        for run in runs {
            let look = Look {
                dim: style.dim,
                code: run.code,
                struck: run.struck,
                link: run.link,
            };
            let (face, size) = match (run.code, run.strong || style.strong, run.slanted) {
                (true, strong, _) => (
                    if strong {
                        Face::FixedStrong
                    } else {
                        Face::Fixed
                    },
                    style.size * M.code / M.body,
                ),
                (_, true, true) => (Face::StrongSlanted, style.size),
                (_, true, _) => (Face::Strong, style.size),
                (_, _, true) => (Face::Slanted, style.size),
                _ => (Face::Body, style.size),
            };
            for part in parts(&run.text) {
                let blank = part.starts_with(char::is_whitespace);
                if part == "\n" {
                    self.page.plain.push('\n');
                    self.row(first, style.size, style.leading);
                    (first, pen) = (self.page.pieces.len(), 0.0);
                    word = first;
                    continue;
                }
                let part = if blank { " " } else { part };
                let mut rest = part;
                while !rest.is_empty() {
                    let mut width = self.faces.width(face, rest, size);
                    let mut cut = rest.len();
                    if !blank && pen + width > room {
                        if word > first {
                            // The word goes to the next row, with all of it.
                            let from = self.page.pieces.get(word).map_or(pen, |p| p.x - x);
                            let end = self.page.pieces.len();
                            for p in &mut self.page.pieces[word..end] {
                                p.x -= from;
                            }
                            let moved = self.page.pieces.split_off(word);
                            self.row(first, style.size, style.leading);
                            first = self.page.pieces.len();
                            word = first;
                            self.page.pieces.extend(moved);
                            pen -= from;
                            continue;
                        }
                        // One word wider than the row: cut it anywhere.
                        (cut, width) = self.fitting(face, rest, size, room - pen);
                        if cut == 0 {
                            if self.page.pieces.len() > first {
                                self.row(first, style.size, style.leading);
                                (first, pen) = (self.page.pieces.len(), 0.0);
                                word = first;
                                continue;
                            }
                            cut = rest.chars().next().map_or(1, char::len_utf8);
                            width = self.faces.width(face, &rest[..cut], size);
                        }
                    }
                    let from = self.page.plain.len();
                    self.page.plain.push_str(&rest[..cut]);
                    // A blank at the end of a row takes no room.
                    let shown = if blank {
                        width.min((room - pen).max(0.0))
                    } else {
                        width
                    };
                    self.page.pieces.push(Piece {
                        x: x + pen,
                        width: shown,
                        face,
                        size,
                        at: from..from + cut,
                        look,
                    });
                    pen += width;
                    rest = &rest[cut..];
                    if !rest.is_empty() {
                        self.row(first, style.size, style.leading);
                        (first, pen) = (self.page.pieces.len(), 0.0);
                        word = first;
                    }
                }
                if blank {
                    word = self.page.pieces.len();
                }
            }
        }
        if self.page.pieces.len() > first || self.page.rows.len() == first_row {
            self.row(first, style.size, style.leading);
        }
        self.page.plain.push('\n');
        self.align(first_row, x, room, side);
    }

    /// The bytes of `s` that fit into `room`, and their width.
    fn fitting(&mut self, face: Face, s: &str, size: f32, room: f32) -> (usize, f32) {
        let mut buf = [0; 4];
        let (mut end, mut width) = (0, 0.0);
        for c in s.chars() {
            let w = self.faces.width(face, c.encode_utf8(&mut buf), size);
            if width + w > room {
                break;
            }
            width += w;
            end += c.len_utf8();
        }
        (end, width)
    }

    fn align(&mut self, first_row: usize, x: f32, room: f32, side: Side) {
        let share = match side {
            Side::Left => return,
            Side::Middle => 0.5,
            Side::Right => 1.0,
        };
        for row in &self.page.rows[first_row..] {
            let pieces = &mut self.page.pieces[row.pieces.clone()];
            let end = pieces.last().map_or(x, |p| p.x + p.width);
            let by = ((x + room - end) * share).max(0.0);
            pieces.iter_mut().for_each(|p| p.x += by);
        }
    }
}

/// Words, stretches of blanks, and forced ends of a line.
fn parts(s: &str) -> impl Iterator<Item = &str> {
    let mut rest = s;
    std::iter::from_fn(move || {
        let first = rest.chars().next()?;
        let blank = |c: char| c.is_whitespace() && c != '\u{a0}' && c != '\n';
        let end = match first {
            '\n' => 1,
            _ if blank(first) => rest.find(|c| !blank(c)).unwrap_or(rest.len()),
            _ => rest.find(|c| blank(c) || c == '\n').unwrap_or(rest.len()),
        };
        let part = &rest[..end];
        rest = &rest[end..];
        Some(part)
    })
}

/// The name of a heading in links, as GitHub makes it.
fn slug(head: &str) -> String {
    let head = head.trim().to_lowercase();
    let keep = |c: char| c.is_alphanumeric() || matches!(c, ' ' | '-' | '_' | '\n');
    let kept = head.chars().filter(|c| keep(*c));
    kept.map(|c| if matches!(c, ' ' | '\n') { '-' } else { c })
        .collect()
}

impl Page {
    /// The byte of [`Page::plain`] nearest to a place on the page.
    pub fn at(&self, faces: &mut Faces, x: f32, y: f32) -> usize {
        // The row at this height that is nearest to the side: cells of a
        // table stand beside each other.
        let far = |r: &Row| {
            let up = (r.top - y).max(y - r.top - r.height).max(0.0);
            let pieces = &self.pieces[r.pieces.clone()];
            let from = pieces.first().map_or(0.0, |p| p.x);
            let to = pieces.last().map_or(0.0, |p| p.x + p.width);
            (up, (from - x).max(x - to).max(0.0))
        };
        let near = |a: &&Row, b: &&Row| {
            let (a, b) = (far(a), far(b));
            a.0.total_cmp(&b.0).then(a.1.total_cmp(&b.1))
        };
        let Some(row) = self.rows.iter().min_by(near) else {
            return 0;
        };
        let pieces = &self.pieces[row.pieces.clone()];
        let Some(last) = pieces.last() else {
            return 0;
        };
        let piece = pieces.iter().find(|p| x < p.x + p.width).unwrap_or(last);
        piece.at.start + self.within(faces, piece, x - piece.x)
    }

    fn within(&self, faces: &mut Faces, piece: &Piece, x: f32) -> usize {
        let text = &self.plain[piece.at.clone()];
        let (mut buf, mut pen) = ([0; 4], 0.0);
        for (i, c) in text.char_indices() {
            let w = faces.width(piece.face, c.encode_utf8(&mut buf), piece.size);
            if x < pen + w / 2.0 {
                return i;
            }
            pen += w;
        }
        text.len()
    }

    /// Where bytes `range` of `piece` are, from its left.
    pub fn span(&self, faces: &mut Faces, piece: &Piece, range: Range<usize>) -> (f32, f32) {
        let from = range.start.max(piece.at.start);
        let to = range.end.min(piece.at.end).max(from);
        let mut width = |to: usize| {
            let text = &self.plain[piece.at.start..to];
            faces.width(piece.face, text, piece.size).min(piece.width)
        };
        (width(from), width(to))
    }

    /// The piece under a place, for links.
    pub fn piece(&self, x: f32, y: f32) -> Option<&Piece> {
        let rows = self.rows.iter();
        let mut rows = rows.filter(|r| y >= r.top && y < r.top + r.height);
        rows.find_map(|r| {
            let mut pieces = self.pieces[r.pieces.clone()].iter();
            pieces.find(|p| x >= p.x && x < p.x + p.width)
        })
    }

    /// The top of the row that shows byte `at`.
    pub fn top_of(&self, at: usize) -> Option<f32> {
        let has = |r: &&Row| {
            let mut pieces = self.pieces[r.pieces.clone()].iter();
            pieces.any(|p| p.at.contains(&at))
        };
        self.rows.iter().find(has).map(|r| r.top)
    }

    /// The word around byte `at`.
    pub fn word(&self, at: usize) -> Range<usize> {
        let blank = |c: char| !c.is_alphanumeric() && c != '_';
        let from = self.plain[..at]
            .char_indices()
            .rfind(|(_, c)| blank(*c))
            .map_or(0, |(i, c)| i + c.len_utf8());
        let to = self.plain[at..].find(blank);
        from..to.map_or(self.plain.len(), |i| at + i)
    }
}

#[cfg(test)]
#[path = "page_tests.rs"]
mod tests;
