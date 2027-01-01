//! What is said to a CalDAV or CardDAV server and what it answers, as text.

use roxmltree::{Document, Node};

use super::faces::Face;
use super::Kind;
use crate::clean::clean_text;

const DAV: &str = "DAV:";
const CAL: &str = "urn:ietf:params:xml:ns:caldav";
const CARD: &str = "urn:ietf:params:xml:ns:carddav";
const APPLE: &str = "http://apple.com/ns/ical/";
const SERVER: &str = "http://calendarserver.org/ns/";

pub const WHO: &str = r#"<?xml version="1.0" encoding="utf-8"?><propfind xmlns="DAV:"><prop><current-user-principal/></prop></propfind>"#;
const HOME: &str = r#"<?xml version="1.0" encoding="utf-8"?><propfind xmlns="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav"><prop><c:calendar-home-set/></prop></propfind>"#;
const BOOKS: &str = r#"<?xml version="1.0" encoding="utf-8"?><propfind xmlns="DAV:" xmlns:c="urn:ietf:params:xml:ns:carddav"><prop><c:addressbook-home-set/></prop></propfind>"#;
pub const CALENDARS: &str = r#"<?xml version="1.0" encoding="utf-8"?><propfind xmlns="DAV:" xmlns:c="urn:ietf:params:xml:ns:caldav" xmlns:a="http://apple.com/ns/ical/" xmlns:s="http://calendarserver.org/ns/"><prop><resourcetype/><displayname/><sync-token/><s:getctag/><a:calendar-color/><c:supported-calendar-component-set/><current-user-privilege-set/></prop></propfind>"#;
pub const TAGS: &str = r#"<?xml version="1.0" encoding="utf-8"?><propfind xmlns="DAV:"><prop><getetag/><resourcetype/></prop></propfind>"#;

/// Asks where the calendars or the address books are.
pub fn home_of(kind: Kind) -> &'static str {
    match kind {
        Kind::Dates => HOME,
        Kind::People => BOOKS,
    }
}

/// Asks for these appointments or contacts whole.
pub fn fetch(kind: Kind, hrefs: &[String]) -> String {
    let (report, space, data) = match kind {
        Kind::Dates => ("calendar-multiget", CAL, "calendar-data"),
        Kind::People => ("addressbook-multiget", CARD, "address-data"),
    };
    let mut out = format!(
        r#"<?xml version="1.0" encoding="utf-8"?><c:{report} xmlns="DAV:" xmlns:c="{space}"><prop><getetag/><c:{data}/></prop>"#
    );
    for href in hrefs {
        out.push_str("<href>");
        for c in href.chars() {
            match c {
                '&' => out.push_str("&amp;"),
                '<' => out.push_str("&lt;"),
                '>' => out.push_str("&gt;"),
                c => out.push(c),
            }
        }
        out.push_str("</href>");
    }
    out.push_str(&format!("</c:{report}>"));
    out
}

/// A calendar as the server tells of it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub href: String,
    pub name: String,
    pub color: Option<[u8; 3]>,
    /// Changes with everything in it.
    pub tag: Option<String>,
    /// The user may write into it, or the server does not say.
    pub writable: bool,
}

/// An appointment or a contact: where it is, which version, its text.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Item {
    pub href: String,
    pub tag: String,
    pub raw: String,
    /// The picture of a contact.
    pub face: Option<Face>,
}

fn child<'a, 'i>(node: Node<'a, 'i>, space: &str, name: &str) -> Option<Node<'a, 'i>> {
    node.children().find(|n| n.has_tag_name((space, name)))
}

fn text(node: Node<'_, '_>) -> Option<String> {
    let all: String = node.children().filter_map(|n| n.text()).collect();
    let all = all.trim();
    (!all.is_empty()).then(|| all.to_owned())
}

/// Every thing the answer tells of, with what it could tell.
fn told<'a, 'i>(read: &'a Document<'i>) -> impl Iterator<Item = (String, Vec<Node<'a, 'i>>)> {
    let all = read.root_element().children();
    all.filter(|n| n.has_tag_name((DAV, "response")))
        .filter_map(|one| {
            let href = child(one, DAV, "href").and_then(text)?;
            let parts = one.children().filter(|n| n.has_tag_name((DAV, "propstat")));
            let good = parts.filter(|part| {
                let status = child(*part, DAV, "status").and_then(text);
                status.is_none_or(|s| s.split(' ').nth(1) == Some("200"))
            });
            Some((href, good.filter_map(|p| child(p, DAV, "prop")).collect()))
        })
}

