//! Colours for source code: comments, words of the language, values. One
//! line at a time, with a small state for what runs over several lines.
//! It tells apart what helps reading; it does not understand the language.

use crate::words::{self, Code};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ink {
    Plain,
    /// Comments and signs that only separate.
    Dim,
    /// Sections and words of the language.
    Accent,
    /// Strings, numbers, values.
    Value,
}

/// Up to which byte which ink reaches.
pub type Inks = Vec<(usize, Ink)>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Lang {
    Code(&'static Code),
    /// Key, sign, value; sections in brackets.
    Config(char),
    /// HTML, XML.
    Markup,
    Markdown,
    Diff,
}

/// States between lines: nothing open, in a comment, in the n-th string
/// that may run on, or in a tag.
pub const NONE: u8 = 0;
const COMMENT: u8 = 1;
const TEXT: u8 = 2;

impl Lang {
    /// By the file's name, else by its first line.
    pub fn of(name: &str, first: &str) -> Option<Lang> {
        let low = name.to_ascii_lowercase();
        let end = low.rsplit_once('.').map_or(low.as_str(), |(_, end)| end);
        Some(match end {
            "toml" | "ini" | "conf" | "cfg" | "desktop" | "service" | "properties" | "env" => {
                Lang::Config('=')
            }
            "yaml" | "yml" => Lang::Config(':'),
            "html" | "htm" | "xml" | "svg" | "xhtml" | "plist" | "ui" | "qrc" | "3mf" => {
                Lang::Markup
            }
            "md" | "markdown" | "mkd" => Lang::Markdown,
            "diff" | "patch" => Lang::Diff,
            _ => {
                return words::by_end(end)
                    .or_else(|| words::by_first(first))
                    .map(Lang::Code)
            }
        })
    }

    /// Colour `line`; the state after it.
    pub fn line(self, state: u8, line: &str, out: &mut Inks) -> u8 {
        out.clear();
        let mut pen = Pen { line, at: 0, out };
        let state = match self {
            Lang::Code(code) => pen.code(code, state),
            Lang::Config(sign) => pen.config(sign),
            Lang::Markup => pen.markup(state),
            Lang::Markdown => pen.markdown(state),
            Lang::Diff => {
                let ink = match line.as_bytes().first() {
                    Some(b'+') => Ink::Value,
                    Some(b'@') => Ink::Accent,
                    Some(b'-') => Ink::Dim,
                    _ => Ink::Plain,
                };
                pen.to(line.len(), ink);
                NONE
            }
        };
        pen.to(line.len(), Ink::Plain);
        state
    }
}

struct Pen<'a> {
    line: &'a str,
    at: usize,
    out: &'a mut Inks,
}

