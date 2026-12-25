//! The text being edited: lines, caret, selection, undo. Every change goes
//! through [`Editor::replace`]. Nothing here knows of windows.

use crate::cells;
use crate::wrap::Wrap;

/// A place in the text: line and byte, always between two characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub struct Pos {
    pub line: usize,
    pub at: usize,
}

/// Changes kept for undo, and how much text they may hold.
const MOST: usize = 10_000;
const MOST_BYTES: usize = 64 << 20;

/// What kind of change it was: typing goes back word by word, not letter
/// by letter.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Typed,
    Erased,
    Other,
}

#[derive(Debug)]
struct Change {
    at: Pos,
    old: String,
    new: String,
    /// Anchor and caret before.
    before: (Pos, Pos),
    kind: Kind,
}

/// Lines `line..line + old` have become `line..line + new`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Touched {
    pub line: usize,
    pub old: usize,
    pub new: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Go {
    Left,
    Right,
    WordLeft,
    WordRight,
    Up(usize),
    Down(usize),
    RowStart,
    RowEnd,
    Start,
    End,
}

#[derive(Debug)]
pub struct Editor {
    pub lines: Vec<String>,
    pub caret: Pos,
    /// The other end of the selection.
    pub anchor: Pos,
    /// The cell that going up and down keeps to.
    goal: Option<u32>,
    undo: Vec<Change>,
    redo: Vec<Change>,
    bytes: usize,
    /// How many changes the file has; `None`: it can no longer be reached.
    saved: Option<usize>,
    /// The next change does not join the last one.
    apart: bool,
    /// What the rows have to follow.
    pub touched: Vec<Touched>,
}

impl Editor {
    pub fn new(text: &str) -> Editor {
        Editor {
            lines: text.split('\n').map(str::to_owned).collect(),
            caret: Pos::default(),
            anchor: Pos::default(),
            goal: None,
            undo: Vec::new(),
            redo: Vec::new(),
            bytes: 0,
            saved: Some(0),
            apart: false,
            touched: Vec::new(),
        }
    }

    pub fn text(&self) -> String {
        self.lines.join("\n")
    }

    // ---- places ----

    pub fn end(&self) -> Pos {
        let line = self.lines.len() - 1;
        Pos {
            line,
            at: self.lines[line].len(),
        }
    }

    /// `pos`, moved to where a character begins in the text of now.
    pub fn valid(&self, pos: Pos) -> Pos {
        let line = pos.line.min(self.lines.len() - 1);
        let text = &self.lines[line];
        let mut at = pos.at.min(text.len());
        while !text.is_char_boundary(at) {
            at -= 1;
        }
        Pos { line, at }
    }

    fn before(&self, pos: Pos) -> Pos {
        let text = &self.lines[pos.line][..pos.at];
        match text.char_indices().rfind(|(_, c)| !cells::joins(*c)) {
            Some((at, _)) => Pos { at, ..pos },
            None if pos.at > 0 => Pos { at: 0, ..pos },
            None if pos.line > 0 => Pos {
                line: pos.line - 1,
                at: self.lines[pos.line - 1].len(),
            },
            None => pos,
        }
    }

    fn after(&self, pos: Pos) -> Pos {
        let text = &self.lines[pos.line];
        if pos.at >= text.len() {
            return match pos.line + 1 < self.lines.len() {
                true => Pos {
                    line: pos.line + 1,
                    at: 0,
                },
                false => pos,
            };
        }
        let mut rest = text[pos.at..].char_indices().skip(1);
        let next = rest.find(|(_, c)| !cells::joins(*c));
        Pos {
            at: next.map_or(text.len(), |(i, _)| pos.at + i),
            ..pos
        }
    }

    fn word_left(&self, pos: Pos) -> Pos {
        if pos.at == 0 {
            return self.before(pos);
        }
        let text = self.lines[pos.line][..pos.at].trim_end();
        let class = text.chars().next_back().map(class);
        let at = text
            .char_indices()
            .rev()
            .take_while(|(_, c)| Some(self::class(*c)) == class)
            .last()
            .map_or(0, |(i, _)| i);
        Pos { at, ..pos }
    }

