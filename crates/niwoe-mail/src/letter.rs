//! Writing mail: what is typed, how a reply begins, and the message as it
//! goes out.
//!
//! The message says nothing about the program, the computer or the time
//! zone. Who gets a blind copy stands on the envelope only. Every head is
//! made by lettre from a value that was checked here.

use std::time::{Duration, UNIX_EPOCH};

use lettre::message::header::ContentType;
use lettre::message::{Attachment, Mailbox, MultiPart, SinglePart};
use lettre::Message;
use niwoe_i18n::t;
use niwoe_scene::format;

use crate::address::Address;
use crate::clean::{clean_lines, clean_text};

/// The largest message that goes out, as it is sent; providers take no more.
pub const MOST: usize = 25 << 20;
const MOST_PEOPLE: usize = 100;
const MOST_FILES: usize = 20;
const MOST_NAME: usize = 128;
const MOST_SUBJECT: usize = 500;
/// The first and the newest mails a reply says it belongs to.
const MOST_IDS: usize = 20;
/// The most of a link's text that goes into a mail.
const MOST_FROM_LINK: usize = 10_000;

/// A mail that is being written, or did not go out yet: the fields as they
/// were typed.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Letter {
    pub id: i64,
    pub account: u32,
    pub to: String,
    pub cc: String,
    pub bcc: String,
    pub subject: String,
    pub text: String,
    /// The mail it answers, and those before that; without brackets.
    pub answers: Vec<String>,
    pub files: Vec<Attached>,
}

/// A file that goes along; its content is in the database.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Attached {
    pub id: i64,
    pub name: String,
    pub size: u64,
}

pub struct File {
    pub name: String,
    pub kind: String,
    pub data: Vec<u8>,
}

/// Why a letter cannot go out as it is.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Flaw {
    Nobody,
    /// This is no address.
    Address(String),
    TooMany,
    TooLarge,
    /// It could not be put together.
    Odd,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Person {
    pub name: String,
    pub address: String,
}

/// The finished message and its envelope.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    pub raw: Vec<u8>,
    /// In brackets.
    pub message_id: String,
    pub from: String,
    pub to: Vec<String>,
}

/// The address as it goes over the wire: ASCII, foreign letters in the
/// domain coded.
fn wire(address: &str) -> Option<lettre::Address> {
    let address = Address::parse(address)?;
    let domain = idna::domain_to_ascii(&address.domain).ok()?;
    if !address.name.is_ascii() {
        return None;
    }
    lettre::Address::new(address.name, domain).ok()
}

/// The people in a field: `Name <address>` or only the address, a comma or
/// a semicolon between them.
pub fn people(field: &str) -> Result<Vec<Person>, Flaw> {
    let mut parts = vec![String::new()];
    let (mut quoted, mut inside) = (false, false);
    for c in field.chars() {
        match c {
            '"' => quoted = !quoted,
            '<' if !quoted => inside = true,
            '>' if !quoted => inside = false,
            ',' | ';' | '\n' if !quoted && !inside => {
                parts.push(String::new());
                continue;
            }
            _ => {}
        }
        if let Some(part) = parts.last_mut() {
            part.push(c);
        }
    }
    let parts = parts.iter().map(|p| p.trim()).filter(|p| !p.is_empty());
    parts.map(person).collect()
}

fn person(part: &str) -> Result<Person, Flaw> {
    let wrong = || Flaw::Address(clean_text(part, 80));
    let (name, address) = match part.strip_suffix('>').and_then(|p| p.rsplit_once('<')) {
        Some((name, address)) => (name.trim().trim_matches('"'), address),
        None => ("", part),
    };
    wire(address).ok_or_else(wrong)?;
    Ok(Person {
        name: clean_text(name, MOST_NAME),
        address: Address::parse(address).ok_or_else(wrong)?.whole(),
    })
}

