//! The lists of a Word file: Word writes no numbers into the text, it
//! counts by these rules.

use std::collections::HashMap;

use super::format;
use super::xml::{nodes, Node};

pub const LEVELS: usize = 9;

#[derive(Debug, Clone)]
struct Level {
    kind: String,
    text: String,
    start: u32,
}

#[derive(Default)]
pub struct Numbering {
    /// The levels of a definition.
    levels: HashMap<u32, Vec<Option<Level>>>,
    /// A list: its definition, and levels it begins anew with.
    lists: HashMap<u32, (u32, Vec<(usize, u32)>)>,
    counts: HashMap<u32, [Option<u32>; LEVELS]>,
    begun: Vec<u32>,
}

pub fn read(xml: &str) -> Numbering {
    let mut out = Numbering::default();
    let (mut define, mut list, mut level) = (None, None, 0usize);
    for node in nodes(xml) {
        let tag = match node {
            Node::Close("abstractNum") => {
                define = None;
                continue;
            }
            Node::Close("num") => {
                list = None;
                continue;
            }
            Node::Open(tag) => tag,
            _ => continue,
        };
        match tag.name {
            "abstractNum" => define = tag.number::<u32>("abstractNumId"),
            "num" => list = tag.number::<u32>("numId"),
            "abstractNumId" => {
                if let (Some(list), Some(define)) = (list, tag.number("val")) {
                    out.lists.insert(list, (define, Vec::new()));
                }
            }
            "lvl" | "lvlOverride" => {
                level = tag.number("ilvl").unwrap_or(0).min(LEVELS - 1);
                if let (Some(define), None) = (define, list) {
                    let levels = out.levels.entry(define).or_default();
                    levels.resize(levels.len().max(level + 1), None);
                    levels[level] = Some(Level {
                        kind: "decimal".into(),
                        text: String::new(),
                        start: 1,
                    });
                }
            }
            "startOverride" => {
                let entry = list.and_then(|l| out.lists.get_mut(&l));
                if let (Some((_, starts)), Some(start)) = (entry, tag.number("val")) {
                    starts.push((level, start));
                }
            }
            "start" | "numFmt" | "lvlText" => {
                let levels = define.and_then(|d| out.levels.get_mut(&d));
                let Some(Some(l)) = levels.and_then(|l| l.get_mut(level)) else {
                    continue;
                };
                match tag.name {
                    "start" => l.start = tag.number("val").unwrap_or(1),
                    "numFmt" => l.kind = tag.get("val").unwrap_or_default().into(),
                    _ => l.text = tag.get("val").unwrap_or_default().into(),
                }
            }
            _ => {}
        }
    }
    out
}

/// What stands before a paragraph of a list.
pub enum Label {
    Dot,
    Number(String),
    Nothing,
}

impl Numbering {
    pub fn next(&mut self, list: u32, level: usize) -> Label {
        let Some((define, starts)) = self.lists.get(&list) else {
            return Label::Dot;
        };
        let level = level.min(LEVELS - 1);
        let levels = self.levels.get(define);
        let of = |i: usize| levels.and_then(|l| l.get(i)?.as_ref());
        let counts = self.counts.entry(*define).or_default();
        if !starts.is_empty() && !self.begun.contains(&list) {
            self.begun.push(list);
            for (i, start) in starts {
                counts[*i] = start.checked_sub(1);
            }
        }
        let start = |i: usize| of(i).map_or(1, |l| l.start);
        counts[level] = Some(match counts[level] {
            Some(n) => n.saturating_add(1),
            None => start(level),
        });
        counts[level + 1..].fill(None);
        for (i, count) in counts.iter_mut().enumerate().take(level) {
            count.get_or_insert(start(i));
        }
        let Some(own) = of(level).filter(|l| l.kind != "bullet") else {
            return Label::Dot;
        };
        let mut out = String::new();
        let mut rest = own.text.as_str();
        while let Some((before, after)) = rest.split_once('%') {
            out.push_str(before);
            rest = after;
            let which = after.bytes().next().filter(u8::is_ascii_digit);
            let Some(i) = which.and_then(|d| usize::from(d - b'0').checked_sub(1)) else {
                out.push('%');
                continue;
            };
            rest = &after[1..];
            let kind = of(i).map_or("decimal", |l| l.kind.as_str());
            out.push_str(&format::counted(counts[i].unwrap_or(1), kind));
        }
        out.push_str(rest);
        match out.trim() {
            "" => Label::Nothing,
            text => Label::Number(text.to_owned()),
        }
    }
}