    fn word_right(&self, pos: Pos) -> Pos {
        let text = &self.lines[pos.line][pos.at..];
        let Some(first) = text.chars().next().map(class) else {
            return self.after(pos);
        };
        let word = text.find(|c| class(c) != first).unwrap_or(text.len());
        let rest = &text[word..];
        let blank = rest.len() - rest.trim_start().len();
        Pos {
            at: pos.at + word + blank,
            ..pos
        }
    }

    // ---- selection ----

    pub fn selection(&self) -> (Pos, Pos) {
        (self.caret.min(self.anchor), self.caret.max(self.anchor))
    }

    pub fn selected(&self) -> bool {
        self.caret != self.anchor
    }

    pub fn between(&self, a: Pos, b: Pos) -> String {
        if a.line == b.line {
            return self.lines[a.line][a.at..b.at].to_owned();
        }
        let mut out = self.lines[a.line][a.at..].to_owned();
        for line in &self.lines[a.line + 1..b.line] {
            out.push('\n');
            out.push_str(line);
        }
        out.push('\n');
        out.push_str(&self.lines[b.line][..b.at]);
        out
    }

    pub fn selected_text(&self) -> String {
        let (a, b) = self.selection();
        self.between(a, b)
    }

    pub fn select(&mut self, anchor: Pos, caret: Pos) {
        self.anchor = self.valid(anchor);
        self.caret = self.valid(caret);
        self.goal = None;
        self.apart = true;
    }

    pub fn put(&mut self, caret: Pos, extend: bool) {
        let anchor = if extend { self.anchor } else { caret };
        self.select(anchor, caret);
    }

    pub fn select_all(&mut self) {
        self.select(Pos::default(), self.end());
    }

    /// The word around `pos`, for a double click.
    pub fn word(&self, pos: Pos) -> (Pos, Pos) {
        let text = &self.lines[pos.line];
        let here = text[pos.at..].chars().next();
        let left = text[..pos.at].chars().next_back();
        // At the end of a word its letters count, not what follows.
        let of = match (here.map(class), left.map(class)) {
            (Some(Class::Word), _) | (Some(_), None) => here,
            (_, Some(Class::Word)) | (None, _) => left,
            _ => here,
        };
        let Some(of) = of.map(class) else {
            return (pos, pos);
        };
        let other = |c: char| class(c) != of;
        let from = text[..pos.at]
            .char_indices()
            .rfind(|(_, c)| other(*c))
            .map_or(0, |(i, c)| i + c.len_utf8());
        let to = text[pos.at..]
            .find(other)
            .map_or(text.len(), |i| pos.at + i);
        (Pos { at: from, ..pos }, Pos { at: to, ..pos })
    }

    /// The line with its end, for a triple click.
    pub fn whole_line(&self, line: usize) -> (Pos, Pos) {
        let from = Pos { line, at: 0 };
        let next = Pos {
            line: line + 1,
            at: 0,
        };
        (from, self.end().min(next))
    }