/// As it is typed into a field.
pub fn written(name: &str, address: &str) -> String {
    let name = clean_text(name, MOST_NAME).replace('"', "");
    match name.trim() {
        "" => address.to_owned(),
        name if name.contains([',', ';', '<', '>', '@']) => format!("\"{name}\" <{address}>"),
        name => format!("{name} <{address}>"),
    }
}

fn mailbox(person: &Person) -> Result<Mailbox, Flaw> {
    let address = wire(&person.address);
    let address = address.ok_or_else(|| Flaw::Address(person.address.clone()))?;
    let name = (!person.name.is_empty()).then(|| person.name.clone());
    Ok(Mailbox::new(name, address))
}

fn is_id(id: &str) -> bool {
    let plain = |b: u8| b.is_ascii_graphic() && !b"<>\"\\".contains(&b);
    (1..=250).contains(&id.len()) && id.bytes().all(plain)
}

/// The people of all three fields, if it can go out to them.
fn receivers_of(letter: &Letter) -> Result<[Vec<Person>; 3], Flaw> {
    let fields = [
        people(&letter.to)?,
        people(&letter.cc)?,
        people(&letter.bcc)?,
    ];
    match fields.iter().map(Vec::len).sum() {
        0 => Err(Flaw::Nobody),
        n if n > MOST_PEOPLE => Err(Flaw::TooMany),
        _ => Ok(fields),
    }
}

/// What can be seen of its flaws before it is put together.
pub fn check(letter: &Letter) -> Result<(), Flaw> {
    receivers_of(letter)?;
    match letter.files.len() > MOST_FILES {
        true => Err(Flaw::TooMany),
        false => Ok(()),
    }
}

/// The message. `token`: 32 random digits for its name; `now` in seconds.
pub fn build(
    letter: &Letter,
    from: &Person,
    files: Vec<File>,
    token: &str,
    now: i64,
) -> Result<Built, Flaw> {
    let fields = receivers_of(letter)?;
    if files.len() > MOST_FILES {
        return Err(Flaw::TooMany);
    }
    // In lines of base64 a file takes a third more.
    let size: usize = files.iter().map(|f| f.data.len().div_ceil(57) * 78).sum();
    if size + letter.text.len() > MOST {
        return Err(Flaw::TooLarge);
    }
    let from = mailbox(from)?;
    let message_id = format!("<{token}@{}>", from.email.domain());
    let mut builder = Message::builder()
        .from(from.clone())
        .subject(clean_text(&letter.subject, MOST_SUBJECT))
        .message_id(Some(message_id.clone()))
        .date(UNIX_EPOCH + Duration::from_secs(now.max(0) as u64));
    let mut to: Vec<lettre::Address> = Vec::new();
    for (i, field) in fields.iter().enumerate() {
        for person in field {
            let one = mailbox(person)?;
            if !to.contains(&one.email) {
                to.push(one.email.clone());
            }
            builder = match i {
                0 => builder.to(one),
                1 => builder.cc(one),
                _ => builder,
            };
        }
    }
    let ids = letter.answers.iter().filter(|id| is_id(id));
    let ids: Vec<String> = ids.map(|id| format!("<{id}>")).collect();
    if let Some(last) = ids.last() {
        builder = builder.in_reply_to(last.clone()).references(ids.join(" "));
    }
    let envelope = lettre::address::Envelope::new(Some(from.email.clone()), to.clone());
    let builder = builder.envelope(envelope.map_err(|_| Flaw::Nobody)?);
    let text = SinglePart::plain(clean_lines(&letter.text, usize::MAX));
    let message = if files.is_empty() {
        builder.singlepart(text)
    } else {
        let mut parts = MultiPart::mixed().singlepart(text);
        for file in files {
            let kind = ContentType::parse(&file.kind);
            let kind = kind.or_else(|_| ContentType::parse("application/octet-stream"));
            let kind = kind.map_err(|_| Flaw::Odd)?;
            parts = parts.singlepart(Attachment::new(file_name(&file.name)).body(file.data, kind));
        }
        builder.multipart(parts)
    };
    let raw = message.map_err(|_| Flaw::Odd)?.formatted();
    if raw.len() > MOST {
        return Err(Flaw::TooLarge);
    }
    // Any server takes ASCII, and with whole line ends only nothing can end
    // the message early.
    if !raw.is_ascii() || !whole_lines(&raw) {
        return Err(Flaw::Odd);
    }
    Ok(Built {
        raw,
        message_id,
        from: from.email.to_string(),
        to: to.iter().map(ToString::to_string).collect(),
    })
}

