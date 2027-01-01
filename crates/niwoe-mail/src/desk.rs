//! What the window shows of the stored mail: folders, lines of a list, one
//! mail. Everything in it is cleaned; nothing here asks the network.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::ops::Range;
use std::rc::Rc;

use crate::clean::{self, Dmarc, Html, Link, SenderWarning, Source};
use crate::letter::file_name;
use crate::mime::{self, BodyText};
use crate::net::Role;
use crate::pictures::Loaded;
use crate::post::Query;
use crate::store::{Broken, ListScope, MessageRow, Store};
use crate::sync::{parse_address_lines, warnings_from_bits};

/// Between the levels of a folder's name.
pub const LEVEL: char = '\u{1f}';
/// More of a mail's text is not shown.
const MOST_TEXT: usize = 200_000;

/// A folder in the left column.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Shelf {
    pub id: i64,
    pub role: Option<Role>,
    /// The last part of its name.
    pub name: String,
    pub depth: usize,
    pub unread: u32,
}

/// The folders of an account: the known ones first, then the user's own,
/// each below the one it lies in.
pub fn shelves(store: &Store, account: u32) -> Result<Vec<Shelf>, Broken> {
    const FIRST: [Role; 6] = [
        Role::Inbox,
        Role::Drafts,
        Role::Sent,
        Role::Archive,
        Role::Spam,
        Role::Trash,
    ];
    let unread = store.unread_counts(account)?;
    let mut folders = store.folders(account)?;
    let place = |role: Option<Role>| FIRST.iter().position(|r| Some(*r) == role);
    folders.sort_by_cached_key(|f| {
        let place = place(f.role).unwrap_or(FIRST.len());
        (place, f.name.to_lowercase())
    });
    let shelf = |f: crate::store::Folder| {
        let mut levels: Vec<&str> = f.name.split(LEVEL).collect();
        // Many servers keep every folder below the inbox.
        if levels.len() > 1 && levels[0].eq_ignore_ascii_case("INBOX") {
            levels.remove(0);
        }
        let counts = matches!(f.role, None | Some(Role::Inbox | Role::Archive));
        let unread = unread.iter().find(|(id, _)| *id == f.id && counts);
        Shelf {
            id: f.id,
            role: f.role,
            name: levels.last().copied().unwrap_or_default().to_owned(),
            depth: if f.role.is_some() {
                0
            } else {
                levels.len() - 1
            },
            unread: unread.map_or(0, |(_, n)| *n),
        }
    };
    Ok(folders.into_iter().map(shelf).collect())
}

/// A mail in a list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Line {
    pub id: i64,
    pub folder: i64,
    /// Who wrote it; in the user's own mails who gets it.
    pub who: String,
    pub subject: String,
    pub snippet: String,
    pub date: i64,
    pub unread: bool,
    pub flagged: bool,
    pub attachment: bool,
    /// The sender is not what it seems.
    pub doubtful: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lines {
    pub scope: ListScope,
    pub lines: Vec<Line>,
    /// There are more on this computer.
    pub more: bool,
    /// There are older ones at the provider.
    pub older: bool,
}

pub fn lines(store: &Store, scope: ListScope, count: u32) -> Result<Lines, Broken> {
    let folders = in_scope(store, scope)?;
    let rows = store.list_messages(scope, None, count.saturating_add(1))?;
    let older = !unfinished(store, &folders)?.is_empty();
    Ok(list(scope, &folders, rows, count, older))
}

/// New mail in an inbox, newest first.
pub fn arrived(store: &Store, folder: i64, above: u32) -> Result<Vec<Line>, Broken> {
    let rows = store.arrived(folder, above)?;
    Ok(rows.into_iter().map(|row| line(row, false)).collect())
}

/// Where a search looks: everywhere but in spam and trash, unless it begins
/// there.
pub fn looked_through(store: &Store, scope: ListScope) -> Result<Folders, Broken> {
    let odd = |f: &crate::store::Folder| matches!(f.role, Some(Role::Spam | Role::Trash));
    let here = in_scope(store, scope)?;
    if here.iter().any(odd) {
        return Ok(here);
    }
    let mut all = store.all_folders()?;
    all.retain(|f| !odd(f));
    Ok(all)
}

/// What is looked for, as far as it is here; `also` was found elsewhere.
pub fn find(store: &Store, query: &Query, also: &[i64], count: u32) -> Result<Lines, Broken> {
    let folders = looked_through(store, query.scope)?;
    let ids: Vec<i64> = folders.iter().map(|f| f.id).collect();
    let rows = store.find(&query.text, &ids, also, count.saturating_add(1))?;
    Ok(list(query.scope, &folders, rows, count, false))
}

