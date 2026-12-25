//! What the buttons and keys of Markdown and code do to the text: bold,
//! headings, lists, indents, and going on with a list in the next line.

use crate::app::{App, Kind};
use crate::edit::{Editor, Pos};
use crate::syntax::Lang;

/// Signs a point of a list begins with.
const POINTS: [&str; 3] = ["- ", "* ", "+ "];

impl Editor {
    /// Put `sign` around the selection or the word at the caret, or take
    /// it away again.
    pub fn around(&mut self, sign: &str) {
        let (mut a, mut b) = self.selection();
        if a == b {
            (a, b) = self.word(a);
            let blank = self.between(a, b).trim().is_empty();
            if blank {
                (a, b) = (self.caret, self.caret);
            }
        }
        let text = self.between(a, b);
        let n = sign.len();
        let line = &self.lines[a.line];
        let outside = line[..a.at].ends_with(sign) && self.lines[b.line][b.at..].starts_with(sign);
        // `*` within `**` is another sign.
        let double = |s: &str| n == 1 && s.len() > 1 && s.ends_with(&sign.repeat(2));
        if outside && !double(&line[..a.at]) {
            let (from, to) = (Pos { at: a.at - n, ..a }, Pos { at: b.at + n, ..b });
            self.replace(from, to, &text);
            let end = if a.line == b.line { b.at - n } else { b.at };
            self.select(from, Pos { at: end, ..b });
            return;
        }
        self.replace(a, b, &format!("{sign}{text}{sign}"));
        let end = if a.line == b.line { b.at + n } else { b.at };
        self.select(Pos { at: a.at + n, ..a }, Pos { at: end, ..b });
    }

    /// The lines the selection touches; one that only begins after its
    /// end is not among them.
    fn touched_lines(&self) -> (usize, usize) {
        let (a, b) = self.selection();
        let last = if b.at == 0 && b.line > a.line {
            b.line - 1
        } else {
            b.line
        };
        (a.line, last)
    }

    /// Rewrite the selected lines as one step.
    fn each_line(&mut self, change: impl Fn(&str) -> String) {
        let (from, to) = self.touched_lines();
        let old = &self.lines[from..=to];
        let new: Vec<String> = old.iter().map(|l| change(l)).collect();
        if new == old {
            return;
        }
        let one = from == to && !self.selected();
        let end = self.lines[to].len() - self.caret.at.min(self.lines[to].len());
        let last = new[to - from].len();
        let (a, b) = (
            Pos { line: from, at: 0 },
            Pos {
                line: to,
                at: self.lines[to].len(),
            },
        );
        self.replace(a, b, &new.join("\n"));
        let b = Pos { line: to, at: last };
        if one {
            let at = last.saturating_sub(end);
            self.select(Pos { at, ..b }, Pos { at, ..b });
        } else {
            self.select(a, b);
        }
    }

    /// No heading, a large one, a smaller one, and so on around.
    pub fn heading(&mut self) {
        self.each_line(|line| {
            let hashes = line.len() - line.trim_start_matches('#').len();
            let text = line[hashes..].trim_start();
            match hashes {
                0 => format!("# {text}"),
                1 | 2 => format!("{}# {text}", &line[..hashes]),
                _ => text.to_owned(),
            }
        });
    }

    pub fn list(&mut self) {
        let point = |l: &str| POINTS.iter().any(|p| l.trim_start().starts_with(p));
        let (from, to) = self.touched_lines();
        let all = self.lines[from..=to]
            .iter()
            .all(|l| point(l) || l.trim().is_empty());
        let all = all && self.lines[from..=to].iter().any(|l| point(l));
        let several = from != to;
        self.each_line(|line| {
            let text = line.trim_start();
            let blank = &line[..line.len() - text.len()];
            match all {
                true if point(line) => format!("{blank}{}", &text[2..]),
                false if !point(line) && !(several && text.is_empty()) => {
                    format!("{blank}- {text}")
                }
                _ => line.to_owned(),
            }
        });
    }

    pub fn indent(&mut self, unit: &str) {
        self.each_line(|line| match line.is_empty() {
            true => String::new(),
            false => format!("{unit}{line}"),
        });
    }

    pub fn outdent(&mut self, unit: &str) {
        self.each_line(|line| {
            let less = line.strip_prefix('\t').or_else(|| line.strip_prefix(unit));
            less.unwrap_or_else(|| {
                let blank = line.len() - line.trim_start_matches(' ').len();
                &line[blank.min(unit.len())..]
            })
            .to_owned()
        });
    }

    /// A new line that begins like this one: its indent, and in a list
    /// the next point. An empty point ends the list.
    pub fn next_line(&mut self, lists: bool) {
        let (a, _) = self.selection();
        let line = &self.lines[a.line];
        let text = line.trim_start();
        let blank = &line[..(line.len() - text.len()).min(a.at)];
        let sign = if lists { point_of(text) } else { None };
        let begun = |sign: &str| a.at >= line.len() - text.len() + sign.len();
        let Some((sign, next)) = sign.filter(|(sign, _)| begun(sign)) else {
            let new = format!("\n{blank}");
            return self.insert(&new);
        };
        if text.len() == sign.len() && !self.selected() {
            let (from, to) = (
                Pos { at: 0, ..a },
                Pos {
                    at: line.len(),
                    ..a
                },
            );
            return self.replace(from, to, "");
        }
        let new = format!("\n{blank}{next}");
        self.insert(&new);
    }

