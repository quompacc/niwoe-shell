//! An HTML part, cleaned for the program that draws it (`crate::web`).
//!
//! The part is parsed into a tree and written out again from a list of what
//! may stay: never by looking for bad strings. Active and embedded things go
//! with all that is in them, unknown elements leave their content behind. CSS
//! is filtered (see [`super::css`]). A link gets a number instead of its
//! target, a picture from the network is left out. The writer escapes text
//! and values; the only raw text is that of `<style>`, which cannot hold `</`.

use std::cell::{Cell, RefCell};
use std::io;

use html5ever::driver::{self, ParseOpts};
use html5ever::serialize::{self, SerializeOpts, Serializer, TraversalScope};
use html5ever::tendril::TendrilSink;
use html5ever::{local_name, ns, Attribute, LocalName, QualName};
use url::Url;

use super::css;
use super::dom::{Data, Dom, Id, Node};
use super::link::{self, percent_decode, Link};
use super::plain::cap;
use super::shape;

/// Link text longer than this is not looked at for domains.
pub(super) const MAX_LINK_TEXT_CHARS: usize = 2000;
/// More links are text.
pub const MAX_LINKS: usize = 5000;
/// Most pictures from the net one mail can ask for.
const MAX_REMOTE: usize = 1000;
/// Image `width`/`height` above this many pixels are dropped.
const MAX_IMAGE_PIXELS: f64 = 10_000.0;
/// An image at most this many pixels wide or high is a tracking pixel.
const PIXEL_SIZE: f64 = 2.0;

/// Elements that survive, in the HTML namespace only.
const ALLOWED_TAGS: &[&str] = &[
    "a",
    "abbr",
    "acronym",
    "address",
    "article",
    "aside",
    "b",
    "bdi",
    "bdo",
    "big",
    "blockquote",
    "br",
    "caption",
    "center",
    "cite",
    "code",
    "col",
    "colgroup",
    "dd",
    "del",
    "details",
    "dfn",
    "div",
    "dl",
    "dt",
    "em",
    "figcaption",
    "figure",
    "font",
    "footer",
    "h1",
    "h2",
    "h3",
    "h4",
    "h5",
    "h6",
    "header",
    "hgroup",
    "hr",
    "i",
    "img",
    "ins",
    "kbd",
    "li",
    "main",
    "mark",
    "nav",
    "ol",
    "p",
    "pre",
    "q",
    "rp",
    "rt",
    "ruby",
    "s",
    "samp",
    "section",
    "small",
    "span",
    "strike",
    "strong",
    "style",
    "sub",
    "summary",
    "sup",
    "table",
    "tbody",
    "td",
    "tfoot",
    "th",
    "thead",
    "time",
    "tr",
    "tt",
    "u",
    "ul",
    "var",
    "wbr",
];

/// Elements that go with everything inside them: active content, embedded
/// documents, form controls, head elements, SVG and MathML, raw text.
const REMOVED_WITH_CONTENT: &[&str] = &[
    "script",
    "noscript",
    "template",
    "iframe",
    "frame",
    "frameset",
    "noframes",
    "object",
    "embed",
    "applet",
    "param",
    "portal",
    "fencedframe",
    "input",
    "button",
    "select",
    "option",
    "optgroup",
    "datalist",
    "textarea",
    "keygen",
    "output",
    "selectedcontent",
    "base",
    "meta",
    "link",
    "title",
    "svg",
    "math",
    "audio",
    "video",
    "source",
    "track",
    "canvas",
    "map",
    "area",
    "xmp",
    "plaintext",
    "noembed",
    "dialog",
    "head",
];

/// Attributes allowed on every allowed element. None of them carries a URL.
const GENERIC_ATTRIBUTES: &[&str] = &[
    "style", "class", "id", "dir", "lang", "align", "valign", "width", "height", "bgcolor", "color",
];

