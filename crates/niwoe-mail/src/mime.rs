//! Reading messages (MIME) with fixed limits (PLAN 4.4, 4.8 rule 5).
//!
//! `mail-parser` never fails on malformed input and decodes charsets
//! without panicking; the limits below keep hostile structures small. Text
//! and HTML parts are returned one by one, never joined: each is cleaned on
//! its own (EFAIL).

use std::borrow::Cow;

use async_imap::imap_proto::BodyStructure;
use mail_parser::{MessageParser, PartKind};

use crate::clean;

/// Deepest nesting of multiparts and attached messages.
pub const MAX_DEPTH: usize = 16;
/// Most MIME parts of one message.
pub const MAX_PARTS: usize = 500;
/// Largest header block of one message or part.
pub const MAX_HEADER_SIZE: usize = 256 * 1024;
/// Most header fields of one message or part.
const MAX_HEADERS: usize = 2000;
/// Longest text part shown; longer ones are cut.
const MAX_TEXT_BYTES: usize = 2 * 1024 * 1024;
/// Most addresses kept per header kind.
const MAX_ADDRESSES: usize = 100;
/// Longest Message-ID, In-Reply-To or References value kept.
const MAX_ID_LEN: usize = 8 * 1024;
/// Most Authentication-Results fields looked at.
const MAX_AUTH_RESULTS: usize = 20;

/// Inline image types the mail frame may show; never SVG.
const INLINE_IMAGE_TYPES: &[&str] = &["image/png", "image/jpeg", "image/gif", "image/webp"];

fn parser() -> MessageParser {
    MessageParser::new()
        .max_depth(MAX_DEPTH)
        .max_parts(MAX_PARTS)
        .max_header_size(MAX_HEADER_SIZE)
        .max_headers(MAX_HEADERS)
}

/// A (display name, address) pair as written, not yet cleaned.
pub type RawAddress = (Option<String>, String);

/// The header fields the list needs, decoded but not yet cleaned.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HeaderInfo {
    /// Every address of every From field.
    pub from: Vec<RawAddress>,
    pub reply_to: Vec<RawAddress>,
    /// To and Cc.
    pub recipients: Vec<RawAddress>,
    pub subject: String,
    /// Unix seconds, if the Date field is valid.
    pub date: Option<i64>,
    pub message_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub references: Option<String>,
    /// Authentication-Results values, topmost first.
    pub auth_results: Vec<String>,
    /// Top-level `type/subtype` in lower case.
    pub content_type: Option<String>,
}

/// Reads the header fields of a header block (or a whole message).
pub fn header_info(raw: &[u8]) -> HeaderInfo {
    let Some(message) = parser().parse_headers(raw) else {
        return HeaderInfo::default();
    };
    let root = message.root();
    let addresses = |lists: &mut dyn Iterator<Item = mail_parser::AddressList<'_>>| {
        let mut out = Vec::new();
        for list in lists {
            for mailbox in list.mailboxes() {
                if out.len() >= MAX_ADDRESSES {
                    break;
                }
                out.push((
                    mailbox.name().map(str::to_owned),
                    mailbox.address().unwrap_or_default().to_owned(),
                ));
            }
        }
        out
    };
    let ids = |list: Option<mail_parser::TextList<'_>>| {
        list.map(|l| l.iter().collect::<Vec<_>>().join(" "))
            .filter(|s| !s.is_empty() && s.len() <= MAX_ID_LEN)
    };
    let mut recipients = addresses(&mut root.all_to());
    recipients.extend(addresses(&mut root.all_cc()));
    recipients.truncate(MAX_ADDRESSES);
    let info = HeaderInfo {
        from: addresses(&mut root.all_from()),
        reply_to: addresses(&mut root.reply_to().into_iter()),
        recipients,
        subject: root.subject().unwrap_or_default().to_owned(),
        date: root
            .date()
            .filter(mail_parser::DateTime::is_valid)
            .map(|d| d.to_timestamp()),
        message_id: root
            .message_id()
            .filter(|id| id.len() <= MAX_ID_LEN)
            .map(str::to_owned),
        in_reply_to: ids(root.in_reply_to()),
        references: ids(root.references()),
        auth_results: root
            .headers()
            .all("Authentication-Results")
            .take(MAX_AUTH_RESULTS)
            .map(|h| unfold(&String::from_utf8_lossy(h.raw_value())))
            .collect(),
        content_type: root.content_type().map(|ct| content_type_name(&ct)),
    };
    info
}

/// The To and the Cc addresses of a message, apart (for reply all).
pub fn to_and_cc(raw: &[u8]) -> (Vec<RawAddress>, Vec<RawAddress>) {
    let Some(message) = parser().parse_headers(raw) else {
        return (Vec::new(), Vec::new());
    };
    let root = message.root();
    let collect = |lists: &mut dyn Iterator<Item = mail_parser::AddressList<'_>>| {
        let mut out = Vec::new();
        for list in lists {
            for mailbox in list.mailboxes() {
                if out.len() >= MAX_ADDRESSES {
                    break;
                }
                out.push((
                    mailbox.name().map(str::to_owned),
                    mailbox.address().unwrap_or_default().to_owned(),
                ));
            }
        }
        out
    };
    let to = collect(&mut root.all_to());
    let cc = collect(&mut root.all_cc());
    (to, cc)
}