    /// What one step to the right is in this file.
    pub fn unit(&self, lang: Option<Lang>) -> &'static str {
        let first = self.lines.iter().take(400).find_map(|l| {
            let text = l.trim_start();
            let blank = l.len() - text.len();
            (blank > 0 && !text.is_empty()).then(|| (l.starts_with('\t'), blank))
        });
        match (first, lang) {
            (Some((true, _)), _) | (None, None) => "\t",
            (Some((_, 2 | 6)), _) | (None, Some(Lang::Markdown | Lang::Config(':'))) => "  ",
            _ => "    ",
        }
    }
}

/// The sign of a point at the start of `text`, and that of the next one.
fn point_of(text: &str) -> Option<(&str, String)> {
    let sign = |n: usize| &text[..n];
    if let Some(point) = POINTS.iter().find(|p| text.starts_with(**p)) {
        let rest = &text[2..];
        return Some(
            match ["[ ] ", "[x] ", "[X] "].iter().any(|b| rest.starts_with(b)) {
                true => (sign(6), format!("{point}[ ] ")),
                false => (sign(2), (*point).to_owned()),
            },
        );
    }
    let digits = text.len() - text.trim_start_matches(|c: char| c.is_ascii_digit()).len();
    let after = &text[digits..];
    if (1..=9).contains(&digits) && (after.starts_with(". ") || after.starts_with(") ")) {
        let next = text[..digits].parse::<u64>().ok()? + 1;
        return Some((sign(digits + 2), format!("{next}{}", &after[..2])));
    }
    text.starts_with("> ").then(|| (sign(2), "> ".to_owned()))
}

impl App {
    pub fn tab(&mut self, back: bool) {
        let unit = self.editor.unit(self.lang());
        let (a, b) = self.editor.selection();
        let point = self.kind == Kind::Markdown
            && point_of(self.editor.lines[a.line].trim_start()).is_some();
        if back {
            self.editor.outdent(unit);
        } else if a.line != b.line || point {
            self.editor.indent(unit);
        } else if unit == "\t" {
            self.editor.insert(unit);
        } else {
            // Up to the next stop.
            let cell = crate::cells::width(&self.editor.lines[a.line][..a.at]) as usize;
            let blank = &unit[..unit.len() - cell % unit.len()];
            self.editor.insert(blank);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(text: &str, line: usize, at: usize) -> Editor {
        let mut e = Editor::new(text);
        e.put(Pos { line, at }, false);
        e
    }

    #[test]
    fn bold_goes_on_and_off() {
        let mut e = at("acht gedruckte Halter", 0, 7);
        e.around("**");
        assert_eq!(e.text(), "acht **gedruckte** Halter");
        assert_eq!(e.selected_text(), "gedruckte");
        e.around("*");
        assert_eq!(e.text(), "acht ***gedruckte*** Halter");
        e.undo();
        e.around("**");
        assert_eq!(e.text(), "acht gedruckte Halter");
        assert_eq!(e.selected_text(), "gedruckte");
        let mut e = at("a  b", 0, 2);
        e.around("**");
        assert_eq!((e.text().as_str(), e.caret.at), ("a **** b", 4));
        let mut e = Editor::new("eins\nzwei");
        e.select_all();
        e.around("*");
        assert_eq!(
            (e.text().as_str(), e.selected_text().as_str()),
            ("*eins\nzwei*", "eins\nzwei")
        );
        e.around("*");
        assert_eq!(
            (e.text().as_str(), e.selected_text().as_str()),
            ("eins\nzwei", "eins\nzwei")
        );
    }

    #[test]
    fn headings_go_around_and_lists_switch() {
        let mut e = at("Größe", 0, 3);
        for want in ["# Größe", "## Größe", "### Größe", "Größe"] {
            e.heading();
            assert_eq!(e.text(), want);
            assert_eq!(&e.lines[0][e.caret.at..], "öße");
        }
        let mut e = Editor::new("a\n\n  b");
        e.select_all();
        e.list();
        assert_eq!(e.text(), "- a\n\n  - b");
        e.list();
        assert_eq!(e.text(), "a\n\n  b");
        let mut e = Editor::new("");
        e.list();
        assert_eq!((e.text().as_str(), e.caret.at), ("- ", 2));
    }

    #[test]
    fn enter_goes_on_with_a_list_and_ends_it() {
        let mut e = at("  - [x] a", 0, 9);
        e.next_line(true);
        assert_eq!(e.text(), "  - [x] a\n  - [ ] ");
        e.next_line(true);
        assert_eq!(e.text(), "  - [x] a\n");
        let mut e = at("9. a", 0, 4);
        e.next_line(true);
        assert_eq!(e.text(), "9. a\n10. ");
        let mut e = at("- a", 0, 0);
        e.next_line(true);
        assert_eq!(e.text(), "\n- a");
        let mut e = at("    - a", 0, 7);
        e.next_line(false);
        assert_eq!(e.text(), "    - a\n    ");
    }

    #[test]
    fn lines_move_in_and_out() {
        let mut e = Editor::new("a\n  b\n\nc");
        e.select(Pos::default(), Pos { line: 3, at: 0 });
        e.indent("  ");
        assert_eq!(e.text(), "  a\n    b\n\nc");
        e.outdent("  ");
        e.outdent("  ");
        assert_eq!(e.text(), "a\nb\n\nc");
        assert_eq!(Editor::new("a\n\tb").unit(None), "\t");
        assert_eq!(Editor::new("a:\n  b").unit(Some(Lang::Config(':'))), "  ");
    }
}