/// Further attributes per element; `href` and `src` are written anew.
const TAG_ATTRIBUTES: &[(&str, &[&str])] = &[
    ("a", &["href"]),
    ("img", &["src", "alt", "border", "hspace", "vspace"]),
    (
        "table",
        &[
            "border",
            "cellpadding",
            "cellspacing",
            "summary",
            "frame",
            "rules",
        ],
    ),
    (
        "td",
        &["colspan", "rowspan", "nowrap", "abbr", "scope", "headers"],
    ),
    (
        "th",
        &["colspan", "rowspan", "nowrap", "abbr", "scope", "headers"],
    ),
    ("col", &["span"]),
    ("colgroup", &["span"]),
    ("font", &["face", "size"]),
    ("ol", &["start", "type", "reversed"]),
    ("ul", &["type"]),
    ("li", &["value", "type"]),
    ("hr", &["noshade", "size"]),
    ("time", &["datetime"]),
    ("details", &["open"]),
    ("style", &["media"]),
];

/// Cleaned HTML parts of a mail.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Html {
    /// What stands in the `<body>`.
    pub body: String,
    /// It brings colours along, made for a white sheet.
    pub colored: bool,
    /// The target of `href="n:3"` is the fourth.
    pub links: Vec<Link>,
    /// Pictures from the network that are not in here, by their address.
    /// Those that only tell the sender that the mail was opened do not count.
    pub remote: Vec<String>,
}

/// Where a picture is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Source<'a> {
    /// In the mail, with this Content-ID.
    Enclosed(&'a str),
    /// At this address, as it stands in [`Html::remote`].
    Web(&'a str),
}

/// Gives the `data:` address of a picture, if it is there.
pub type Pictures<'a> = &'a dyn Fn(Source<'_>) -> Option<String>;

impl Html {
    /// One more part, cleaned on its own: what one opens cannot swallow the
    /// next (EFAIL). `false`: it is made to keep the parser busy.
    ///
    pub fn add(&mut self, input: &str, picture: Pictures<'_>) -> bool {
        let (input, _) = cap(input);
        if shape::scan(input).too_complex {
            return false;
        }
        let nodes = driver::parse_fragment(
            Dom::new(),
            ParseOpts::default(),
            QualName::new(None, ns!(html), local_name!("div")),
            Vec::new(),
            false,
        )
        .one(input)
        .into_nodes();
        let pass = Pass {
            nodes: &nodes,
            picture,
            colored: Cell::new(self.colored),
            remote: RefCell::new(std::mem::take(&mut self.remote)),
            links: RefCell::new(std::mem::take(&mut self.links)),
        };
        let mut body = Vec::with_capacity(input.len());
        // Its children hang below an `html` element, the only child of the
        // document.
        if let Some(&root) = nodes[0].children.first() {
            // Writing into a Vec cannot fail.
            let part = Part { root, pass: &pass };
            let _ = serialize::serialize(&mut body, &part, SerializeOpts::default());
        }
        self.body.push_str("<div>");
        self.body.push_str(&String::from_utf8_lossy(&body));
        self.body.push_str("</div>");
        self.colored = pass.colored.get();
        self.remote = pass.remote.into_inner();
        self.links = pass.links.into_inner();
        true
    }

    /// A part that is plain text.
    pub fn add_text(&mut self, text: &str) {
        self.body.push_str("<pre>");
        for c in text.chars() {
            match c {
                '&' => self.body.push_str("&amp;"),
                '<' => self.body.push_str("&lt;"),
                c => self.body.push(c),
            }
        }
        self.body.push_str("</pre>");
    }
}

struct Pass<'a> {
    nodes: &'a [Node],
    picture: Pictures<'a>,
    colored: Cell<bool>,
    remote: RefCell<Vec<String>>,
    links: RefCell<Vec<Link>>,
}

struct Part<'a> {
    root: Id,
    pass: &'a Pass<'a>,
}

enum Op {
    Open(Id),
    Close(QualName),
}