    pub fn go(&mut self, go: Go, extend: bool, wrap: &Wrap) {
        let (a, b) = self.selection();
        let leave = a != b && !extend;
        let to = match go {
            Go::Left if leave => a,
            Go::Right if leave => b,
            Go::Left => self.before(self.caret),
            Go::Right => self.after(self.caret),
            Go::WordLeft => self.word_left(self.caret),
            Go::WordRight => self.word_right(self.caret),
            Go::Start => Pos::default(),
            Go::End => self.end(),
            Go::RowStart => {
                let (from, _) = self.row(wrap.row(self.caret), wrap);
                let text = &self.lines[self.caret.line][from..];
                let blank = text.len() - text.trim_start().len();
                // First to the text, then to the edge.
                let at = match from {
                    0 if self.caret.at != blank => blank,
                    _ => from,
                };
                Pos { at, ..self.caret }
            }
            Go::RowEnd => {
                let (_, to) = self.row(wrap.row(self.caret), wrap);
                Pos {
                    at: to,
                    ..self.caret
                }
            }
            Go::Up(n) | Go::Down(n) => {
                let row = wrap.row(self.caret);
                let (from, _) = self.row(row, wrap);
                let text = &self.lines[self.caret.line];
                let cell = self
                    .goal
                    .unwrap_or_else(|| cells::width(&text[from..self.caret.at]));
                let down = matches!(go, Go::Down(_));
                let to = if down { row + n } else { row.saturating_sub(n) };
                let to = to.min(wrap.rows() - 1);
                let pos = match (to == row, down) {
                    (true, true) => self.end(),
                    (true, false) => Pos::default(),
                    _ => self.in_row(to, cell as f32, wrap),
                };
                self.put(pos, extend);
                self.goal = Some(cell);
                return;
            }
        };
        self.put(to, extend);
    }

    /// First byte of a row, and the last one the caret can stand at.
    fn row(&self, row: usize, wrap: &Wrap) -> (usize, usize) {
        let (line, part) = wrap.line(row);
        let text = &self.lines[line];
        let (from, to) = wrap.span(line, part, text.len());
        if to == text.len() {
            return (from, to);
        }
        // The place after a break already belongs to the next row.
        let last = self.before(Pos { line, at: to }).at;
        (from, last.max(from))
    }

    /// The place in `row` nearest to `cell`.
    pub fn in_row(&self, row: usize, cell: f32, wrap: &Wrap) -> Pos {
        let (line, _) = wrap.line(row);
        let (from, to) = self.row(row, wrap);
        let at = from + cells::at(&self.lines[line][from..to], cell);
        Pos { line, at }
    }

    // ---- changes ----

    pub fn dirty(&self) -> bool {
        self.saved != Some(self.undo.len())
    }

    /// Which state of the text this is, for [`Editor::kept`].
    pub fn state(&mut self) -> usize {
        self.apart = true;
        self.undo.len()
    }

    /// The file has the text of this state.
    pub fn kept(&mut self, state: usize) {
        self.saved = (state <= self.undo.len()).then_some(state);
    }

    /// The file is gone or another one now.
    pub fn unkept(&mut self) {
        self.saved = None;
    }

    /// Put `new` in the place of what is between `a` and `b`.
    pub fn replace(&mut self, a: Pos, b: Pos, new: &str) {
        self.change(a, b, new, Kind::Other);
    }

    fn change(&mut self, a: Pos, b: Pos, new: &str, kind: Kind) {
        if a == b && new.is_empty() {
            return;
        }
        let old = self.between(a, b);
        let before = (self.anchor, self.caret);
        let end = self.exchange(a, b, new);
        let joined = !self.apart && self.saved != Some(self.undo.len()) && self.redo.is_empty();
        self.bytes += old.len() + new.len();
        self.forget_redo();
        let last = self.undo.last_mut().filter(|l| joined && l.kind == kind);
        match (last, kind) {
            (Some(last), Kind::Typed) if old.is_empty() && ends(last) == a && fits(last, new) => {
                last.new.push_str(new);
            }
            (Some(last), Kind::Erased) if last.at == b => {
                last.old.insert_str(0, &old);
                last.at = a;
            }
            (Some(last), Kind::Erased) if last.at == a => last.old.push_str(&old),
            _ => self.undo.push(Change {
                at: a,
                old,
                new: new.to_owned(),
                before,
                kind,
            }),
        }
        self.trim();
        self.select(end, end);
        self.apart = kind == Kind::Other;
    }

    fn forget_redo(&mut self) {
        if self.redo.is_empty() {
            return;
        }
        if self.saved.is_some_and(|s| s > self.undo.len()) {
            self.saved = None;
        }
        for c in self.redo.drain(..) {
            self.bytes = self.bytes.saturating_sub(c.old.len() + c.new.len());
        }
    }

