//! A small reader for the KDL that niri's configuration is written in.
//!
//! niri 26.04 parses its configuration with knuffel 3.2, which reads KDL
//! version 1. This reader follows knuffel's grammar (`src/grammar.rs`) for
//! what a configuration can hold: nodes with arguments, properties and one
//! block of children; `//`, nested `/* */` and `/-` comments; escaped and
//! raw strings (`"…"`, `r"…"`, `r#"…"#`); numbers; `true`, `false`, `null`;
//! type annotations `(type)`, which are read and dropped; `;` and line
//! breaks as node ends and `\` as line continuation.
//!
//! It is more forgiving than knuffel in one place: a `}` also ends the
//! node before it (`{ close-window }`), which knuffel rejects. Anything
//! else it cannot read is an error with its line, never a panic. Nesting is
//! limited, so a hostile file cannot exhaust the stack.

/// Deepest nesting of child blocks accepted. niri's own sections go four
/// levels deep.
pub const MAX_DEPTH: usize = 64;

/// One node: `name arg… prop=value… { children }`.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Node {
    pub name: String,
    pub args: Vec<Value>,
    /// In the order written; a repeated name keeps every occurrence (knuffel
    /// keeps the last, see [`Node::prop`]).
    pub props: Vec<(String, Value)>,
    pub children: Vec<Node>,
}

impl Node {
    /// The value of property `name`; the last one wins, as in knuffel.
    pub fn prop(&self, name: &str) -> Option<&Value> {
        self.props
            .iter()
            .rev()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v)
    }

    /// The first child named `name`.
    pub fn child(&self, name: &str) -> Option<&Node> {
        self.children.iter().find(|c| c.name == name)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    String(String),
    /// A number as written, without `_` separators.
    Number(String),
    Bool(bool),
    Null,
}

impl Value {
    /// The value as text: strings as they are, numbers as written.
    pub fn text(&self) -> Option<&str> {
        match self {
            Value::String(s) | Value::Number(s) => Some(s),
            Value::Bool(true) => Some("true"),
            Value::Bool(false) => Some("false"),
            Value::Null => None,
        }
    }
}

/// Why a document could not be read, with the line (from 1) it stopped at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Error {
    pub line: usize,
    pub message: &'static str,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for Error {}

/// Read a whole document.
pub fn parse(text: &str) -> Result<Vec<Node>, Error> {
    let mut reader = Reader { text, pos: 0 };
    reader.nodes(0)
}

struct Reader<'a> {
    text: &'a str,
    pos: usize,
}

/// Characters that end a bare identifier (knuffel's `id_char`).
fn ends_identifier(c: char) -> bool {
    matches!(
        c,
        '\u{0}'
            ..='\u{20}'
                | '\\'
                | '/'
                | '('
                | ')'
                | '{'
                | '}'
                | '<'
                | '>'
                | ';'
                | '['
                | ']'
                | '='
                | ','
                | '"'
    ) || is_space(c)
        || is_newline(c)
}

fn is_space(c: char) -> bool {
    matches!(
        c,
        '\t' | ' ' | '\u{a0}' | '\u{1680}' | '\u{2000}'
            ..='\u{200a}' | '\u{202f}' | '\u{205f}' | '\u{3000}' | '\u{feff}'
    )
}

fn is_newline(c: char) -> bool {
    matches!(
        c,
        '\n' | '\r' | '\u{c}' | '\u{85}' | '\u{2028}' | '\u{2029}'
    )
}

