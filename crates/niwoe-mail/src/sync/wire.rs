//! The one place that sends commands, and the list of those that may go out.
//!
//! Reading: `LIST`, `UID SEARCH` by date or number, `UID FETCH` without marking
//! anything as read. Changing, only in a folder opened for it: a flag of one
//! message, one message to another folder, one message away. Whatever is not
//! on the list is not sent.

use std::time::Duration;

use tokio::io::AsyncWriteExt;

use async_imap::imap_proto::{MailboxDatum, Response, Status};

use super::idle::is_change;
use super::{Conn, Problem, Stop};
use crate::net::imap::Io;
use crate::net::tls::{self, within};
use crate::net::Trouble;

/// Send one command and read up to its answer. Every response before that
/// goes to `each`, which says whether it was one of those expected. `false`:
/// the server said no.
///
/// Not async-imap's own helpers: they end without a word when the
/// connection breaks, and half an answer would look like a whole one.
pub(super) async fn exchange<S: Io>(
    conn: &mut Conn<S>,
    command: &str,
    cap: usize,
    limit: Duration,
    mut each: impl FnMut(&Response<'_>) -> bool,
) -> Result<bool, Stop> {
    if !reads(command) && !(conn.changing && changes(command)) {
        return Ok(false);
    }
    conn.allow(cap);
    let answer = async {
        let sent = conn.session.run_command(command).await;
        let tag = sent.map_err(|e| failed(&e))?;
        loop {
            let response = conn.session.read_response().await;
            let response = response.map_err(|e| io_stop(&e))?.ok_or(LOST)?;
            match response.parsed() {
                Response::Done {
                    tag: done, status, ..
                } if *done == tag => return Ok(*status == Status::Ok),
                other => {
                    if !each(other) && is_change(other) {
                        conn.news = true;
                    }
                }
            }
        }
    };
    within(limit, answer).await.map_err(net_stop)?
}

/// The connection is gone.
pub(super) const LOST: Stop = Stop::Failed(Problem::Net(Trouble::Network));

pub(super) fn net_stop(why: Trouble) -> Stop {
    Stop::Failed(Problem::Net(why))
}

pub(super) fn io_stop(error: &std::io::Error) -> Stop {
    Stop::Failed(io_problem(error))
}

/// async-imap reports what it cannot read as an I/O error with the bytes in
/// its text; only the kind is kept.
fn io_problem(error: &std::io::Error) -> Problem {
    let known = |inner: &(dyn std::error::Error + Send + Sync + 'static)| {
        inner.is::<tls::TooMuch>() || inner.is::<tokio_rustls::rustls::Error>()
    };
    let unreadable = error.kind() == std::io::ErrorKind::Other;
    if unreadable && error.get_ref().is_some_and(|inner| !known(inner)) {
        Problem::Malformed
    } else {
        Problem::Net(tls::trouble(error))
    }
}

pub(super) fn failed(error: &async_imap::error::Error) -> Stop {
    use async_imap::error::Error;
    Stop::Failed(match error {
        Error::Io(io) => io_problem(io),
        Error::ConnectionLost => Problem::Net(Trouble::Network),
        Error::Parse(_) => Problem::Malformed,
        Error::No(_) | Error::Bad(_) => Problem::Refused,
        _ => Problem::Net(Trouble::Answer),
    })
}

/// After a no the connection goes on; after everything else it is over.
pub(super) fn refused_or_stop(error: &async_imap::error::Error) -> Result<(), Stop> {
    match error {
        async_imap::error::Error::No(_) | async_imap::error::Error::Bad(_) => Ok(()),
        other => Err(failed(other)),
    }
}

/// Put one message, as read, into a folder. `false`: the server said no.
/// Not on the lists below, as [`look_for`]; only the sent mail gets it.
pub(super) async fn append<S: Io>(
    conn: &mut Conn<S>,
    folder: &str,
    message: &[u8],
    limit: Duration,
) -> Result<bool, Stop> {
    let Some(folder) = quoted(folder) else {
        return Ok(false);
    };
    conn.allow(super::CAP_SMALL);
    let answer = async {
        let command = format!("APPEND {folder} (\\Seen) {{{}}}", message.len());
        let sent = conn.session.run_command(command).await;
        let tag = sent.map_err(|e| failed(&e))?;
        loop {
            let response = conn.session.read_response().await;
            let response = response.map_err(|e| io_stop(&e))?.ok_or(LOST)?;
            let goes_on = match response.parsed() {
                Response::Done {
                    tag: done, status, ..
                } if *done == tag => return Ok(*status == Status::Ok),
                other => matches!(other, Response::Continue { .. }),
            };
            if goes_on {
                let stream = conn.session.get_mut();
                stream.write_all(message).await.map_err(|e| io_stop(&e))?;
                stream.write_all(b"\r\n").await.map_err(|e| io_stop(&e))?;
                stream.flush().await.map_err(|e| io_stop(&e))?;
            }
        }
    };
    within(limit, answer).await.map_err(net_stop)?
}

/// `UID SEARCH` for messages with all these words. They go out as literals:
/// the server is told their length first, so none of them can be a command.
/// `None`: the server said no.
pub(super) async fn look_for<S: Io>(
    conn: &mut Conn<S>,
    words: &[String],
    limit: Duration,
) -> Result<Option<Vec<u32>>, Stop> {
    let Some((first, rest)) = words.split_first() else {
        return Ok(None);
    };
    conn.allow(super::CAP_BATCH);
    let answer = async {
        let set = match words.iter().all(|w| w.is_ascii()) {
            true => "",
            false => "CHARSET UTF-8 ",
        };
        let command = format!("UID SEARCH {set}TEXT {{{}}}", first.len());
        let sent = conn.session.run_command(command).await;
        let tag = sent.map_err(|e| failed(&e))?;
        let (mut word, mut rest) = (first, rest.iter());
        let mut uids = Vec::new();
        loop {
            let response = conn.session.read_response().await;
            let response = response.map_err(|e| io_stop(&e))?.ok_or(LOST)?;
            let goes_on = match response.parsed() {
                Response::Done {
                    tag: done, status, ..
                } if *done == tag => return Ok((*status == Status::Ok).then_some(uids)),
                other => {
                    uids.extend_from_slice(found(other).unwrap_or_default());
                    if is_change(other) {
                        conn.news = true;
                    }
                    matches!(other, Response::Continue { .. })
                }
            };
            if goes_on {
                let next = rest.next();
                let then = next.map_or(String::new(), |w| format!(" TEXT {{{}}}", w.len()));
                let part = format!("{word}{then}\r\n");
                word = next.unwrap_or(word);
                let stream = conn.session.get_mut();
                let sent = stream.write_all(part.as_bytes()).await;
                sent.map_err(|e| io_stop(&e))?;
                stream.flush().await.map_err(|e| io_stop(&e))?;
            }
        }
    };
    within(limit, answer).await.map_err(net_stop)?
}

/// What a search found, if that is what came.
pub(super) fn found<'a>(response: &'a Response<'_>) -> Option<&'a [u32]> {
    match response {
        Response::MailboxData(MailboxDatum::Search(found)) => Some(found),
        _ => None,
    }
}

/// The name of a folder for a command.
pub(super) fn quoted(path: &str) -> Option<String> {
    let plain = !path.is_empty() && !path.chars().any(char::is_control);
    plain.then(|| format!("\"{}\"", path.replace('\\', "\\\\").replace('"', "\\\"")))
}

/// Whether a line is one of those that change a single message.
fn changes(command: &str) -> bool {
    if command.contains(['\r', '\n', '\0']) {
        return false;
    }
    if command == "EXPUNGE" || command == "UID SEARCH DELETED" {
        return true;
    }
    let one = |uid: &str| {
        !uid.starts_with('0') && !uid.is_empty() && uid.bytes().all(|b| b.is_ascii_digit())
    };
    let mut words = command.splitn(4, ' ');
    let (Some("UID"), Some(verb), Some(uid)) = (words.next(), words.next(), words.next()) else {
        return false;
    };
    one(uid)
        && match (verb, words.next()) {
            ("EXPUNGE", None) => true,
            ("STORE", Some(flag)) => matches!(
                flag,
                "+FLAGS.SILENT (\\Seen)"
                    | "-FLAGS.SILENT (\\Seen)"
                    | "+FLAGS.SILENT (\\Flagged)"
                    | "-FLAGS.SILENT (\\Flagged)"
                    | "+FLAGS.SILENT (\\Deleted)"
                    | "-FLAGS.SILENT (\\Deleted)"
            ),
            ("MOVE" | "COPY", Some(folder)) => is_quoted(folder),
            _ => false,
        }
}

/// One quoted string and nothing after it.
fn is_quoted(text: &str) -> bool {
    let inner = text.strip_prefix('"').and_then(|t| t.strip_suffix('"'));
    let Some(inner) = inner.filter(|i| !i.is_empty()) else {
        return false;
    };
    let mut chars = inner.chars();
    while let Some(c) = chars.next() {
        let escaped = c == '\\' && matches!(chars.next(), Some('\\' | '"'));
        if matches!(c, '"' | '\\') && !escaped {
            return false;
        }
    }
    true
}

/// Whether a line is one of those that only read.
fn reads(command: &str) -> bool {
    if command.contains(['\r', '\n', '\0']) {
        return false;
    }
    if command == "LIST \"\" \"*\"" {
        return true;
    }
    if let Some(query) = command.strip_prefix("UID SEARCH ") {
        return search(query);
    }
    // `BODY[` alone would mark the message as read.
    let fetch = command.strip_prefix("UID FETCH ");
    let fetch = fetch.and_then(|rest| rest.split_once(' '));
    fetch.is_some_and(|(set, what)| {
        let number = |c: char| c.is_ascii_digit() || matches!(c, ',' | ':' | '*');
        !set.is_empty()
            && set.chars().all(number)
            && what.starts_with("(UID ")
            && !what.contains("BODY[")
            && !what.contains("RFC822)")
            && !what.contains("RFC822 ")
            && !what.contains("RFC822.TEXT")
    })
}

fn search(query: &str) -> bool {
    let number = |n: &str| n.parse::<u32>().is_ok_and(|n| n > 0) && !n.starts_with('+');
    if let Some(set) = query.strip_prefix("UID ") {
        let set = set.strip_suffix(" UNSEEN").unwrap_or(set);
        return match set.split_once(':') {
            Some((from, to)) => number(from) && (to == "*" || number(to)),
            None => number(set),
        };
    }
    if let Some(id) = query.strip_prefix("HEADER Message-ID <") {
        let id = id.strip_suffix('>').unwrap_or_default();
        let plain = |b: u8| b.is_ascii_alphanumeric() || b"-.@".contains(&b);
        return !id.is_empty() && id.bytes().all(plain);
    }
    let date = |d: &str| d.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-');
    query == "ALL" || query.strip_prefix("SINCE ").is_some_and(date)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_reading_goes_out() {
        let heads = format!(
            "UID FETCH 3:7,9 (UID FLAGS INTERNALDATE RFC822.SIZE BODYSTRUCTURE {})",
            crate::sync::HEADER_FIELDS
        );
        for good in [
            "LIST \"\" \"*\"",
            "UID SEARCH ALL",
            "UID SEARCH SINCE 7-Sep-2026",
            "UID SEARCH UID 5:*",
            "UID SEARCH HEADER Message-ID <0a1b@probe-1.example>",
            "UID SEARCH UID 1:4",
            "UID SEARCH UID 1:4 UNSEEN",
            "UID FETCH 4:* (UID FLAGS) (CHANGEDSINCE 12)",
            "UID FETCH 4 (UID BODY.PEEK[])",
            &heads,
        ] {
            assert!(reads(good) && !changes(good), "{good}");
        }
        for bad in [
            "EXPUNGE",
            "CLOSE",
            "SELECT \"INBOX\"",
            "DELETE \"INBOX\"",
            "UID STORE 1 +FLAGS (\\Deleted)",
            "UID MOVE 1 \"Trash\"",
            "UID FETCH 1 (UID BODY[])",
            "UID FETCH 1 (UID RFC822)",
            "UID FETCH a (UID FLAGS)",
            "UID SEARCH TEXT \"x\"",
            "UID SEARCH UID 0:*",
            "UID SEARCH HEADER Message-ID <a@b> DELETED <c>",
            "UID SEARCH HEADER Subject <a@b>",
            "APPEND \"INBOX\" (\\Seen) {3}",
            "UID SEARCH ALL\r\nx EXPUNGE",
        ] {
            assert!(!reads(bad), "{bad}");
        }
    }

    #[test]
    fn only_one_message_is_changed_and_only_these_ways() {
        let odd = quoted("Büro \"alt\" \\ 2").unwrap();
        for good in [
            "UID STORE 7 +FLAGS.SILENT (\\Seen)",
            "UID STORE 7 -FLAGS.SILENT (\\Flagged)",
            "UID MOVE 7 \"Trash\"",
            &format!("UID COPY 12 {odd}"),
            "UID EXPUNGE 7",
            "EXPUNGE",
        ] {
            assert!(changes(good) && !reads(good), "{good}");
        }
        for bad in [
            "UID STORE 1:* +FLAGS.SILENT (\\Deleted)",
            "UID STORE 1,2 +FLAGS.SILENT (\\Deleted)",
            "UID STORE 0 +FLAGS.SILENT (\\Seen)",
            "UID STORE 7 FLAGS (\\Seen)",
            "UID STORE 7 +FLAGS.SILENT (\\Seen \\Deleted)",
            "UID MOVE 7 Trash",
            "UID MOVE 7 \"a\" \"b\"",
            "UID MOVE 7 \"a\\\"",
            "UID MOVE 7 \"\"",
            "UID MOVE * \"Trash\"",
            "UID EXPUNGE 1:9",
            "UID EXPUNGE",
            "EXPUNGE 1",
            "DELETE \"INBOX\"",
            "RENAME \"a\" \"b\"",
            "UID MOVE 7 \"a\r\nx EXPUNGE\"",
        ] {
            assert!(!changes(bad), "{bad}");
        }
        assert_eq!(quoted("a\r\nb"), None);
    }
}
