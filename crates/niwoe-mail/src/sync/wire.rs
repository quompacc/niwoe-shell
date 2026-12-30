//! The one place that sends commands, and the list of those that may go out.
//!
//! So far only reading: `LIST`, `EXAMINE`, `UID SEARCH` by date or number,
//! `UID FETCH` without marking anything as read. Whatever is not on the list
//! is not sent.

use std::time::Duration;

use async_imap::imap_proto::{Response, Status};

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
    if !allowed(command) {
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

/// Whether a line may go out.
fn allowed(command: &str) -> bool {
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
        return match set.split_once(':') {
            Some((from, to)) => number(from) && (to == "*" || number(to)),
            None => number(set),
        };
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
            "UID SEARCH UID 1:4",
            "UID FETCH 4:* (UID FLAGS) (CHANGEDSINCE 12)",
            "UID FETCH 4 (UID BODY.PEEK[])",
            &heads,
        ] {
            assert!(allowed(good), "{good}");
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
            "UID SEARCH ALL\r\nx EXPUNGE",
        ] {
            assert!(!allowed(bad), "{bad}");
        }
    }
}
