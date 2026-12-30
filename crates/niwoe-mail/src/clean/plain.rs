//! An HTML part as plain text: for the line in the list and the search.

use std::ops::Range;

use html5ever::driver::{self, ParseOpts};
use html5ever::tendril::TendrilSink;

use super::dom::{Data, Dom, Id};
use super::html::{text_of, value_of, MAX_LINKS, MAX_LINK_TEXT_CHARS};
use super::link::{link_from_html, Link};
use super::shape;
use super::text::clean_text;

/// More of a part is not looked at.
const MAX_INPUT_BYTES: usize = 2 * 1024 * 1024;

/// Plain-text rendering of an HTML part for snippets and quoting (no
/// markup, collapsed whitespace). Block elements become line breaks,
/// paragraphs are separated by one empty line.
pub fn html_to_text(input: &str) -> String {
    plain(input, None)
}

/// Where a link begins and ends while the text is put together. Neither is
/// ever written down, and what the mail has of them is left out.
const BEGINS: char = '\u{E000}';
const ENDS: char = '\u{E001}';

/// The same, with the links that may be opened and where their words are.
pub fn html_to_linked_text(input: &str) -> (String, Vec<(Range<usize>, Link)>) {
    let mut links = Vec::new();
    let marked = plain(input, Some(&mut links));
    let mut text = String::with_capacity(marked.len());
    let mut found = Vec::with_capacity(links.len());
    let (mut links, mut from) = (links.into_iter(), 0);
    for c in marked.chars() {
        match c {
            BEGINS => from = text.len(),
            ENDS => {
                let link = links.next().filter(|_| from < text.len());
                found.extend(link.map(|link| (from..text.len(), link)));
            }
            c => text.push(c),
        }
    }
    (text, found)
}

/// With `links` the words of each stand between [`BEGINS`] and [`ENDS`].
fn plain(input: &str, mut links: Option<&mut Vec<Link>>) -> String {
    const SKIP: &[&str] = &[
        "head", "script", "style", "template", "noscript", "title", "svg", "math", "iframe",
        "object", "embed", "select", "textarea", "button", "audio", "video", "canvas", "xmp",
        "noembed", "noframes",
    ];
    enum Step {
        Visit(Id),
        Break(u8),
        /// Behind a link.
        Leave,
    }

    let (input, _) = cap(input);
    let shape = shape::scan(input);
    if shape.too_complex {
        let own = |c: &char| !matches!(*c, BEGINS | ENDS);
        return plain_lines(&shape.text.chars().filter(own).collect::<String>());
    }
    let nodes = driver::parse_document(Dom::new(), ParseOpts::default())
        .one(input)
        .into_nodes();
    // Line breaks wanted before the next text: 1 = new line, 2 = empty line.
    let mut pending: u8 = 0;
    let mut raw = String::new();
    let mut inside: Option<Link> = None;
    let mut stack: Vec<Step> = nodes[0]
        .children
        .iter()
        .rev()
        .map(|&c| Step::Visit(c))
        .collect();
    while let Some(step) = stack.pop() {
        let id = match step {
            Step::Break(level) => {
                pending = pending.max(level);
                continue;
            }
            Step::Leave => {
                inside = None;
                continue;
            }
            Step::Visit(id) => id,
        };
        match &nodes[id].data {
            Data::Text(text) if text.trim().is_empty() => {
                if pending == 0 {
                    raw.push(' ');
                }
            }
            Data::Text(text) => {
                if !raw.is_empty() && pending > 0 {
                    raw.push_str(if pending > 1 { "\n\n" } else { "\n" });
                }
                pending = 0;
                match (&mut links, &inside) {
                    (Some(links), Some(link)) if links.len() < MAX_LINKS => {
                        links.push(link.clone());
                        let words = text.trim_start();
                        raw.push_str(if words.len() < text.len() { " " } else { "" });
                        let end = words.trim_end();
                        raw.push(BEGINS);
                        push(&mut raw, end);
                        raw.push(ENDS);
                        raw.push_str(if end.len() < words.len() { " " } else { "" });
                    }
                    _ => push(&mut raw, text),
                }
            }
            Data::Element { name, attrs, .. } => {
                let tag = &*name.local;
                if SKIP.contains(&tag) {
                    continue;
                }
                if tag == "a" && links.is_some() {
                    let words = text_of(&nodes, id, MAX_LINK_TEXT_CHARS);
                    let href = value_of(attrs, "href");
                    let link = href.and_then(|href| link_from_html(href, &words));
                    inside = link.map(|(_, link)| link);
                    stack.push(Step::Leave);
                }
                let level = match tag {
                    "br" => {
                        pending = (pending + 1).min(2);
                        continue;
                    }
                    "p" | "h1" | "h2" | "h3" | "h4" | "h5" | "h6" | "blockquote" | "pre"
                    | "table" | "ul" | "ol" | "dl" | "hr" | "figure" => 2,
                    "div" | "li" | "tr" | "dt" | "dd" | "section" | "article" | "header"
                    | "footer" | "address" | "center" | "form" | "fieldset" | "main" | "nav"
                    | "aside" | "details" | "summary" | "figcaption" | "caption" => 1,
                    "td" | "th" => {
                        raw.push(' ');
                        0
                    }
                    _ => 0,
                };
                pending = pending.max(level);
                stack.push(Step::Break(level));
                stack.extend(nodes[id].children.iter().rev().map(|&c| Step::Visit(c)));
            }
            Data::Document | Data::Other => {}
        }
    }
    plain_lines(&raw)
}

/// The words of the mail: a line break in there is a space.
fn push(raw: &mut String, text: &str) {
    let own = text.chars().filter(|c| !matches!(*c, BEGINS | ENDS));
    raw.extend(own.map(|c| if c == '\n' { ' ' } else { c }));
}

/// Each line cleaned (see [`clean_text`]), at most one empty line in a row.
fn plain_lines(raw: &str) -> String {
    let mut out = String::with_capacity(raw.len());
    let mut empty = false;
    for line in raw.split('\n') {
        let line = clean_text(line, usize::MAX);
        if line.is_empty() {
            empty = !out.is_empty();
            continue;
        }
        if !out.is_empty() {
            out.push_str(if empty { "\n\n" } else { "\n" });
        }
        empty = false;
        out.push_str(&line);
    }
    out
}

/// Cuts input above [`MAX_INPUT_BYTES`] at a character boundary. An element
/// cut in half at the end is dropped by the parser.
pub(super) fn cap(input: &str) -> (&str, bool) {
    if input.len() <= MAX_INPUT_BYTES {
        return (input, false);
    }
    let mut end = MAX_INPUT_BYTES;
    while !input.is_char_boundary(end) {
        end -= 1;
    }
    (&input[..end], true)
}
