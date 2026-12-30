//! From what the server sends to a line in the list.

use async_imap::imap_proto::{AttributeValue, MessageSection, SectionPath};

use super::time::parse_internal_date;
use crate::store::{MessageFlags, NewMessage};
use crate::{clean, mime};

/// Longest subject and most addresses that are kept.
const MAX_SUBJECT_CHARS: usize = 500;
const MAX_LIST_ADDRESSES: usize = 50;

/// The parts of a FETCH answer the sync uses.
#[derive(Debug, Default)]
pub(super) struct Fetched {
    pub uid: Option<u32>,
    pub flags: MessageFlags,
    pub size: Option<u32>,
    /// Unix seconds.
    pub internal_date: Option<i64>,
    pub structure: Option<mime::Structure>,
    pub header: Option<Vec<u8>>,
    pub body: Option<Vec<u8>>,
}

pub(super) fn fetched(attributes: &[AttributeValue<'_>]) -> Fetched {
    let mut out = Fetched::default();
    for attribute in attributes {
        match attribute {
            AttributeValue::Uid(uid) => out.uid = Some(*uid),
            AttributeValue::Flags(flags) => {
                for flag in flags {
                    let flag = flag.as_ref();
                    if flag.eq_ignore_ascii_case("\\Seen") {
                        out.flags.seen = true;
                    } else if flag.eq_ignore_ascii_case("\\Flagged") {
                        out.flags.flagged = true;
                    } else if flag.eq_ignore_ascii_case("\\Answered") {
                        out.flags.answered = true;
                    }
                }
            }
            AttributeValue::Rfc822Size(size) => out.size = Some(*size),
            AttributeValue::InternalDate(date) => out.internal_date = parse_internal_date(date),
            AttributeValue::BodyStructure(structure) => {
                out.structure = Some(mime::structure(structure));
            }
            AttributeValue::BodySection {
                section: Some(SectionPath::Full(MessageSection::Header)),
                data: Some(data),
                ..
            } => out.header = Some(data.to_vec()),
            AttributeValue::BodySection {
                section: None,
                data: Some(data),
                ..
            } => out.body = Some(data.to_vec()),
            _ => {}
        }
    }
    out
}

/// The line in the list for a fetched head, cleaned.
pub(super) fn header_message(fetch: &Fetched, verdicts: &[&str]) -> Option<NewMessage> {
    let uid = fetch.uid?;
    let info = mime::header_info(fetch.header.as_deref().unwrap_or_default());
    let sender = clean::sender(&info.from, &info.reply_to);
    let structure = fetch
        .structure
        .unwrap_or_else(|| mime::structure_from_content_type(info.content_type.as_deref()));
    let said: Vec<&str> = info.auth_results.iter().map(String::as_str).collect();
    let dmarc = clean::dmarc(&said, verdicts, sender.domain.as_deref());
    Some(NewMessage {
        uid,
        message_id: info.message_id,
        in_reply_to: info.in_reply_to,
        references: info.references,
        from_name: sender.name,
        from_address: sender.address,
        reply_to: address_lines(&info.reply_to),
        recipients: address_lines(&info.recipients),
        subject: clean::clean_text(&info.subject, MAX_SUBJECT_CHARS),
        // INTERNALDATE is set by the receiving server; a forged Date
        // header cannot pin a message to the top of the list.
        date: fetch.internal_date.or(info.date).unwrap_or(0),
        size: fetch.size.unwrap_or(0),
        flags: fetch.flags,
        has_attachment: structure.has_attachment,
        has_invitation: structure.has_invitation,
        sender_warnings: warning_bits(&sender.warnings),
        dmarc,
    })
}

/// One `name\taddress` line per address, cleaned.
pub fn address_lines(addresses: &[mime::RawAddress]) -> String {
    addresses
        .iter()
        .take(MAX_LIST_ADDRESSES)
        .map(|(name, address)| {
            format!(
                "{}\t{}",
                clean::clean_text(name.as_deref().unwrap_or_default(), 128),
                clean::clean_text(address, 320)
            )
        })
        .collect::<Vec<_>>()
        .join("\n")
}

/// Parses what [`address_lines`] wrote: (name, address) pairs.
pub fn parse_address_lines(lines: &str) -> Vec<(String, String)> {
    lines
        .lines()
        .filter_map(|line| {
            let (name, address) = line.split_once('\t')?;
            Some((name.to_owned(), address.to_owned()))
        })
        .collect()
}

const WARNING_BITS: [(clean::SenderWarning, u32); 4] = [
    (clean::SenderWarning::NameShowsOtherAddress, 1),
    (clean::SenderWarning::ReplyToElsewhere, 2),
    (clean::SenderWarning::Ambiguous, 4),
    (clean::SenderWarning::LookalikeDomain, 8),
];

/// Sender warnings as stored.
pub fn warning_bits(warnings: &[clean::SenderWarning]) -> u32 {
    WARNING_BITS
        .iter()
        .filter(|(w, _)| warnings.contains(w))
        .map(|(_, bit)| bit)
        .sum()
}

pub fn warnings_from_bits(bits: u32) -> Vec<clean::SenderWarning> {
    WARNING_BITS
        .iter()
        .filter(|(_, bit)| bits & bit != 0)
        .map(|(w, _)| *w)
        .collect()
}