    fn trim(&mut self) {
        while self.undo.len() > MOST || self.bytes > MOST_BYTES && self.undo.len() > 1 {
            let c = self.undo.remove(0);
            self.bytes = self.bytes.saturating_sub(c.old.len() + c.new.len());
            self.saved = self.saved.and_then(|s| s.checked_sub(1));
        }
    }

    /// The change itself; where the new text ends.
    fn exchange(&mut self, a: Pos, b: Pos, new: &str) -> Pos {
        let lines = 1 + new.matches('\n').count();
        self.touched.push(Touched {
            line: a.line,
            old: b.line - a.line + 1,
            new: lines,
        });
        let end = ended(a, new);
        if a.line == b.line && lines == 1 {
            self.lines[a.line].replace_range(a.at..b.at, new);
            return end;
        }
        let head = &self.lines[a.line][..a.at];
        let tail = &self.lines[b.line][b.at..];
        let whole = [head, new, tail].concat();
        let made = whole.split('\n').map(str::to_owned);
        self.lines.splice(a.line..=b.line, made);
        end
    }

    pub fn undo(&mut self) -> bool {
        let Some(c) = self.undo.pop() else {
            return false;
        };
        self.exchange(c.at, ends(&c), &c.old);
        self.select(c.before.0, c.before.1);
        self.redo.push(c);
        true
    }

    pub fn redo(&mut self) -> bool {
        let Some(c) = self.redo.pop() else {
            return false;
        };
        let end = self.exchange(c.at, ended(c.at, &c.old), &c.new);
        self.select(end, end);
        self.undo.push(c);
        true
    }

    /// Put text in the place of the selection: typed, or pasted.
    pub fn insert(&mut self, text: &str) {
        let (a, b) = self.selection();
        let typed = text != "\n" && text.chars().count() == 1;
        let kind = if typed { Kind::Typed } else { Kind::Other };
        self.change(a, b, text, kind);
    }

    /// Take away the selection, or what lies between the caret and `go`.
    pub fn erase(&mut self, go: Go, wrap: &Wrap) {
        let (mut a, mut b) = self.selection();
        let mut kind = Kind::Other;
        if a == b {
            let to = match go {
                Go::Left => self.before(a),
                Go::Right => self.after(a),
                Go::WordLeft => self.word_left(a),
                Go::WordRight => self.word_right(a),
                _ => wrap_end(self, go, wrap),
            };
            (a, b) = (a.min(to), a.max(to));
            if a.line == b.line && matches!(go, Go::Left | Go::Right) {
                kind = Kind::Erased;
            }
        }
        self.change(a, b, "", kind);
    }
}

fn wrap_end(e: &Editor, go: Go, wrap: &Wrap) -> Pos {
    let (from, to) = e.row(wrap.row(e.caret), wrap);
    let at = if go == Go::RowStart { from } else { to };
    Pos { at, ..e.caret }
}

/// Where `text` put at `a` ends.
fn ended(a: Pos, text: &str) -> Pos {
    match text.rfind('\n') {
        Some(last) => Pos {
            line: a.line + text.matches('\n').count(),
            at: text.len() - last - 1,
        },
        None => Pos {
            at: a.at + text.len(),
            ..a
        },
    }
}

fn ends(c: &Change) -> Pos {
    ended(c.at, &c.new)
}

/// A new word is a step of its own.
fn fits(last: &Change, new: &str) -> bool {
    let blank = |c: char| c.is_whitespace();
    !(last.new.ends_with(blank) && !new.starts_with(blank)) && !new.contains('\n')
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Class {
    Blank,
    Word,
    Sign,
}

fn class(c: char) -> Class {
    match c {
        _ if c.is_whitespace() => Class::Blank,
        _ if c.is_alphanumeric() || c == '_' || cells::joins(c) => Class::Word,
        _ => Class::Sign,
    }
}

#[cfg(test)]
#[path = "edit_tests.rs"]
mod tests;