fn of<'a, 'i>(props: &[Node<'a, 'i>], space: &str, name: &str) -> Option<Node<'a, 'i>> {
    props.iter().find_map(|p| child(*p, space, name))
}

fn address(answer: &str, space: &str, name: &str) -> Option<String> {
    let read = Document::parse(answer).ok()?;
    let found = told(&read)
        .find_map(|(_, props)| child(of(&props, space, name)?, DAV, "href").and_then(text));
    found
}

/// The page of the user who logged in.
pub fn who(answer: &str) -> Option<String> {
    address(answer, DAV, "current-user-principal")
}

/// Where that user's calendars or address books are.
pub fn home(kind: Kind, answer: &str) -> Option<String> {
    match kind {
        Kind::Dates => address(answer, CAL, "calendar-home-set"),
        Kind::People => address(answer, CARD, "addressbook-home-set"),
    }
}

/// `None` when the answer makes no sense: then nothing here is given up.
pub fn calendars(kind: Kind, answer: &str) -> Option<Vec<Found>> {
    let read = Document::parse(answer).ok()?;
    read.root_element()
        .has_tag_name((DAV, "multistatus"))
        .then_some(())?;
    let found = told(&read).filter_map(|(href, props)| {
        let is = of(&props, DAV, "resourcetype")?;
        match kind {
            Kind::Dates => child(is, CAL, "calendar")?,
            Kind::People => child(is, CARD, "addressbook")?,
        };
        let holds = of(&props, CAL, "supported-calendar-component-set");
        let events = holds.is_none_or(|set| {
            let kinds = || set.children().filter(|n| n.has_tag_name((CAL, "comp")));
            let named = |n: &Node<'_, '_>| n.attribute("name").map(str::to_uppercase);
            kinds().next().is_none() || kinds().any(|n| named(&n).as_deref() == Some("VEVENT"))
        });
        events.then_some(())?;
        let name = of(&props, DAV, "displayname")
            .and_then(text)
            .unwrap_or_default();
        let tag = of(&props, SERVER, "getctag").and_then(text);
        Some(Found {
            href,
            name: clean_text(&name, 100),
            color: of(&props, APPLE, "calendar-color")
                .and_then(text)
                .and_then(|c| color(&c)),
            tag: tag.or_else(|| of(&props, DAV, "sync-token").and_then(text)),
            writable: of(&props, DAV, "current-user-privilege-set").is_none_or(may_write),
        })
    });
    Some(found.collect())
}

fn may_write(rights: Node<'_, '_>) -> bool {
    let has = |name| {
        let mut all = rights.children();
        all.any(|one| child(one, DAV, name).is_some())
    };
    has("all") || has("write") || (has("write-content") && has("bind"))
}

/// "#RRGGBB", with Apple two digits more for how much shows through.
fn color(text: &str) -> Option<[u8; 3]> {
    let digits = text.strip_prefix('#')?;
    if !matches!(digits.len(), 6 | 8) || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
        return None;
    }
    let two = |at: usize| u8::from_str_radix(&digits[at..at + 2], 16).ok();
    Some([two(0)?, two(2)?, two(4)?])
}

/// What is in a calendar, and which version of it.
pub fn tags(answer: &str) -> Option<Vec<(String, String)>> {
    let read = Document::parse(answer).ok()?;
    read.root_element()
        .has_tag_name((DAV, "multistatus"))
        .then_some(())?;
    let found = told(&read).filter_map(|(href, props)| {
        let folder = of(&props, DAV, "resourcetype")
            .is_some_and(|kind| child(kind, DAV, "collection").is_some());
        let tag = of(&props, DAV, "getetag").and_then(text)?;
        (!folder).then_some((href, tag))
    });
    Some(found.collect())
}

pub fn items(answer: &str) -> Option<Vec<Item>> {
    let read = Document::parse(answer).ok()?;
    let found = told(&read).filter_map(|(href, props)| {
        Some(Item {
            href,
            tag: of(&props, DAV, "getetag").and_then(text)?,
            raw: of(&props, CAL, "calendar-data")
                .or_else(|| of(&props, CARD, "address-data"))
                .and_then(text)?,
            face: None,
        })
    });
    Some(found.collect())
}
