//! A linear pre-scan that bounds how much work the HTML parser will do.
//!
//! The tree builder does work proportional to the nesting depth for many
//! tags, and it re-creates still-open formatting elements (`<b>`, `<font>`,
//! ...) whenever they were closed implicitly. Crafted input can make both
//! quadratic in the input size (seconds to minutes, gigabytes of nodes).
//! Browsers cap the depth of the tree; html5ever does not. Parts whose
//! estimate is too high are therefore shown as plain text instead.
//!
//! The estimate only uses the tokenizer and never switches it into raw-text
//! states, so it sees at least every tag the parser sees. Open elements are
//! counted per name, and an end tag only cancels an open start tag of the
//! same name; elements that cannot nest directly (void elements and those
//! with optional end tags) are not counted. So the estimated depth and the
//! estimated number of open formatting elements are upper bounds.
//!
//! Re-creating formatting elements happens at most once per tag and
//! creates at most as many elements as are open, so the number of elements
//! the parser creates is bounded by: start tags + (open formatting elements
//! at each tag) + (a constant per formatting end tag, for the adoption
//! agency algorithm).

use std::cell::{Cell, RefCell};
use std::collections::HashMap;

use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{
    BufferQueue, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use html5ever::LocalName;

/// Deeper estimated nesting is shown as text. Chromium caps its DOM depth
/// at 512, so real mails do not rely on more.
pub(super) const MAX_DEPTH: usize = 512;
/// Most elements the parser may be expected to create.
pub(super) const MAX_ELEMENTS: usize = 500_000;
/// Rounds of the adoption agency algorithm's outer loop.
const ADOPTION_ROUNDS: usize = 8;

/// Elements that never stay open across a sibling of the same name or
/// close each other implicitly.
const NOT_NESTING: &[&str] = &[
    "area", "base", "basefont", "bgsound", "br", "col", "embed", "frame", "hr", "image", "img",
    "input", "keygen", "link", "meta", "param", "source", "track", "wbr", "p", "li", "dt", "dd",
    "tr", "td", "th", "option", "optgroup", "rb", "rt", "rtc", "rp", "tbody", "thead", "tfoot",
    "colgroup", "caption", "html", "head", "body",
];

/// The formatting elements of the HTML parsing algorithm.
const FORMATTING: &[&str] = &[
    "a", "b", "big", "code", "em", "font", "i", "nobr", "s", "small", "strike", "strong", "tt", "u",
];

pub(super) struct Shape {
    /// The parser could get too deep or create too many elements.
    pub(super) too_complex: bool,
    /// All character data, for showing the part as text.
    pub(super) text: String,
}

#[derive(Default)]
struct Counter {
    open: RefCell<HashMap<LocalName, usize>>,
    depth: Cell<usize>,
    formatting: Cell<usize>,
    elements: Cell<usize>,
    too_complex: Cell<bool>,
    text: RefCell<String>,
}

impl Counter {
    fn tag(&self, kind: TagKind, name: &LocalName) {
        let formatting = FORMATTING.contains(&&**name);
        // Re-creation of open formatting elements, at most once per tag.
        let mut elements = self.elements.get().saturating_add(self.formatting.get());
        if kind == TagKind::StartTag {
            elements = elements.saturating_add(1);
        } else if formatting {
            // Adoption agency: up to 8 rounds, each cloning the element and
            // up to 3 other open formatting elements.
            let others = self.formatting.get().saturating_sub(1).min(3);
            elements = elements.saturating_add(ADOPTION_ROUNDS * (1 + others));
        }
        self.elements.set(elements);
        if !NOT_NESTING.contains(&&**name) {
            let mut open = self.open.borrow_mut();
            let count = open.entry(name.clone()).or_insert(0);
            let step = |cell: &Cell<usize>, up: bool| {
                cell.set(if up { cell.get() + 1 } else { cell.get() - 1 });
            };
            match kind {
                TagKind::StartTag => {
                    *count += 1;
                    step(&self.depth, true);
                    if formatting {
                        step(&self.formatting, true);
                    }
                }
                TagKind::EndTag if *count > 0 => {
                    *count -= 1;
                    step(&self.depth, false);
                    if formatting {
                        step(&self.formatting, false);
                    }
                }
                TagKind::EndTag => {}
            }
        }
        if self.depth.get() > MAX_DEPTH || self.elements.get() > MAX_ELEMENTS {
            self.too_complex.set(true);
        }
    }
}

impl TokenSink for Counter {
    type Handle = ();

    fn process_token(&self, token: Token, _line: u64) -> TokenSinkResult<()> {
        match token {
            Token::TagToken(tag) => self.tag(tag.kind, &tag.name),
            Token::CharacterTokens(text) => self.text.borrow_mut().push_str(&text),
            _ => {}
        }
        TokenSinkResult::Continue
    }
}

pub(super) fn scan(input: &str) -> Shape {
    let tokenizer = Tokenizer::new(Counter::default(), TokenizerOpts::default());
    let queue = BufferQueue::default();
    queue.push_back(StrTendril::from(input));
    let _ = tokenizer.feed(&queue);
    tokenizer.end();
    let counter = tokenizer.sink;
    Shape {
        too_complex: counter.too_complex.get(),
        text: counter.text.into_inner(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn complex(html: &str) -> bool {
        scan(html).too_complex
    }

    #[test]
    fn estimates() {
        assert!(!complex(&"<div>x</div>".repeat(10_000)));
        assert!(!complex(&"<p>x".repeat(10_000)));
        assert!(!complex(&"<li>x".repeat(10_000)));
        assert!(!complex(&"<br><img src=x>".repeat(10_000)));
        assert!(!complex(&"<b>x</b><i>y</i>".repeat(10_000)));
        assert!(complex(&"<div>".repeat(MAX_DEPTH + 1)));
        assert!(!complex(&"<div>".repeat(MAX_DEPTH)));
        // An end tag of another element does not cancel anything.
        assert!(complex(&"<div></p></span>".repeat(MAX_DEPTH + 1)));
        // Self-closing syntax does not close HTML elements.
        assert!(complex(&"<div/>".repeat(MAX_DEPTH + 1)));
        // Raw text is not trusted to stay raw (it does not in <svg>).
        assert!(complex(&format!(
            "<svg><style>{}",
            "<div>".repeat(MAX_DEPTH + 1)
        )));
        // Open formatting elements re-created in every block.
        let open: String = (0..200).map(|i| format!("<b id={i}>")).collect();
        assert!(complex(&format!("{open}{}", "<div>x</div>".repeat(5000))));
        assert_eq!(scan("<p>a<b>b</b></p>c").text, "abc");
    }
}