impl serialize::Serialize for Part<'_> {
    fn serialize<S: Serializer>(&self, out: &mut S, _: TraversalScope) -> io::Result<()> {
        let nodes = self.pass.nodes;
        // An explicit stack: a stranger decides how deep it goes.
        let mut ops = Vec::new();
        let open = |ops: &mut Vec<Op>, id: Id| {
            ops.extend(nodes[id].children.iter().rev().map(|&c| Op::Open(c)));
        };
        open(&mut ops, self.root);
        while let Some(op) = ops.pop() {
            let id = match op {
                Op::Close(name) => {
                    out.end_elem(name)?;
                    continue;
                }
                Op::Open(id) => id,
            };
            match &nodes[id].data {
                Data::Text(text) => out.write_text(text)?,
                Data::Element { name, attrs, .. } => {
                    let tag = &*name.local;
                    if name.ns != ns!(html) || REMOVED_WITH_CONTENT.contains(&tag) {
                        continue;
                    }
                    if !ALLOWED_TAGS.contains(&tag) {
                        open(&mut ops, id);
                        continue;
                    }
                    let Some(attrs) = self.pass.element(id, tag, attrs) else {
                        continue;
                    };
                    out.start_elem(name.clone(), attrs.iter().map(|a| (&a.name, &*a.value)))?;
                    ops.push(Op::Close(name.clone()));
                    if tag == "style" {
                        let css = css::filter_stylesheet(&text_of(nodes, id, usize::MAX));
                        self.pass.look_for_colors(&css);
                        out.write_text(&css)?;
                    } else {
                        open(&mut ops, id);
                    }
                }
                Data::Document | Data::Other => {}
            }
        }
        Ok(())
    }
}

impl Pass<'_> {
    fn look_for_colors(&self, css: &str) {
        // Also `background` and `border-color`: made for white either way.
        if css.contains("color") || css.contains("background") || css.contains("COLOR") {
            self.colored.set(true);
        }
    }

    /// The attributes an element is written with, or `None` to drop it.
    fn element(&self, id: Id, tag: &str, attrs: &[Attribute]) -> Option<Vec<Attribute>> {
        let own = TAG_ATTRIBUTES.iter().find(|(t, _)| *t == tag);
        let own = own.map_or(&[][..], |(_, a)| *a);
        let mut kept: Vec<Attribute> = Vec::with_capacity(attrs.len() + 1);
        for attr in attrs {
            let local = &*attr.name.local;
            let allowed = GENERIC_ATTRIBUTES.contains(&local) || own.contains(&local);
            if attr.name.ns != ns!() || !allowed || matches!(local, "href" | "src") {
                continue;
            }
            if local == "style" {
                let value = css::filter_declarations(&attr.value);
                self.look_for_colors(&value);
                if !value.is_empty() {
                    kept.push(attribute("style", &value));
                }
                continue;
            }
            if matches!(local, "bgcolor" | "color") {
                self.colored.set(true);
            }
            kept.push(attr.clone());
        }
        match tag {
            "a" => {
                let number = value_of(attrs, "href").and_then(|href| self.link(id, href));
                kept.extend(number.map(|n| attribute("href", &format!("n:{n}"))));
            }
            "img" => {
                let src = self.image(attrs)?;
                // Sizes are written in a normalised form, or not at all.
                kept.retain(|a| !matches!(&*a.name.local, "width" | "height"));
                for name in ["width", "height"] {
                    let size = value_of(attrs, name).and_then(image_size);
                    kept.extend(size.map(|size| attribute(name, &size)));
                }
                kept.push(attribute("src", &src));
            }
            _ => {}
        }
        Some(kept)
    }

    /// The number of a link that may be opened.
    fn link(&self, id: Id, href: &str) -> Option<usize> {
        let mut links = self.links.borrow_mut();
        if links.len() >= MAX_LINKS {
            return None;
        }
        let text = text_of(self.nodes, id, MAX_LINK_TEXT_CHARS);
        let (_, link) = link::link_from_html(href, &text)?;
        links.push(link);
        Some(links.len() - 1)
    }

    /// Where a picture is shown from; only what is here already.
    fn image(&self, attrs: &[Attribute]) -> Option<String> {
        let src = value_of(attrs, "src")?.trim();
        if let Some(rest) = strip_scheme(src, "cid:") {
            let cid = percent_decode(rest);
            let cid = cid.trim().trim_start_matches('<').trim_end_matches('>');
            return (!cid.is_empty())
                .then(|| (self.picture)(Source::Enclosed(cid)))
                .flatten();
        }
        let url = Url::parse(src).ok()?;
        if !matches!(url.scheme(), "http" | "https") || is_tracking_pixel(attrs) {
            return None;
        }
        let here = (self.picture)(Source::Web(url.as_str()));
        let mut remote = self.remote.borrow_mut();
        if here.is_none() && remote.len() < MAX_REMOTE && !remote.iter().any(|r| r == url.as_str())
        {
            remote.push(url.into());
        }
        here
    }
}