/// One row more than `count` was asked for.
fn list(
    scope: ListScope,
    folders: &[crate::store::Folder],
    mut rows: Vec<MessageRow>,
    count: u32,
    older: bool,
) -> Lines {
    let more = rows.len() > count as usize;
    rows.truncate(count as usize);
    let own = |row: &MessageRow| {
        let folder = folders.iter().find(|f| f.id == row.folder_id);
        folder.is_some_and(|f| matches!(f.role, Some(Role::Sent | Role::Drafts)))
    };
    let lines = rows.into_iter().map(|row| {
        let own = own(&row);
        line(row, own)
    });
    Lines {
        scope,
        lines: lines.collect(),
        more,
        older,
    }
}

fn line(row: MessageRow, own: bool) -> Line {
    let m = row.message;
    let who = match own {
        true => names(&m.recipients),
        false => called(&m.from_name, &m.from_address),
    };
    Line {
        id: row.id,
        folder: row.folder_id,
        who,
        subject: m.subject,
        snippet: row.snippet,
        date: m.date,
        unread: !m.flags.seen,
        flagged: m.flags.flagged,
        attachment: m.has_attachment,
        doubtful: m.sender_warnings != 0 || m.dmarc == Dmarc::Fail,
    }
}

fn called(name: &str, address: &str) -> String {
    let name = if name.is_empty() { address } else { name };
    name.to_owned()
}

fn names(lines: &str) -> String {
    let all = parse_address_lines(lines);
    let all: Vec<_> = all.iter().map(|(n, a)| called(n, a)).collect();
    all.join(", ")
}

fn in_scope(store: &Store, scope: ListScope) -> Result<Vec<crate::store::Folder>, Broken> {
    match scope {
        ListScope::Folder(id) => Ok(store.folder(id)?.into_iter().collect()),
        ListScope::Unified => store.inboxes(),
    }
}

type Folders = Vec<crate::store::Folder>;

fn unfinished(store: &Store, folders: &[crate::store::Folder]) -> Result<Folders, Broken> {
    let mut open = Vec::new();
    for folder in folders {
        // One that was never opened comes by itself.
        let sync = store.folder_sync(folder.id)?;
        if sync.is_some_and(|s| !s.complete && s.uidnext.is_some()) {
            open.push(folder.clone());
        }
    }
    Ok(open)
}

/// The folders with older mail at the provider.
pub fn with_older(store: &Store, scope: ListScope) -> Result<Folders, Broken> {
    unfinished(store, &in_scope(store, scope)?)
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attachment {
    /// Which part of the mail it is.
    pub part: u32,
    /// Empty when it has none.
    pub name: String,
    pub size: u64,
}

/// A mail to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reading {
    pub id: i64,
    pub subject: String,
    pub from: (String, String),
    pub to: String,
    pub date: i64,
    pub warnings: Vec<SenderWarning>,
    /// The provider says it is not from there.
    pub forged: bool,
    /// The parts with a design; `text` says the same.
    pub web: Option<Html>,
    /// It has one, but could not be drawn.
    pub undrawn: bool,
    /// The same, put aside while its text shows.
    pub design: Option<Html>,
    /// The pictures from the network were asked for.
    pub loaded: bool,
    pub text: String,
    /// The links in `text`, in order, and where they are.
    pub links: Vec<(Range<usize>, Link)>,
    /// It goes on, but is too long.
    pub cut: bool,
    pub attachments: Vec<Attachment>,
}

/// The text of a mail, and whether it is longer than that.
pub fn text(raw: &[u8]) -> (String, bool) {
    let (text, _, cut) = text_of(&mime::parse_body(raw));
    (text, cut)
}

type Links = Vec<(Range<usize>, Link)>;

fn text_of(body: &mime::ParsedBody) -> (String, Links, bool) {
    let (mut text, mut links) = (String::new(), Links::new());
    // One by one: what one block opens must not swallow the next.
    for block in &body.blocks {
        let (words, own) = match block {
            BodyText::Plain(plain) => {
                // As wide as it shows.
                let lines = clean::clean_lines(plain, MOST_TEXT + 1).replace('\t', "    ");
                (thin(lines.trim_matches('\n')), Links::new())
            }
            BodyText::Html(html) => clean::html_to_linked_text(html),
        };
        if words.is_empty() {
            continue;
        }
        if !text.is_empty() {
            text.push_str("\n\n");
        }
        // An address that is written out may be the words of another link.
        let mut all = clean::links_in_text(&words);
        all.retain(|(r, _)| {
            let next = own.partition_point(|(o, _)| o.end <= r.start);
            own.get(next).is_none_or(|(o, _)| o.start >= r.end)
        });
        all.extend(own);
        all.sort_by_key(|(r, _)| r.start);
        let from = text.len();
        links.extend(
            all.into_iter()
                .map(|(r, l)| (r.start + from..r.end + from, l)),
        );
        text.push_str(&words);
    }
    let end = text.char_indices().nth(MOST_TEXT).map(|(end, _)| end);
    if let Some(end) = end {
        text.truncate(end);
        links.retain(|(r, _)| r.end <= end);
    }
    (text, links, end.is_some())
}