impl Pen<'_> {
    /// Everything up to `end` has this ink.
    fn to(&mut self, end: usize, ink: Ink) {
        if end <= self.at {
            return;
        }
        self.at = end;
        match self.out.last_mut() {
            Some(last) if last.1 == ink => last.0 = end,
            _ => self.out.push((end, ink)),
        }
    }

    fn rest(&self) -> &str {
        &self.line[self.at..]
    }

    /// Up to and with `close`; whether it is there.
    fn through(&mut self, skip: usize, close: &str, ink: Ink) -> bool {
        let from = self.at + skip;
        let found = self.line[from..].find(close);
        let end = found.map_or(self.line.len(), |i| from + i + close.len());
        self.to(end, ink);
        found.is_some()
    }

    /// Where a string ends, with its closing quote; `\` takes the next
    /// sign along.
    fn quote_end(&self, quote: char) -> usize {
        let mut past = false;
        let end = self.rest().char_indices().skip(1).find(|(_, c)| {
            let here = *c == quote && !past;
            past = *c == '\\' && !past;
            here
        });
        end.map_or(self.line.len(), |(i, c)| self.at + i + c.len_utf8())
    }

    fn quoted(&mut self, quote: char, ink: Ink) {
        self.to(self.quote_end(quote), ink);
    }

    fn code(&mut self, code: &Code, state: u8) -> u8 {
        match state {
            COMMENT if !self.through(0, code.block.1, Ink::Dim) => return COMMENT,
            s if s >= TEXT => {
                let close = code.long[usize::from(s - TEXT)].1;
                if !self.through(0, close, Ink::Value) {
                    return s;
                }
            }
            _ => {}
        }
        while let Some(c) = self.rest().chars().next() {
            let before = self.line[..self.at].chars().next_back();
            let rest = self.rest();
            let free = before.is_none_or(|b| b.is_whitespace() || ";(".contains(b));
            let comment = code.comments.iter().any(|m| {
                // `#` within a word of the shell is no comment.
                rest.starts_with(m) && (free || !m.starts_with('#'))
            });
            if comment {
                self.to(self.line.len(), Ink::Dim);
                return NONE;
            }
            if !code.block.0.is_empty() && rest.starts_with(code.block.0) {
                if !self.through(code.block.0.len(), code.block.1, Ink::Dim) {
                    return COMMENT;
                }
                continue;
            }
            if let Some(i) = code.long.iter().position(|l| rest.starts_with(l.0)) {
                let (open, close) = code.long[i];
                if !self.through(open.len(), close, Ink::Value) {
                    return TEXT + i as u8;
                }
                continue;
            }
            if code.quotes.contains(c) && !(c == '\'' && code.lifetimes && !letter(rest)) {
                let end = self.quote_end(c);
                let name = code.names && self.line[end..].trim_start().starts_with(':');
                self.to(end, if name { Ink::Plain } else { Ink::Value });
                continue;
            }
            if c.is_alphanumeric() || c == '_' {
                let more = |c: char| c.is_alphanumeric() || c == '_';
                let number = c.is_ascii_digit();
                let len = rest
                    .find(|c| !(more(c) || number && c == '.'))
                    .unwrap_or(rest.len());
                let word = &rest[..len];
                let ink = match () {
                    _ if number => Ink::Value,
                    _ if code.is_word(word) => Ink::Accent,
                    _ if words::is_value(word) => Ink::Value,
                    _ => Ink::Plain,
                };
                self.to(self.at + len, ink);
                continue;
            }
            self.to(self.at + c.len_utf8(), Ink::Plain);
        }
        NONE
    }

    fn config(&mut self, sign: char) -> u8 {
        let text = self.line.trim_start();
        let from = self.line.len() - text.len();
        if text.starts_with(['#', ';']) {
            self.to(self.line.len(), Ink::Dim);
            return NONE;
        }
        if sign == '=' && text.starts_with('[') && text.contains(']') && !text.contains(',') {
            let end = from + text.rfind(']').map_or(text.len(), |i| i + 1);
            self.to(end, Ink::Accent);
            self.to(self.line.len(), Ink::Dim);
            return NONE;
        }
        let found = match sign {
            // In YAML only with a blank or the end after it.
            ':' => text
                .find(": ")
                .or_else(|| text.strip_suffix(':').map(str::len)),
            _ => text.find(sign),
        };
        if let Some(i) = found {
            self.to(from + i, Ink::Plain);
            let blank = self.rest()[1..].len() - self.rest()[1..].trim_start().len();
            self.to(self.at + 1 + blank, Ink::Dim);
        } else if sign == ':' && text.starts_with("- ") {
            self.to(from + 2, Ink::Dim);
        }
        while let Some(c) = self.rest().chars().next() {
            let free = self.line[..self.at].ends_with(char::is_whitespace);
            match c {
                '#' if free => self.to(self.line.len(), Ink::Dim),
                '"' | '\'' => self.quoted(c, Ink::Value),
                _ => self.to(self.at + c.len_utf8(), Ink::Value),
            }
        }
        NONE
    }

    fn markup(&mut self, mut state: u8) -> u8 {
        loop {
            match state {
                COMMENT => {
                    if !self.through(0, "-->", Ink::Dim) {
                        return COMMENT;
                    }
                    state = NONE;
                }
                TEXT => {
                    let Some(c) = self.rest().chars().next() else {
                        return TEXT;
                    };
                    match c {
                        '"' | '\'' => self.quoted(c, Ink::Value),
                        _ => self.to(self.at + c.len_utf8(), Ink::Accent),
                    }
                    if c == '>' {
                        state = NONE;
                    }
                }
                _ => {
                    let Some(i) = self.rest().find('<') else {
                        return NONE;
                    };
                    self.to(self.at + i, Ink::Plain);
                    state = match self.rest().starts_with("<!--") {
                        true => COMMENT,
                        false => TEXT,
                    };
                }
            }
        }
    }

    fn markdown(&mut self, state: u8) -> u8 {
        let text = self.line.trim_start();
        let from = self.line.len() - text.len();
        let fence = text.starts_with("```") || text.starts_with("~~~");
        if fence {
            self.to(self.line.len(), Ink::Dim);
            return if state == TEXT { NONE } else { TEXT };
        }
        if state == TEXT {
            self.to(self.line.len(), Ink::Value);
            return TEXT;
        }
        let hashes = text.len() - text.trim_start_matches('#').len();
        if (1..=6).contains(&hashes) && text[hashes..].starts_with(' ') {
            self.to(self.line.len(), Ink::Accent);
            return NONE;
        }
        if text.starts_with('>') {
            self.to(self.line.len(), Ink::Dim);
            return NONE;
        }
        if ["- ", "* ", "+ "].iter().any(|m| text.starts_with(m)) {
            self.to(from + 2, Ink::Accent);
        }
        while let Some(i) = self.rest().find('`') {
            self.to(self.at + i, Ink::Plain);
            if !self.rest()[1..].contains('`') {
                break;
            }
            self.through(1, "`", Ink::Value);
        }
        NONE
    }
}

/// `'x'` and `'\n'` are letters, `'a` alone is a lifetime.
fn letter(rest: &str) -> bool {
    let mut chars = rest.chars().skip(1);
    match chars.next() {
        Some('\\') => true,
        Some(_) => chars.next() == Some('\''),
        None => false,
    }
}

/// The states at the start of the lines, as far as they were needed.
#[derive(Debug, Default)]
pub struct States(Vec<u8>);

impl States {
    /// Line `line` and those after it have changed.
    pub fn forget(&mut self, line: usize) {
        self.0.truncate(line + 1);
    }

    pub fn at(&mut self, lang: Lang, lines: &[String], line: usize) -> u8 {
        if self.0.is_empty() {
            self.0.push(NONE);
        }
        let mut inks = Inks::new();
        while self.0.len() <= line {
            let i = self.0.len() - 1;
            let next = lang.line(self.0[i], &lines[i], &mut inks);
            self.0.push(next);
        }
        self.0[line]
    }
}

#[cfg(test)]
#[path = "syntax_tests.rs"]
mod tests;
