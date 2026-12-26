//! XML as a row of tags and texts, for documents of strangers: nothing is
//! looked up, no entity but the five built-in ones and numbers is known.

use std::borrow::Cow;

#[derive(Debug, Clone, PartialEq)]
pub enum Node<'a> {
    Open(Tag<'a>),
    /// Its name; also comes after a tag that is empty by itself.
    Close(&'a str),
    Text(Cow<'a, str>),
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tag<'a> {
    /// Without what stands before its colon.
    pub name: &'a str,
    rest: &'a str,
}

fn local(name: &str) -> &str {
    name.rsplit(':').next().unwrap_or(name)
}

impl<'a> Tag<'a> {
    /// The value of an attribute, whatever stands before its colon.
    pub fn get(&self, name: &str) -> Option<Cow<'a, str>> {
        let mut rest = self.rest;
        loop {
            let (key, after) = rest.split_once('=')?;
            let after = after.trim_start();
            let quote = after.chars().next().filter(|c| matches!(c, '"' | '\''))?;
            let (value, next) = after[1..].split_once(quote)?;
            if local(key.trim()) == name {
                return Some(plain(value));
            }
            rest = next;
        }
    }

    pub fn number<T: std::str::FromStr>(&self, name: &str) -> Option<T> {
        self.get(name)?.trim().parse().ok()
    }

    /// A switch that is on when nothing else is said: `<w:b/>`.
    pub fn on(&self) -> bool {
        !matches!(
            self.get("val").as_deref(),
            Some("0" | "false" | "off" | "none")
        )
    }
}

/// A text with its `&amp;` and the like put in.
fn plain(text: &str) -> Cow<'_, str> {
    if !text.contains('&') {
        return Cow::Borrowed(text);
    }
    let mut out = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find('&') {
        out.push_str(&rest[..at]);
        rest = &rest[at..];
        let end = rest.bytes().take(12).position(|b| b == b';');
        let known = end.and_then(|end| {
            let name = &rest[1..end];
            Some(match name {
                "amp" => '&',
                "lt" => '<',
                "gt" => '>',
                "quot" => '"',
                "apos" => '\'',
                _ => {
                    let code = name.strip_prefix('#')?;
                    let code = match code.strip_prefix(['x', 'X']) {
                        Some(hex) => u32::from_str_radix(hex, 16).ok()?,
                        None => code.parse().ok()?,
                    };
                    char::from_u32(code)?
                }
            })
        });
        match (known, end) {
            (Some(c), Some(end)) => {
                out.push(c);
                rest = &rest[end + 1..];
            }
            _ => {
                out.push('&');
                rest = &rest[1..];
            }
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

pub struct Nodes<'a> {
    rest: &'a str,
    /// The end of a tag that was empty.
    ends: Option<&'a str>,
}

pub fn nodes(text: &str) -> Nodes<'_> {
    Nodes {
        rest: text,
        ends: None,
    }
}

impl<'a> Nodes<'a> {
    /// Leave out all up to the end of the tag that was just opened.
    pub fn leave(&mut self) {
        let mut deep = 1;
        while deep > 0 {
            match self.next() {
                Some(Node::Open(_)) => deep += 1,
                Some(Node::Close(_)) => deep -= 1,
                Some(Node::Text(_)) => {}
                None => return,
            }
        }
    }

    /// The text up to there.
    pub fn text(&mut self) -> String {
        let (mut deep, mut out) = (1, String::new());
        while deep > 0 {
            match self.next() {
                Some(Node::Open(_)) => deep += 1,
                Some(Node::Close(_)) => deep -= 1,
                Some(Node::Text(text)) => out.push_str(&text),
                None => break,
            }
        }
        out
    }
}

/// Where a tag ends: a `>` within quotes belongs to a value.
fn end_of(tag: &str) -> Option<usize> {
    let mut quote = None;
    tag.bytes().position(|b| match quote {
        Some(q) => {
            if b == q {
                quote = None;
            }
            false
        }
        None => {
            if matches!(b, b'"' | b'\'') {
                quote = Some(b);
            }
            b == b'>'
        }
    })
}

impl<'a> Iterator for Nodes<'a> {
    type Item = Node<'a>;

    fn next(&mut self) -> Option<Node<'a>> {
        if let Some(name) = self.ends.take() {
            return Some(Node::Close(name));
        }
        loop {
            let rest = self.rest;
            if rest.is_empty() {
                return None;
            }
            let Some(inner) = rest.strip_prefix('<') else {
                let end = rest.find('<').unwrap_or(rest.len());
                self.rest = &rest[end..];
                return Some(Node::Text(plain(&rest[..end])));
            };
            if let Some(raw) = inner.strip_prefix("![CDATA[") {
                let (text, next) = raw.split_once("]]>").unwrap_or((raw, ""));
                self.rest = next;
                return Some(Node::Text(Cow::Borrowed(text)));
            }
            if let Some(said) = inner.strip_prefix("!--") {
                self.rest = said.split_once("-->").map_or("", |s| s.1);
                continue;
            }
            let end = end_of(inner)?;
            self.rest = &inner[end + 1..];
            let tag = &inner[..end];
            if tag.starts_with(['?', '!']) {
                continue;
            }
            if let Some(name) = tag.strip_prefix('/') {
                return Some(Node::Close(local(name.trim())));
            }
            let empty = tag.ends_with('/');
            let tag = tag.trim_end_matches('/');
            let cut = tag.find(char::is_whitespace).unwrap_or(tag.len());
            let name = local(&tag[..cut]);
            self.ends = empty.then_some(name);
            return Some(Node::Open(Tag {
                name,
                rest: &tag[cut..],
            }));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tags_texts_and_values_are_told_apart() {
        let xml =
            "<?xml version='1.0'?><!-- <x> --><w:p w:a='1 > 0' b=\"&lt;&#228;&#x20AC;&nix;\">\
            A &amp; B<w:br/><![CDATA[<y>]]></w:p>";
        let all: Vec<Node> = nodes(xml).collect();
        let Node::Open(p) = &all[0] else {
            panic!("{all:?}")
        };
        assert_eq!(p.name, "p");
        assert_eq!(p.get("a").as_deref(), Some("1 > 0"));
        assert_eq!(p.get("b").as_deref(), Some("<ä€&nix;"));
        assert_eq!(p.get("c"), None);
        assert_eq!(all[1], Node::Text("A & B".into()));
        assert!(matches!(&all[2], Node::Open(t) if t.name == "br"));
        assert_eq!(all[3], Node::Close("br"));
        assert_eq!(all[4], Node::Text("<y>".into()));
        assert_eq!(all[5], Node::Close("p"));
        assert_eq!(all.len(), 6);
    }

    #[test]
    fn a_part_is_left_out_whole_and_broken_ends_end() {
        let mut n = nodes("<a><b><c/>x</b>y</a>z");
        n.next();
        n.next();
        n.leave();
        assert_eq!(n.next(), Some(Node::Text("y".into())));
        for broken in ["<a", "<a b='", "<!--", "<![CDATA[x", "&", "<a></", "<"] {
            assert!(nodes(broken).count() <= 2, "{broken}");
            nodes(broken).leave();
        }
        let mut n = nodes("<t>a<i>b</i>c</t>d");
        n.next();
        assert_eq!(n.text(), "abc");
    }
}