/// `pictures`: those from the network, once the user asked for them.
pub fn reading(row: &MessageRow, raw: &[u8], pictures: Option<&Loaded>) -> Reading {
    let body = mime::parse_body(raw);
    let (text, links, cut) = text_of(&body);
    let (web, shown) = design(raw, &body, pictures);
    let left = body
        .attachments
        .iter()
        .filter(|p| !shown.contains(&p.index));
    let attachments = left.map(|part| Attachment {
        part: part.index,
        // As it is called when it is kept.
        name: part.name.as_deref().map(file_name).unwrap_or_default(),
        size: part.size as u64,
    });
    let m = &row.message;
    Reading {
        id: row.id,
        subject: m.subject.clone(),
        from: (m.from_name.clone(), m.from_address.clone()),
        to: names(&m.recipients),
        date: m.date,
        warnings: warnings_from_bits(m.sender_warnings),
        forged: m.dmarc == Dmarc::Fail,
        web,
        design: None,
        undrawn: false,
        loaded: pictures.is_some(),
        text,
        links,
        cut,
        attachments: attachments.collect(),
    }
}

/// The largest pictures of a mail that are shown in it, together.
const MOST_PICTURES: usize = 12 << 20;
/// Reading one goes through the whole mail.
const MOST_DIFFERENT: usize = 200;

/// The mail with its design, and the parts of it that show in there.
fn design(
    raw: &[u8],
    body: &mime::ParsedBody,
    pictures: Option<&Loaded>,
) -> (Option<Html>, Vec<u32>) {
    let is_html = |block: &BodyText| matches!(block, BodyText::Html(_));
    if !body.blocks.iter().any(is_html) {
        return (None, Vec::new());
    }
    let shown = RefCell::new(Vec::new());
    let room = Cell::new(MOST_PICTURES);
    // Each is read once, however often the mail shows it.
    let read = RefCell::new(HashMap::<u32, Option<Rc<str>>>::new());
    let picture = |from: Source| {
        let cid = match from {
            Source::Enclosed(cid) => cid,
            Source::Web(address) => {
                let (kind, data) = pictures?.get(address)?;
                room.set(room.get().checked_sub(data.len())?);
                return Some(format!("data:{kind};base64,{}", base64(data)));
            }
        };
        let mut all = body.inline_images.iter();
        let part = all.find(|p| p.content_id.as_deref() == Some(cid))?;
        let left = room.get().checked_sub(part.size)?;
        let mut read = read.borrow_mut();
        if read.len() >= MOST_DIFFERENT && !read.contains_key(&part.index) {
            return None;
        }
        let picture = read.entry(part.index).or_insert_with(|| {
            let data = mime::part_content(raw, part.index)?;
            shown.borrow_mut().push(part.index);
            let kind = &part.content_type;
            Some(format!("data:{kind};base64,{}", base64(&data)).into())
        });
        let picture = picture.as_ref()?;
        room.set(left);
        Some(picture.to_string())
    };
    let mut html = Html::default();
    for block in &body.blocks {
        match block {
            BodyText::Plain(text) => html.add_text(&clean::clean_lines(text, MOST_TEXT)),
            // Made to keep the parser busy: the text will do.
            BodyText::Html(part) if !html.add(part, &picture) => return (None, Vec::new()),
            BodyText::Html(_) => {}
        }
    }
    (Some(html), shown.into_inner())
}

fn base64(data: &[u8]) -> String {
    const SIGNS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    for three in data.chunks(3) {
        let at = |i: usize| u32::from(three.get(i).copied().unwrap_or(0));
        let bits = at(0) << 16 | at(1) << 8 | at(2);
        for i in 0..4 {
            let sign = SIGNS[(bits >> (18 - 6 * i) & 63) as usize];
            out.push(if i <= three.len() { sign as char } else { '=' });
        }
    }
    out
}

/// Never more than one empty line; mails made of tables are full of them.
fn thin(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    let mut empty = 0;
    for line in text.lines() {
        let line = line.trim_end();
        empty = if line.is_empty() { empty + 1 } else { 0 };
        if empty > 1 {
            continue;
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(line);
    }
    out
}

#[cfg(test)]
#[path = "desk_tests.rs"]
mod tests;