/// The value of an attribute without namespace.
pub(super) fn value_of<'a>(attrs: &'a [Attribute], wanted: &str) -> Option<&'a str> {
    attrs
        .iter()
        .find(|a| a.name.ns == ns!() && &*a.name.local == wanted)
        .map(|a| &*a.value)
}

/// The rest of `url` after `scheme` (which ends in `:`), case-insensitive.
fn strip_scheme<'a>(url: &'a str, scheme: &str) -> Option<&'a str> {
    url.get(..scheme.len())
        .filter(|s| s.eq_ignore_ascii_case(scheme))
        .map(|_| &url[scheme.len()..])
}

/// Markup that hides an image or makes it tiny: `width` or `height` of at
/// most 2 pixels, or an inline style that does (see
/// [`css::hides_element`]). Classes and parent elements are not looked at.
fn is_tracking_pixel(attrs: &[Attribute]) -> bool {
    let tiny = |name| {
        matches!(
            value_of(attrs, name).and_then(html_length),
            Some(Length::Pixels(px)) if px <= PIXEL_SIZE
        )
    };
    tiny("width") || tiny("height") || value_of(attrs, "style").is_some_and(css::hides_element)
}

enum Length {
    Pixels(f64),
    Percent(f64),
}

/// An HTML `width`/`height` value, parsed like browsers do ("rules for
/// parsing dimension values"): leading whitespace, digits, an optional
/// fraction, then `%` for a percentage; anything else after the number is
/// ignored, so `1px` is 1 pixel. `None` if there is no number.
fn html_length(value: &str) -> Option<Length> {
    let value = value.trim_start_matches(|c: char| c.is_ascii_whitespace());
    let digits = |s: &str| s.bytes().take_while(u8::is_ascii_digit).count();
    let mut end = digits(value);
    if end == 0 {
        return None;
    }
    if value[end..].starts_with('.') {
        let fraction = digits(&value[end + 1..]);
        if fraction > 0 {
            end += 1 + fraction;
        }
    }
    let number: f64 = value[..end].parse().ok()?;
    Some(if value[end..].starts_with('%') {
        Length::Percent(number)
    } else {
        Length::Pixels(number)
    })
}

/// The `width`/`height` an image is written with: whole pixels up to
/// [`MAX_IMAGE_PIXELS`] or a percentage up to 100; anything else is
/// dropped.
fn image_size(value: &str) -> Option<String> {
    match html_length(value)? {
        Length::Pixels(px) if (1.0..=MAX_IMAGE_PIXELS).contains(&px.round()) => {
            Some(format!("{}", px.round()))
        }
        Length::Percent(p) if (1.0..=100.0).contains(&p.round()) => Some(format!("{}%", p.round())),
        _ => None,
    }
}

fn attribute(name: &str, value: &str) -> Attribute {
    Attribute {
        name: QualName::new(None, ns!(), LocalName::from(name)),
        value: value.into(),
    }
}

pub(super) fn text_of(nodes: &[Node], id: Id, max_chars: usize) -> String {
    let mut out = String::new();
    let mut stack: Vec<Id> = nodes[id].children.iter().rev().copied().collect();
    while let Some(next) = stack.pop() {
        match &nodes[next].data {
            Data::Text(text) => {
                out.push_str(text);
                if out.len() >= max_chars {
                    break;
                }
            }
            Data::Element { name, .. } if name.local != local_name!("style") => {
                stack.extend(nodes[next].children.iter().rev());
            }
            _ => {}
        }
    }
    out
}

#[cfg(test)]
#[path = "html_tests.rs"]
mod tests;