/// A header value on one line.
fn unfold(value: &str) -> String {
    value
        .split(['\r', '\n'])
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
}

fn content_type_name(ct: &mail_parser::ContentType<'_>) -> String {
    match ct.subtype() {
        Some(sub) => format!("{}/{}", ct.ctype(), sub).to_ascii_lowercase(),
        None => ct.ctype().to_ascii_lowercase(),
    }
}

/// What the list shows about the structure, from IMAP's BODYSTRUCTURE.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Structure {
    pub has_attachment: bool,
    pub has_invitation: bool,
}

/// Attachments: parts marked as attachment, attached messages, and
/// non-text parts that are not inline images of a `multipart/related`.
/// Invitations: a `text/calendar` (or `application/ics`) part anywhere.
pub fn structure(body: &BodyStructure<'_>) -> Structure {
    let mut out = Structure::default();
    walk(body, false, 0, &mut out);
    out
}

fn walk(body: &BodyStructure<'_>, in_related: bool, depth: usize, out: &mut Structure) {
    if depth > MAX_DEPTH {
        return;
    }
    let (common, other) = match body {
        BodyStructure::Multipart { common, bodies, .. } => {
            let related = common.ty.subtype.eq_ignore_ascii_case("related");
            for part in bodies.iter().take(MAX_PARTS) {
                walk(part, related, depth + 1, out);
            }
            return;
        }
        BodyStructure::Message { .. } => {
            out.has_attachment = true;
            return;
        }
        BodyStructure::Basic { common, other, .. } | BodyStructure::Text { common, other, .. } => {
            (common, other)
        }
    };
    let ty = common.ty.ty.to_ascii_lowercase();
    let sub = common.ty.subtype.to_ascii_lowercase();
    if (ty == "text" && sub == "calendar") || (ty == "application" && sub == "ics") {
        // Shown as the invitation marker, not as a paperclip.
        out.has_invitation = true;
        return;
    }
    let disposition = common
        .disposition
        .as_ref()
        .map(|d| d.ty.to_ascii_lowercase());
    let attachment = match disposition.as_deref() {
        Some("attachment") => true,
        _ => ty != "text" && ty != "multipart" && !(in_related && other.id.is_some()),
    };
    if attachment {
        out.has_attachment = true;
    }
}

/// The same markers from a whole raw message.
pub fn structure_of(raw: &[u8]) -> Structure {
    let Some(message) = parser().parse(raw) else {
        return Structure::default();
    };
    let body = parse_body(raw);
    let inline = |p: &PartInfo| body.inline_images.iter().any(|i| i.index == p.index);
    let calendar = |ct: &str| matches!(ct, "text/calendar" | "application/ics");
    let has_invitation = message.parts().any(|p| {
        p.content_type()
            .is_some_and(|ct| calendar(&content_type_name(&ct)))
    });
    Structure {
        has_attachment: body
            .attachments
            .iter()
            .any(|p| !inline(p) && !calendar(&p.content_type)),
        has_invitation,
    }
}

/// Best guess without BODYSTRUCTURE, from the top-level Content-Type.
pub fn structure_from_content_type(content_type: Option<&str>) -> Structure {
    let ct = content_type.unwrap_or("text/plain");
    Structure {
        has_attachment: ct == "multipart/mixed",
        has_invitation: ct == "text/calendar",
    }
}