fn whole_lines(raw: &[u8]) -> bool {
    raw.iter().enumerate().all(|(i, b)| match b {
        b'\r' => raw.get(i + 1) == Some(&b'\n'),
        b'\n' => i > 0 && raw[i - 1] == b'\r',
        _ => true,
    })
}

/// The name of a file for others: no way to a folder, nothing hidden.
pub fn file_name(name: &str) -> String {
    let last = name.rsplit(['/', '\\']).next().unwrap_or_default();
    match clean_text(last, 200).trim_matches([' ', '.']) {
        "" => t!("Attachment").to_owned(),
        name => short(name),
    }
}

/// No longer than a file system takes, and with its ending: that says what
/// it is.
fn short(name: &str) -> String {
    const MOST: usize = 200;
    if name.len() <= MOST {
        return name.to_owned();
    }
    let end = name.rfind('.').filter(|i| name.len() - i <= 20);
    let end = end.map_or("", |i| &name[i..]);
    let mut stem = MOST - end.len();
    while !name.is_char_boundary(stem) {
        stem -= 1;
    }
    format!("{}{end}", &name[..stem])
}

// ---- answering ----

/// What an answer needs to know of the mail.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Original {
    /// Names and addresses.
    pub from: (String, String),
    pub reply_to: Vec<(String, String)>,
    pub to: Vec<(String, String)>,
    pub cc: Vec<(String, String)>,
    pub subject: String,
    pub date: i64,
    pub text: String,
    /// Its own, and those of the mails before it, as stored.
    pub message_id: Option<String>,
    pub references: Option<String>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Answer {
    Reply,
    ReplyAll,
    Forward,
}

/// The letter an answer begins with. `own`: the user's addresses, who does
/// not write to himself.
pub fn answer(original: &Original, how: Answer, own: &[String]) -> Letter {
    let mut letter = Letter {
        subject: subject(&original.subject, how),
        ..Letter::default()
    };
    if how == Answer::Forward {
        letter.text = forwarded(original);
        return letter;
    }
    (letter.to, letter.cc) = receivers(original, own, how == Answer::ReplyAll);
    letter.text = quoted(original);
    letter.answers = chain(original);
    letter
}

fn subject(subject: &str, how: Answer) -> String {
    let mut rest = subject.trim();
    let begins = |rest: &str, word: &str| {
        let head = rest.get(..word.len());
        head.is_some_and(|h| h.eq_ignore_ascii_case(word))
    };
    let words = ["re:", "aw:", "fwd:", "wg:", "fw:"];
    while let Some(word) = words.iter().find(|w| begins(rest, w)) {
        rest = rest[word.len()..].trim_start();
    }
    let word = if how == Answer::Forward { "Fwd" } else { "Re" };
    format!("{word}: {rest}")
}

/// Who a reply goes to: where the sender wants it; the answer to an own
/// mail goes to those who got it.
fn receivers(original: &Original, own: &[String], all: bool) -> (String, String) {
    let is_own = |p: &(String, String)| own.iter().any(|o| o.eq_ignore_ascii_case(&p.1));
    let mut first = match original.reply_to.is_empty() {
        true => vec![original.from.clone()],
        false => original.reply_to.clone(),
    };
    let to_own = first.iter().all(is_own);
    if to_own {
        first.clone_from(&original.to);
    } else if all {
        first.extend(original.to.iter().cloned());
    }
    let mut seen: Vec<String> = Vec::new();
    let mut pick = |list: &[(String, String)]| {
        let mut out = Vec::new();
        for one in list {
            let known = one.1.to_lowercase();
            if !is_own(one) && wire(&one.1).is_some() && !seen.contains(&known) {
                out.push(written(&one.0, &one.1));
                seen.push(known);
            }
        }
        out.join(", ")
    };
    let to = pick(&first);
    let cc = if all {
        pick(&original.cc)
    } else {
        String::new()
    };
    (to, cc)
}

