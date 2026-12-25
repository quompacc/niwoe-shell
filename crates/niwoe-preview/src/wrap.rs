//! Which rows the lines take on the screen: one each, or more where a
//! long line is broken between words.

use crate::cells;
use crate::edit::Pos;

#[derive(Debug, Default)]
pub struct Wrap {
    /// Cells of a row; `None`: lines run on.
    width: Option<u32>,
    /// Where the further rows of each line begin.
    breaks: Vec<Vec<u32>>,
    /// The first row of each line, and at the end how many there are.
    first: Vec<u32>,
}

/// Where rows of at most `width` cells begin, after the first.
fn broken(line: &str, width: u32) -> Vec<u32> {
    let mut out = Vec::new();
    if line.len() as u32 <= width && !line.contains('\t') && line.is_ascii() {
        return out;
    }
    let (mut from, mut cell, mut word) = (0, 0, 0);
    let mut before = ' ';
    for (i, c) in line.char_indices() {
        if before.is_whitespace() && !c.is_whitespace() || before == '-' && c.is_alphanumeric() {
            word = i;
        }
        before = c;
        let wide = cells::of(c, cell);
        // Blanks at the end of a row hang over.
        if cell + wide > width && !c.is_whitespace() && i > from {
            from = if word > from { word } else { i };
            out.push(from as u32);
            cell = cells::width(&line[from..i]);
        }
        cell += cells::of(c, cell);
    }
    out
}

impl Wrap {
    pub fn new(lines: &[String], width: Option<u32>) -> Wrap {
        let mut wrap = Wrap {
            width: width.map(|w| w.max(8)),
            ..Wrap::default()
        };
        wrap.replace(lines, 0, 0, lines.len());
        wrap
    }

    /// Whether rows of `width` are what it has.
    pub fn is(&self, width: Option<u32>) -> bool {
        self.width == width.map(|w| w.max(8)) && !self.first.is_empty()
    }

    /// Lines `at..at + old` have become `at..at + new`.
    pub fn replace(&mut self, lines: &[String], at: usize, old: usize, new: usize) {
        let width = self.width;
        let made = lines[at..at + new].iter().map(|line| match width {
            Some(width) => broken(line, width),
            None => Vec::new(),
        });
        self.breaks.splice(at..at + old, made);
        self.first.truncate(at);
        let mut row = match at.checked_sub(1) {
            Some(last) => self.first[last] + 1 + self.breaks[last].len() as u32,
            None => 0,
        };
        for breaks in &self.breaks[at..] {
            self.first.push(row);
            row += 1 + breaks.len() as u32;
        }
        self.first.push(row);
    }

    pub fn rows(&self) -> usize {
        self.first.last().copied().unwrap_or(1) as usize
    }

    /// The line of `row` and which of its rows it is.
    pub fn line(&self, row: usize) -> (usize, usize) {
        let row = row.min(self.rows().saturating_sub(1)) as u32;
        let line = self.first.partition_point(|f| *f <= row).saturating_sub(1);
        let line = line.min(self.breaks.len().saturating_sub(1));
        (line, (row - self.first[line]) as usize)
    }

    /// The bytes of `line` that stand in its row `part`.
    pub fn span(&self, line: usize, part: usize, len: usize) -> (usize, usize) {
        let breaks = &self.breaks[line];
        let from = match part {
            0 => 0,
            _ => breaks[part - 1] as usize,
        };
        (from, breaks.get(part).map_or(len, |b| *b as usize))
    }

    /// The row `pos` stands in.
    pub fn row(&self, pos: Pos) -> usize {
        let part = self.breaks[pos.line].partition_point(|b| *b as usize <= pos.at);
        self.first[pos.line] as usize + part
    }

    pub fn first(&self, line: usize) -> usize {
        self.first[line] as usize
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rows(line: &str, width: u32) -> Vec<&str> {
        let mut at = 0;
        let breaks = broken(line, width);
        let ends = breaks.iter().map(|b| *b as usize).chain([line.len()]);
        ends.map(|end| {
            let row = &line[at..end];
            at = end;
            row
        })
        .collect()
    }

    #[test]
    fn lines_break_between_words_and_long_words_anywhere() {
        assert_eq!(rows("eins zwei drei", 9), ["eins zwei ", "drei"]);
        assert_eq!(rows("abcdefghij", 4), ["abcd", "efgh", "ij"]);
        assert_eq!(rows("ab cdefghij", 4), ["ab ", "cdef", "ghij"]);
        assert_eq!(rows("Größe über alle", 9), ["Größe ", "über alle"]);
        assert_eq!(rows("", 4), [""]);
        assert_eq!(rows("日本語", 4), ["日本", "語"]);
    }

    #[test]
    fn rows_and_places_belong_together_after_changes() {
        let text = |s: &str| s.split('\n').map(str::to_owned).collect::<Vec<_>>();
        let lines = text("kurz\neine lange Zeile hier\nEnde");
        let mut wrap = Wrap::new(&lines, Some(10));
        assert_eq!(wrap.rows(), 4);
        assert_eq!(wrap.line(2), (1, 1));
        assert_eq!(wrap.span(1, 1, lines[1].len()), (11, 21));
        assert_eq!(wrap.row(Pos { line: 1, at: 11 }), 2);
        assert_eq!(wrap.line(99), (2, 0));
        let now = text("kurz\na\nb\nc\nEnde");
        wrap.replace(&now, 1, 1, 3);
        assert_eq!(wrap.rows(), 5);
        let fresh = Wrap::new(&now, Some(10));
        assert_eq!((wrap.first, wrap.breaks), (fresh.first, fresh.breaks));
    }
}