impl Reader<'_> {
    fn rest(&self) -> &str {
        &self.text[self.pos..]
    }

    fn peek(&self) -> Option<char> {
        self.rest().chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn error(&self, message: &'static str) -> Error {
        let line = 1 + self.text[..self.pos].matches('\n').count();
        Error { line, message }
    }

    /// Nodes up to the end of the text (`depth` 0) or the closing `}`.
    fn nodes(&mut self, depth: usize) -> Result<Vec<Node>, Error> {
        if depth > MAX_DEPTH {
            return Err(self.error("blocks nested too deeply"));
        }
        let mut nodes = Vec::new();
        loop {
            self.line_space()?;
            match self.peek() {
                None if depth == 0 => return Ok(nodes),
                None => return Err(self.error("a block is not closed with }")),
                Some('}') if depth == 0 => return Err(self.error("} without a block")),
                Some('}') => {
                    self.bump();
                    return Ok(nodes);
                }
                Some(';') => {
                    self.bump();
                }
                Some(_) => {
                    let commented = self.slashdash()?;
                    let node = self.node(depth)?;
                    if !commented {
                        nodes.push(node);
                    }
                }
            }
        }
    }

    /// `/-` and the space after it; true when there was one.
    fn slashdash(&mut self) -> Result<bool, Error> {
        if !self.rest().starts_with("/-") {
            return Ok(false);
        }
        self.pos += 2;
        self.node_space()?;
        Ok(true)
    }

    /// Space, line breaks and comments between nodes.
    fn line_space(&mut self) -> Result<(), Error> {
        loop {
            match self.peek() {
                Some(c) if is_space(c) || is_newline(c) => {
                    self.bump();
                }
                Some('/') if self.rest().starts_with("//") => self.line_comment(),
                Some('/') if self.rest().starts_with("/*") => self.block_comment()?,
                _ => return Ok(()),
            }
        }
    }

    /// Space inside a node: blanks, block comments and `\` continuations.
    /// True when anything was skipped.
    fn node_space(&mut self) -> Result<bool, Error> {
        let start = self.pos;
        loop {
            match self.peek() {
                Some(c) if is_space(c) => {
                    self.bump();
                }
                Some('/') if self.rest().starts_with("/*") => self.block_comment()?,
                Some('\\') => {
                    self.bump();
                    while self.peek().is_some_and(is_space) {
                        self.bump();
                    }
                    if self.rest().starts_with("//") {
                        self.line_comment();
                    }
                    match self.peek() {
                        Some(c) if is_newline(c) => self.newline(),
                        None => {}
                        Some(_) => return Err(self.error("\\ must end the line")),
                    }
                }
                _ => return Ok(self.pos != start),
            }
        }
    }

    fn newline(&mut self) {
        if self.bump() == Some('\r') && self.peek() == Some('\n') {
            self.bump();
        }
    }

    /// `//` up to (not including) the line break.
    fn line_comment(&mut self) {
        while self.peek().is_some_and(|c| !is_newline(c)) {
            self.bump();
        }
    }

    /// `/* … */`, nested ones included; counted, not recursive.
    fn block_comment(&mut self) -> Result<(), Error> {
        let mut open = 0usize;
        loop {
            if self.rest().starts_with("/*") {
                self.pos += 2;
                open += 1;
            } else if self.rest().starts_with("*/") {
                self.pos += 2;
                open -= 1;
                if open == 0 {
                    return Ok(());
                }
            } else if self.bump().is_none() {
                return Err(self.error("a /* comment is not closed"));
            }
        }
    }

    fn node(&mut self, depth: usize) -> Result<Node, Error> {
        self.type_annotation()?;
        let mut node = Node {
            name: self.identifier()?,
            ..Node::default()
        };
        loop {
            let spaced = self.node_space()?;
            match self.peek() {
                None | Some('}') => return Ok(node),
                Some(';') => {
                    self.bump();
                    return Ok(node);
                }
                Some(c) if is_newline(c) => {
                    self.newline();
                    return Ok(node);
                }
                Some('/') if self.rest().starts_with("//") => {
                    self.line_comment();
                    return Ok(node);
                }
                Some('{') => {
                    self.bump();
                    node.children = self.nodes(depth + 1)?;
                    return self.after_children(node);
                }
                Some(_) => {
                    // `/-{ … }` needs no space before it; an entry does.
                    let commented = self.slashdash()?;
                    if commented && self.peek() == Some('{') {
                        self.bump();
                        self.nodes(depth + 1)?;
                        return self.after_children(node);
                    }
                    if !spaced {
                        return Err(self.error("expected a space"));
                    }
                    let entry = self.entry()?;
                    if !commented {
                        match entry {
                            (Some(name), value) => node.props.push((name, value)),
                            (None, value) => node.args.push(value),
                        }
                    }
                }
            }
        }
    }

    /// After a node's `{ … }` only space and the node's end may follow.
    fn after_children(&mut self, node: Node) -> Result<Node, Error> {
        self.node_space()?;
        match self.peek() {
            None | Some('}') => Ok(node),
            Some(';') => {
                self.bump();
                Ok(node)
            }
            Some(c) if is_newline(c) => {
                self.newline();
                Ok(node)
            }
            Some('/') if self.rest().starts_with("//") => {
                self.line_comment();
                Ok(node)
            }
            Some(_) => Err(self.error("nothing may follow a node's children")),
        }
    }

    /// `(type)` before a node or a value; read and dropped.
    fn type_annotation(&mut self) -> Result<(), Error> {
        if self.peek() == Some('(') {
            self.bump();
            self.identifier()?;
            if self.bump() != Some(')') {
                return Err(self.error("a type annotation is not closed with )"));
            }
        }
        Ok(())
    }

    /// An argument, or a property `name=value`.
    fn entry(&mut self) -> Result<(Option<String>, Value), Error> {
        self.type_annotation()?;
        let first = match self.peek() {
            Some(c) if c == '"' || self.raw_string_ahead() => Value::String(self.string()?),
            Some(c) if c.is_ascii_digit() || self.signed_number_ahead() => self.number(),
            Some(_) => {
                let word = self.bare_identifier()?;
                match word.as_str() {
                    "true" => Value::Bool(true),
                    "false" => Value::Bool(false),
                    "null" => Value::Null,
                    _ if self.peek() == Some('=') => {
                        self.bump();
                        return Ok((Some(word), self.value()?));
                    }
                    _ => return Err(self.error("a word without quotes is not a value")),
                }
            }
            None => return Err(self.error("unexpected end")),
        };
        if self.peek() == Some('=') {
            return match first {
                Value::String(name) => {
                    self.bump();
                    Ok((Some(name), self.value()?))
                }
                _ => Err(self.error("a property name must be a word or a string")),
            };
        }
        Ok((None, first))
    }

    fn value(&mut self) -> Result<Value, Error> {
        self.type_annotation()?;
        match self.peek() {
            Some(c) if c == '"' || self.raw_string_ahead() => Ok(Value::String(self.string()?)),
            Some(c) if c.is_ascii_digit() || self.signed_number_ahead() => Ok(self.number()),
            _ => match self.bare_identifier()?.as_str() {
                "true" => Ok(Value::Bool(true)),
                "false" => Ok(Value::Bool(false)),
                "null" => Ok(Value::Null),
                _ => Err(self.error("a word without quotes is not a value")),
            },
        }
    }

    fn signed_number_ahead(&self) -> bool {
        let mut chars = self.rest().chars();
        matches!(chars.next(), Some('+' | '-')) && chars.next().is_some_and(|c| c.is_ascii_digit())
    }

    /// `r"`, `r#"`, `r##"` …
    fn raw_string_ahead(&self) -> bool {
        let rest = self.rest();
        rest.starts_with('r') && rest[1..].trim_start_matches('#').starts_with('"')
    }

    /// A number as written; its digits are not checked further, the
    /// configuration's own checks do that.
    fn number(&mut self) -> Value {
        let start = self.pos;
        while self.peek().is_some_and(|c| !ends_identifier(c)) {
            self.bump();
        }
        Value::Number(self.text[start..self.pos].replace('_', ""))
    }

    /// A node name: a bare identifier or a string.
    fn identifier(&mut self) -> Result<String, Error> {
        match self.peek() {
            Some('"') => self.string(),
            Some(_) if self.raw_string_ahead() => self.string(),
            Some(c) if c.is_ascii_digit() || self.signed_number_ahead() => {
                Err(self.error("a name cannot be a number"))
            }
            _ => self.bare_identifier(),
        }
    }

    fn bare_identifier(&mut self) -> Result<String, Error> {
        let start = self.pos;
        while self.peek().is_some_and(|c| !ends_identifier(c)) {
            self.bump();
        }
        if self.pos == start {
            return Err(self.error("expected a name"));
        }
        Ok(self.text[start..self.pos].to_string())
    }

    fn string(&mut self) -> Result<String, Error> {
        if self.peek() == Some('r') {
            return self.raw_string();
        }
        self.bump();
        let mut out = String::new();
        loop {
            match self.bump() {
                None => return Err(self.error("a string is not closed")),
                Some('"') => return Ok(out),
                Some('\\') => out.push(self.escape()?),
                Some(c) => out.push(c),
            }
        }
    }

    fn escape(&mut self) -> Result<char, Error> {
        Ok(match self.bump() {
            Some('"') => '"',
            Some('\\') => '\\',
            Some('/') => '/',
            Some('b') => '\u{8}',
            Some('f') => '\u{c}',
            Some('n') => '\n',
            Some('r') => '\r',
            Some('t') => '\t',
            Some('u') => {
                if self.bump() != Some('{') {
                    return Err(self.error("\\u needs {hex digits}"));
                }
                let start = self.pos;
                while self.peek().is_some_and(|c| c.is_ascii_hexdigit()) {
                    self.bump();
                }
                let digits = &self.text[start..self.pos];
                if digits.is_empty() || digits.len() > 6 || self.bump() != Some('}') {
                    return Err(self.error("\\u needs one to six hex digits in {}"));
                }
                u32::from_str_radix(digits, 16)
                    .ok()
                    .and_then(char::from_u32)
                    .ok_or_else(|| self.error("\\u names no character"))?
            }
            _ => return Err(self.error("unknown escape in a string")),
        })
    }

    fn raw_string(&mut self) -> Result<String, Error> {
        self.bump();
        let mut hashes = 0;
        while self.peek() == Some('#') {
            self.bump();
            hashes += 1;
        }
        self.bump();
        let start = self.pos;
        loop {
            match self.bump() {
                None => return Err(self.error("a raw string is not closed")),
                Some('"') => {
                    let end = self.pos - 1;
                    let closing = self.rest().bytes().take_while(|b| *b == b'#').count();
                    if closing >= hashes {
                        self.pos += hashes;
                        return Ok(self.text[start..end].to_string());
                    }
                }
                Some(_) => {}
            }
        }
    }
}

#[cfg(test)]
#[path = "kdl_tests.rs"]
mod tests;