fn chain(original: &Original) -> Vec<String> {
    let all = original.references.as_deref().unwrap_or_default();
    let own = original.message_id.as_deref().unwrap_or_default();
    let ids = all.split_whitespace().chain([own]);
    let mut out: Vec<String> = Vec::new();
    for id in ids.map(|id| id.trim_matches(['<', '>'])) {
        if is_id(id) {
            out.retain(|known| known != id);
            out.push(id.to_owned());
        }
    }
    if out.len() > MOST_IDS {
        out.drain(1..=out.len() - MOST_IDS);
    }
    out
}

fn when(date: i64) -> String {
    let Some(at) = format::local(date) else {
        return String::new();
    };
    let clock = niwoe_sys::local_time::clock(at.hour, at.minute);
    format!("{}, {clock}", niwoe_i18n::date(at.year, at.month, at.day))
}

fn quoted(original: &Original) -> String {
    let who = written(&original.from.0, &original.from.1);
    let mut out = String::from("\n\n");
    out += &t!(
        "On {when} {who} wrote:",
        when = when(original.date),
        who = who
    );
    for line in original.text.trim_end().lines() {
        out += if line.is_empty() || line.starts_with('>') {
            "\n>"
        } else {
            "\n> "
        };
        out += line;
    }
    out.push('\n');
    out
}

fn forwarded(original: &Original) -> String {
    let list = |all: &[(String, String)]| {
        let all: Vec<String> = all.iter().map(|(n, a)| written(n, a)).collect();
        all.join(", ")
    };
    let mut out = format!("\n\n---- {} ----\n", t!("Forwarded mail"));
    let heads = [
        (
            t!("From##mail"),
            written(&original.from.0, &original.from.1),
        ),
        (t!("To##mail"), list(&original.to)),
        (t!("Copy##mail"), list(&original.cc)),
        (t!("Date"), when(original.date)),
        (t!("Subject"), original.subject.clone()),
    ];
    for (head, value) in heads.iter().filter(|(_, v)| !v.is_empty()) {
        out += &format!("{head}: {value}\n");
    }
    out + "\n" + original.text.trim_end() + "\n"
}

/// What a `mailto:` link begins. It may fill in the fields, nothing else;
/// whether it goes out is up to the user.
pub fn from_link(link: &str) -> Option<Letter> {
    let link = url::Url::parse(link)
        .ok()
        .filter(|u| u.scheme() == "mailto")?;
    let mut letter = Letter::default();
    let add = |field: &mut String, value: &str| {
        for one in people(value).unwrap_or_default().iter().take(MOST_FILES) {
            if !field.is_empty() {
                field.push_str(", ");
            }
            field.push_str(&one.address);
        }
    };
    add(&mut letter.to, &crate::clean::percent_decode(link.path()));
    // Not `query_pairs`: a plus is a plus here.
    for pair in link.query().unwrap_or_default().split('&') {
        let (key, value) = pair.split_once('=').unwrap_or((pair, ""));
        let value = crate::clean::percent_decode(value);
        match key.to_ascii_lowercase().as_str() {
            "to" => add(&mut letter.to, &value),
            "cc" => add(&mut letter.cc, &value),
            "subject" => letter.subject = clean_text(&value, MOST_SUBJECT),
            "body" => letter.text = clean_lines(&value, MOST_FROM_LINK),
            _ => {}
        }
    }
    Some(letter)
}

#[cfg(test)]
#[path = "letter_tests.rs"]
mod tests;