/// One body block, as decoded text; cleaned later, each on its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum BodyText {
    Plain(String),
    Html(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PartInfo {
    /// Stable index of the part within the message.
    pub index: u32,
    /// File name as written (to be cleaned before display).
    pub name: Option<String>,
    /// `type/subtype` in lower case.
    pub content_type: String,
    /// Decoded size in bytes.
    pub size: usize,
    /// Content-ID without angle brackets.
    pub content_id: Option<String>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct ParsedBody {
    /// Shown one after another.
    pub blocks: Vec<BodyText>,
    pub attachments: Vec<PartInfo>,
    /// Image parts with a Content-ID and an allowed type, for `cid:`.
    pub inline_images: Vec<PartInfo>,
}

/// Picks the blocks to show: the HTML version of every alternative where
/// there is one, else the text version; several inline parts of a
/// `multipart/mixed` become several blocks (RFC 8621 body lists).
pub fn parse_body(raw: &[u8]) -> ParsedBody {
    let Some(message) = parser().parse(raw) else {
        return ParsedBody::default();
    };
    let root = message.root();
    let mut blocks = Vec::new();
    let html: Vec<_> = root.html_body().collect();
    let chosen = if html.is_empty() {
        root.text_body().collect()
    } else {
        html
    };
    for part in chosen {
        match part.kind() {
            PartKind::Html => {
                if let Some(text) = part.text() {
                    blocks.push(BodyText::Html(text.into_owned()));
                }
            }
            PartKind::Text => {
                if let Some(text) = part.text() {
                    blocks.push(BodyText::Plain(cut(text)));
                }
            }
            _ => {}
        }
    }
    let mut attachments = Vec::new();
    let mut inline_images = Vec::new();
    for part in root.attachments() {
        let info = part_info(&part);
        if info.content_id.is_some() && INLINE_IMAGE_TYPES.contains(&info.content_type.as_str()) {
            inline_images.push(info.clone());
        }
        attachments.push(info);
    }
    // Inline images inside the body lists (multipart/related) are no
    // attachments, but `cid:` may still point at them.
    for part in root.parts() {
        if matches!(part.kind(), PartKind::Binary | PartKind::InlineBinary)
            && !inline_images.iter().any(|i| i.index == part.id())
        {
            let info = part_info(&part);
            if info.content_id.is_some() && INLINE_IMAGE_TYPES.contains(&info.content_type.as_str())
            {
                inline_images.push(info);
            }
        }
    }
    ParsedBody {
        blocks,
        attachments,
        inline_images,
    }
}

fn part_info(part: &mail_parser::MessagePart<'_>) -> PartInfo {
    let content_type = part.content_type().map_or_else(
        || "application/octet-stream".to_owned(),
        |ct| content_type_name(&ct),
    );
    let name = part.attachment_name().map(str::to_owned).or_else(|| {
        // An attached message is named after its subject.
        match part.kind() {
            PartKind::Message(nested) => nested.subject().map(|s| format!("{s}.eml")),
            _ => None,
        }
    });
    PartInfo {
        index: part.id(),
        name,
        content_type,
        size: part.decoded_len(),
        content_id: part
            .content_id()
            .map(|id| {
                id.trim()
                    .trim_start_matches('<')
                    .trim_end_matches('>')
                    .to_owned()
            })
            .filter(|id| !id.is_empty()),
    }
}

/// The decoded bytes of one part (attachment or inline image).
pub fn part_content(raw: &[u8], index: u32) -> Option<Vec<u8>> {
    let message = parser().parse(raw)?;
    let part = message.part(index)?;
    if part.is_multipart() {
        return None;
    }
    Some(part.decoded().into_owned())
}

fn cut(text: Cow<'_, str>) -> String {
    if text.len() <= MAX_TEXT_BYTES {
        return text.into_owned();
    }
    let mut end = MAX_TEXT_BYTES;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text[..end].to_owned()
}

/// Length of a snippet, in characters.
pub const SNIPPET_CHARS: usize = 200;

/// Most characters of a body's text in the search index.
pub const SEARCH_CHARS: usize = 200_000;

/// What is stored with a cached body besides the raw message.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BodyTexts {
    /// For the list, see [`snippet`].
    pub snippet: String,
    /// For the search index: every text block (HTML as text), cleaned, one
    /// line, at most [`SEARCH_CHARS`] characters.
    pub search: String,
}

/// Snippet and search text of a raw message, parsed once.
pub fn texts(raw: &[u8]) -> BodyTexts {
    let body = parse_body(raw);
    BodyTexts {
        snippet: snippet_of(&body),
        search: search_text_of(&body),
    }
}

fn search_text_of(body: &ParsedBody) -> String {
    let mut text = String::new();
    for block in &body.blocks {
        // Enough bytes for the characters kept; the rest is not looked at.
        if text.len() >= SEARCH_CHARS * 4 {
            break;
        }
        match block {
            BodyText::Plain(plain) => text.push_str(plain),
            BodyText::Html(html) => text.push_str(&clean::html_to_text(html)),
        }
        text.push('\n');
    }
    clean::clean_text(&text, SEARCH_CHARS)
}

/// The first characters of the first text block, cleaned, for the list.
pub fn snippet(raw: &[u8]) -> String {
    snippet_of(&parse_body(raw))
}

fn snippet_of(body: &ParsedBody) -> String {
    let text = match body.blocks.first() {
        Some(BodyText::Plain(text)) => {
            // Quoted lines say little about the message.
            let lines: Vec<&str> = text
                .lines()
                .filter(|l| !l.trim_start().starts_with('>'))
                .take(40)
                .collect();
            lines.join(" ")
        }
        Some(BodyText::Html(html)) => {
            let prefix = cut_bytes(html, 256 * 1024);
            clean::html_to_text(prefix)
        }
        None => String::new(),
    };
    clean::clean_text(&text, SNIPPET_CHARS)
}

fn cut_bytes(text: &str, max: usize) -> &str {
    if text.len() <= max {
        return text;
    }
    let mut end = max;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

#[cfg(test)]
#[path = "mime_tests.rs"]
mod tests;
