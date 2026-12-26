//! The looks of LibreOffice's files: of texts, columns and lists.

use std::collections::HashMap;

use super::xml::{nodes, Node};
use super::Parts;
use crate::mark::Run;

/// Styles based on each other, lists and tables within each other.
pub const DEEPEST: usize = 12;

#[derive(Debug, Default, Clone)]
pub struct Style {
    pub parent: Option<String>,
    pub strong: Option<bool>,
    pub slanted: Option<bool>,
    pub struck: Option<bool>,
    pub title: bool,
    /// Of a column.
    pub width: Option<f32>,
}

/// How a level of a list is numbered; dots have no format.
#[derive(Debug, Default, Clone)]
pub struct Level {
    pub kind: Option<String>,
    pub before: String,
    pub after: String,
    /// So many levels stand in its number.
    pub shown: usize,
    pub start: u32,
}

#[derive(Default)]
pub struct Styles {
    pub all: HashMap<String, Style>,
    pub lists: HashMap<String, Vec<Level>>,
    /// Where lists of a style ended, for one that goes on.
    pub counts: HashMap<String, u32>,
}

/// "2.5cm" in logical pixels.
pub fn length(text: &str) -> Option<f32> {
    let cut = text.find(|c: char| c.is_ascii_alphabetic() || c == '%')?;
    let value: f32 = text[..cut].trim().parse().ok()?;
    let by = match &text[cut..] {
        "cm" => 96.0 / 2.54,
        "mm" => 96.0 / 25.4,
        "in" => 96.0,
        "pt" => 96.0 / 72.0,
        "pc" => 16.0,
        "px" => 1.0,
        _ => return None,
    };
    Some(value * by).filter(|v| v.is_finite() && *v >= 0.0)
}

impl Styles {
    pub fn read(parts: &Parts) -> Styles {
        let mut out = Styles::default();
        for part in ["styles.xml", "content.xml"] {
            if let Some(xml) = parts.get(part) {
                out.take(xml);
            }
        }
        out
    }

    fn take(&mut self, xml: &str) {
        let mut open: Option<(String, Style)> = None;
        let mut list: Option<String> = None;
        for node in nodes(xml) {
            let tag = match node {
                Node::Close("style") => {
                    self.all.extend(open.take());
                    continue;
                }
                Node::Close("list-style") => {
                    list = None;
                    continue;
                }
                Node::Open(tag) => tag,
                _ => continue,
            };
            match tag.name {
                // What follows is no style any more.
                "body" => return,
                "style" => {
                    let name = tag.get("name").unwrap_or_default().into_owned();
                    let title = |n: &str| n == "Title";
                    let parent = tag.get("parent-style-name").map(String::from);
                    let style = Style {
                        title: title(&name) || parent.as_deref().is_some_and(title),
                        parent,
                        ..Style::default()
                    };
                    // Styles of texts, cells and columns may share a name.
                    let family = tag.get("family").unwrap_or_default().into_owned();
                    open = Some((key(&family, &name), style));
                }
                "text-properties" => {
                    let Some((_, style)) = &mut open else {
                        continue;
                    };
                    if let Some(weight) = tag.get("font-weight") {
                        let heavy = weight.parse::<u32>().map(|w| w >= 600);
                        style.strong = Some(heavy.unwrap_or(&*weight == "bold"));
                    }
                    if let Some(slant) = tag.get("font-style") {
                        style.slanted = Some(&*slant != "normal");
                    }
                    if let Some(line) = tag.get("text-line-through-style") {
                        style.struck = Some(&*line != "none");
                    }
                }
                "table-column-properties" => {
                    if let Some((_, style)) = &mut open {
                        style.width = tag.get("column-width").and_then(|w| length(&w));
                    }
                }
                "list-style" => list = tag.get("name").map(String::from),
                "list-level-style-bullet" | "list-level-style-number" => {
                    let Some(name) = &list else { continue };
                    let level = tag.number("level").unwrap_or(1usize).clamp(1, DEEPEST);
                    let levels = self.lists.entry(name.clone()).or_default();
                    levels.resize(levels.len().max(level), Level::default());
                    let said = |name| tag.get(name).unwrap_or_default().into_owned();
                    let counted = tag.name.ends_with("number");
                    levels[level - 1] = Level {
                        kind: counted.then(|| said("num-format")),
                        before: said("num-prefix"),
                        after: said("num-suffix"),
                        shown: tag.number("display-levels").unwrap_or(1),
                        start: tag.number("start-value").unwrap_or(1),
                    };
                }
                _ => {}
            }
        }
    }

    pub fn find<T>(&self, family: &str, name: &str, of: impl Fn(&Style) -> Option<T>) -> Option<T> {
        let mut style = self.all.get(&key(family, name));
        for _ in 0..DEEPEST {
            let own = style?;
            if let Some(found) = of(own) {
                return Some(found);
            }
            style = self.all.get(&key(family, own.parent.as_deref()?));
        }
        None
    }

    pub fn look(&self, family: &str, name: &str, look: &mut Run) {
        if let Some(on) = self.find(family, name, |s| s.strong) {
            look.strong = on;
        }
        if let Some(on) = self.find(family, name, |s| s.slanted) {
            look.slanted = on;
        }
        if let Some(on) = self.find(family, name, |s| s.struck) {
            look.struck = on;
        }
    }
}

fn key(family: &str, name: &str) -> String {
    format!("{family}/{name}")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lengths_become_pixels() {
        assert_eq!(length("2.54cm"), Some(96.0));
        assert_eq!(length("1in"), Some(96.0));
        assert_eq!(length("72pt"), Some(96.0));
        for odd in ["", "cm", "3", "50%", "-1cm", "NaNcm"] {
            assert_eq!(length(odd), None, "{odd}");
        }
    }
}
