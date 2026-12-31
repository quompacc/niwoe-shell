//! `niwoe-pinentry`: this program under another name, started by gpg-agent
//! whenever it needs a password (`/etc/pinentry/preexec`). gpg-agent speaks
//! Assuan over the standard streams: it sets the texts line by line, then
//! asks with GETPIN or CONFIRM.

use std::io::{self, BufRead, Read, Write};

use niwoe_i18n::t;
use smithay_client_toolkit::reexports::calloop::channel::{channel, Channel};
use tokio::sync::oneshot;
use zeroize::Zeroizing;

use crate::ask::{paragraphs, Answer, Kind, Question};
use crate::dbus::DbusEvent;
use crate::details::sanitize;

/// The codes of libgpg-error with pinentry as their source.
const CANCELLED: &str = "ERR 83886179 Operation cancelled <Pinentry>";
const NOT_CONFIRMED: &str = "ERR 83886194 Not confirmed <Pinentry>";
const UNKNOWN: &str = "ERR 83886355 Unknown IPC command <Pinentry>";
/// No line of the protocol is longer; a longer one ends the talk.
const LINE: u64 = 4096;

/// Where no dialog can be shown: whatever pinentry would take without us.
pub fn give_way() -> ! {
    use std::os::unix::process::CommandExt;
    let error = std::process::Command::new("/usr/bin/pinentry")
        .args(std::env::args_os().skip(1))
        .env("NIWOE_NO_PINENTRY", "1")
        .exec();
    eprintln!("niwoe-pinentry: {error}");
    std::process::exit(1);
}

/// Talks with gpg-agent on a thread and ends the program with it.
pub fn listen() -> Channel<DbusEvent> {
    let (tx, rx) = channel();
    std::thread::spawn(move || {
        let ask = |make: &dyn Fn(oneshot::Sender<Answer>) -> Question| {
            let (reply, answer) = oneshot::channel();
            let _ = tx.send(DbusEvent::Ask(make(reply)));
            answer.blocking_recv().unwrap_or(Answer::No)
        };
        let done = serve(io::stdin().lock(), io::stdout().lock(), ask);
        std::process::exit(i32::from(done.is_err()));
    });
    rx
}

#[derive(Default)]
struct Texts {
    title: String,
    description: String,
    prompt: String,
    error: String,
    new: bool,
}

impl Texts {
    fn question(&self, kind: Kind, reply: oneshot::Sender<Answer>) -> Question {
        let title = match (self.title.is_empty(), kind) {
            (false, _) => sanitize(&self.title),
            (true, Kind::Password) => t!("Unlock a key").to_owned(),
            (true, Kind::New) => t!("New password for a key").to_owned(),
            (true, Kind::Confirm) => t!("Please confirm").to_owned(),
        };
        let prompt = self.prompt.trim().trim_end_matches(':');
        let subline = match prompt.is_empty() || kind != Kind::Password {
            true => "GnuPG".to_owned(),
            false => format!("GnuPG · {}", sanitize(prompt)),
        };
        Question {
            id: "pinentry".to_owned(),
            kind,
            title,
            paragraphs: paragraphs(&self.description),
            subline,
            wrong: sanitize(self.error.trim()),
            reply,
        }
    }
}

fn serve(
    mut input: impl BufRead,
    mut out: impl Write,
    ask: impl Fn(&dyn Fn(oneshot::Sender<Answer>) -> Question) -> Answer,
) -> io::Result<()> {
    let mut texts = Texts::default();
    let mut say = |line: &str| {
        out.write_all(line.as_bytes())?;
        out.write_all(b"\n")?;
        out.flush()
    };
    say("OK Pleased to meet you")?;
    loop {
        let mut line = Vec::new();
        if input.by_ref().take(LINE).read_until(b'\n', &mut line)? == 0 {
            return Ok(());
        }
        if line.pop() != Some(b'\n') {
            return Err(io::ErrorKind::InvalidData.into());
        }
        let line = String::from_utf8_lossy(&line);
        let (command, rest) = line.split_once(' ').unwrap_or((&line, ""));
        match command.to_ascii_uppercase().as_str() {
            "SETDESC" => texts.description = decode(rest),
            "SETPROMPT" => texts.prompt = decode(rest),
            "SETTITLE" => texts.title = decode(rest),
            "SETERROR" => texts.error = decode(rest),
            "SETREPEAT" => texts.new = true,
            "RESET" => texts = Texts::default(),
            "GETINFO" => match rest.trim() {
                "pid" => say(&format!("D {}", std::process::id()))?,
                "version" => say(concat!("D ", env!("CARGO_PKG_VERSION")))?,
                "flavor" => say("D niwoe")?,
                "ttyinfo" => say("D - - -")?,
                _ => {
                    say(UNKNOWN)?;
                    continue;
                }
            },
            "GETPIN" => {
                let kind = if texts.new { Kind::New } else { Kind::Password };
                let answer = ask(&|reply| texts.question(kind, reply));
                (texts.error, texts.new) = (String::new(), false);
                let Answer::Yes(password) = answer else {
                    say(CANCELLED)?;
                    continue;
                };
                if kind == Kind::New {
                    say("S PIN_REPEATED")?;
                }
                say(&encode(&password))?;
            }
            "CONFIRM" | "MESSAGE" => {
                let answer = ask(&|reply| texts.question(Kind::Confirm, reply));
                texts.error.clear();
                // A message has only one way out.
                let one = command.eq_ignore_ascii_case("MESSAGE") || rest.contains("--one-button");
                if matches!(answer, Answer::No) && !one {
                    say(NOT_CONFIRMED)?;
                    continue;
                }
            }
            "BYE" => {
                say("OK closing connection")?;
                return Ok(());
            }
            // Buttons, quality bars, timeouts: nothing this dialog has.
            name if name.starts_with("SET") => {}
            "OPTION" | "NOP" | "CLEARPASSPHRASE" => {}
            _ => {
                say(UNKNOWN)?;
                continue;
            }
        }
        say("OK")?;
    }
}

/// `%0A` and the like as the bytes they stand for.
fn decode(text: &str) -> String {
    let mut out = Vec::with_capacity(text.len());
    let mut rest = text.as_bytes();
    while let Some((&first, after)) = rest.split_first() {
        let hex = |b: u8| (b as char).to_digit(16);
        match after {
            [a, b, after @ ..] if first == b'%' => {
                if let (Some(a), Some(b)) = (hex(*a), hex(*b)) {
                    out.push((a * 16 + b) as u8);
                    rest = after;
                    continue;
                }
                out.push(first);
            }
            _ => out.push(first),
        }
        rest = after;
    }
    String::from_utf8_lossy(&out).into_owned()
}

/// The password as a data line. Room for the longest is there from the
/// start: growing would leave a copy behind.
fn encode(password: &str) -> Zeroizing<String> {
    let mut line = Zeroizing::new(String::with_capacity(2 + 3 * password.len()));
    line.push_str("D ");
    for c in password.chars() {
        match c {
            '%' => line.push_str("%25"),
            '\n' => line.push_str("%0A"),
            '\r' => line.push_str("%0D"),
            c => line.push(c),
        }
    }
    line
}

#[cfg(test)]
#[path = "pinentry_tests.rs"]
mod tests;
