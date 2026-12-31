//! Which server takes a domain's mail (MX), and which it names for programs
//! like this one (SRV, RFC 6186 and 8314). The answers come from outside
//! and unsigned: what they name is shown before a password goes there.

use crate::cal;
use niwoe_sys::resolve::query;

use crate::address::{host, Address};
use crate::server::{Kind, Login, Security, Server, Setup};

const MX: u16 = 15;
const SRV: u16 = 33;

/// The servers that take the mail of `domain`, the preferred first.
pub fn mail_exchangers(domain: &str) -> Vec<String> {
    query(&format!("{domain}."), MX).map_or(Vec::new(), |answer| {
        let mut all: Vec<_> = records(&answer, MX)
            .filter_map(|at| Some((number(&answer, at)?, name(&answer, at + 2)?.0)))
            .collect();
        all.sort();
        all.into_iter().map(|(_, host)| host).collect()
    })
}

/// The servers the domain names itself.
pub fn named(address: &Address) -> Option<Setup> {
    let find = |kind, ways: [(&str, Security); 2]| {
        ways.into_iter().find_map(|(service, security)| {
            let place = format!("{service}._tcp.{}.", address.domain);
            let (host, port) = service_at(&query(&place, SRV)?)?;
            let port = port.to_string();
            Server::by_hand(kind, (&host, &port, ""), security, address).ok()
        })
    };
    let (tls, start) = (Security::Tls, Security::StartTls);
    Some(Setup {
        name: address.domain.clone(),
        login: Login::Password,
        imap: find(Kind::Imap, [("_imaps", tls), ("_imap", start)])?,
        smtp: find(Kind::Smtp, [("_submissions", tls), ("_submission", start)])?,
    })
}

/// The calendar or contacts server a domain names (RFC 6764).
pub fn calendar_server(domain: &str, kind: cal::Kind) -> Option<(String, u16)> {
    let service = match kind {
        cal::Kind::Dates => "_caldavs",
        cal::Kind::People => "_carddavs",
    };
    service_at(&query(&format!("{service}._tcp.{domain}."), SRV)?)
}

/// Host and port of the preferred SRV record.
fn service_at(answer: &[u8]) -> Option<(String, u16)> {
    let one = |at| {
        let (priority, weight) = (number(answer, at)?, number(answer, at + 2)?);
        let port = number(answer, at + 4)?;
        // A bare dot says there is no such service.
        let host = name(answer, at + 6)?.0;
        Some((priority, u16::MAX - weight, host, port))
    };
    let best = records(answer, SRV).filter_map(one).min()?;
    Some((best.2, best.3))
}

/// Where the data of every record of `kind` starts.
fn records(answer: &[u8], kind: u16) -> impl Iterator<Item = usize> + '_ {
    let questions = number(answer, 4).unwrap_or(0);
    let mut left = number(answer, 6).unwrap_or(0);
    let mut at = Some(12);
    for _ in 0..questions {
        at = at.and_then(|at| Some(after_name(answer, at)? + 4));
    }
    std::iter::from_fn(move || loop {
        left = left.checked_sub(1)?;
        let head = after_name(answer, at?)?;
        let data = head + 10;
        let length = usize::from(number(answer, head + 8)?);
        at = Some(data + length).filter(|end| *end <= answer.len());
        at?;
        if number(answer, head)? == kind {
            return Some(data);
        }
    })
}

fn number(answer: &[u8], at: usize) -> Option<u16> {
    let two = answer.get(at..at + 2)?;
    Some(u16::from_be_bytes([two[0], two[1]]))
}

fn after_name(answer: &[u8], mut at: usize) -> Option<usize> {
    loop {
        match *answer.get(at)? {
            0 => return Some(at + 1),
            n if n & 0xc0 == 0xc0 => return Some(at + 2),
            n if n & 0xc0 == 0 => at += 1 + usize::from(n),
            _ => return None,
        }
    }
}

/// The name at `at`, if it is one of a server, and where it ends.
fn name(answer: &[u8], mut at: usize) -> Option<(String, usize)> {
    let end = after_name(answer, at)?;
    let mut text = String::new();
    // A pointer can lead in a circle.
    for _ in 0..128 {
        let n = *answer.get(at)?;
        match n {
            0 => {
                let text = text.to_lowercase();
                return host(&text).then_some((text, end));
            }
            n if n & 0xc0 == 0xc0 => at = usize::from(number(answer, at)? & 0x3fff),
            n => {
                let label = answer.get(at + 1..at + 1 + usize::from(n))?;
                if !text.is_empty() {
                    text.push('.');
                }
                text.push_str(std::str::from_utf8(label).ok()?);
                at += 1 + usize::from(n);
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wire(name: &str) -> Vec<u8> {
        let mut out = Vec::new();
        for label in name.split('.').filter(|l| !l.is_empty()) {
            out.push(label.len() as u8);
            out.extend(label.as_bytes());
        }
        out.push(0);
        out
    }

    /// An answer whose records name the question by a pointer.
    fn answer(kind: u16, records: &[Vec<u8>]) -> Vec<u8> {
        let mut out = vec![0, 1, 0x81, 0x80, 0, 1, 0, records.len() as u8, 0, 0, 0, 0];
        out.extend(wire("verein.example"));
        out.extend([0, kind as u8, 0, 1]);
        for data in records {
            out.extend([0xc0, 12, 0, kind as u8, 0, 1, 0, 0, 0, 60]);
            out.extend((data.len() as u16).to_be_bytes());
            out.extend(data);
        }
        out
    }

    fn srv(priority: u8, port: u16, host: &str) -> Vec<u8> {
        let mut out = vec![0, priority, 0, 1];
        out.extend(port.to_be_bytes());
        out.extend(wire(host));
        out
    }

    #[test]
    fn the_preferred_service_is_taken() {
        let many = [srv(20, 1, "b.example"), srv(10, 993, "Mail.Verein.example")];
        let found = service_at(&answer(SRV, &many));
        assert_eq!(found, Some(("mail.verein.example".into(), 993)));
        assert_eq!(service_at(&answer(SRV, &[srv(0, 0, "")])), None);
        assert_eq!(service_at(&answer(MX, &many)), None);
    }

    #[test]
    fn a_name_may_go_on_elsewhere_in_the_answer() {
        // "mx" and then the name of the question.
        let bytes = answer(MX, &[vec![0, 10, 2, b'm', b'x', 0xc0, 12]]);
        let at = records(&bytes, MX).next().unwrap();
        assert_eq!(name(&bytes, at + 2).unwrap().0, "mx.verein.example");
    }

    #[test]
    fn a_crooked_answer_is_no_answer() {
        let good = answer(SRV, &[srv(10, 993, "mail.verein.example")]);
        for length in 0..good.len() {
            assert_eq!(service_at(&good[..length]), None, "{length}");
        }
        let mut circle = answer(MX, &[vec![0, 10, 0xc0, 0]]);
        let at = records(&circle, MX).next().unwrap() + 2;
        circle[at + 1] = at as u8;
        assert_eq!(name(&circle, at), None);
    }
}
