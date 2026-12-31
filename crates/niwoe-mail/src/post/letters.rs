//! What the window wants done with letters.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use super::{lock, whole, News, Office, Order, Post};
use crate::address::Address;
use crate::clean::clean_text;
use crate::letter::{self, Answer, Built, File, Flaw, Letter, Original, Person, MOST};
use crate::store::{Broken, Store};
use crate::sync::{parse_address_lines, Command};
use crate::{desk, mime};

/// Why a file does not go along.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NoFile {
    /// All of them together are larger than what providers take.
    TooLarge,
    Unreadable,
}

pub(super) enum About {
    Save(Letter),
    Open(i64),
    Drop(i64),
    Attach(i64, Vec<PathBuf>),
    Detach(i64, i64),
    Send(Letter, Person),
    /// Begin an answer to a mail, as the letter with this number.
    Answer(i64, Answer, i64, Vec<String>),
}

impl Post {
    /// Wait until all that was asked for before is written down, but not for
    /// ever: for the end of the program.
    pub fn settle(&self) {
        let (done, wait) = std::sync::mpsc::channel();
        let _ = self.0.send(Order::Settle(done));
        let _ = wait.recv_timeout(Duration::from_secs(2));
    }

    fn letter(&self, about: About) {
        let _ = self.0.send(Order::Letter(Box::new(about)));
    }

    pub fn save(&self, letter: Letter) {
        self.letter(About::Save(letter));
    }

    pub fn open_letter(&self, id: i64) {
        self.letter(About::Open(id));
    }

    pub fn drop_letter(&self, id: i64) {
        self.letter(About::Drop(id));
    }

    pub fn attach(&self, letter: i64, files: Vec<PathBuf>) {
        self.letter(About::Attach(letter, files));
    }

    pub fn detach(&self, letter: i64, file: i64) {
        self.letter(About::Detach(letter, file));
    }

    /// Keep it, and send it as soon as there is a connection.
    pub fn send(&self, letter: Letter, from: Person) {
        self.letter(About::Send(letter, from));
    }

    /// Begin an answer to a mail as the letter `id`. `own`: the user's
    /// addresses.
    pub fn answer(&self, mail: i64, how: Answer, id: i64, own: Vec<String>) {
        self.letter(About::Answer(mail, how, id, own));
    }
}

type Shared = Arc<Mutex<Store>>;

impl Office {
    pub(super) fn letter(&self, about: About) {
        let Some(open) = &self.open else { return };
        let (store, tell) = (open.store.clone(), self.tell.clone());
        // It tells by itself, once it is handed over.
        let sends = matches!(about, About::Send(..));
        let done = match about {
            About::Save(letter) => {
                let kept = lock(&store).save_letter(&letter);
                if kept.is_err() {
                    tell(News::NotKept(letter.id));
                }
                kept.map(drop)
            }
            About::Drop(id) => lock(&store).drop_letter(id).map(drop),
            About::Open(id) => {
                let letter = {
                    let mut store = lock(&store);
                    store.hold_letter(id).and_then(|()| store.letter(id))
                };
                letter.map(|letter| {
                    if let Some(letter) = letter {
                        tell(News::Letter(Box::new(letter)));
                    }
                })
            }
            About::Detach(id, file) => {
                let left = {
                    let mut store = lock(&store);
                    store.detach(file).and_then(|()| store.attached(id))
                };
                left.map(|left| tell(News::Files(id, left, None)))
            }
            About::Attach(id, paths) => {
                tokio::task::spawn_blocking(move || {
                    let why = attach(&store, id, &paths).err();
                    let files = lock(&store).attached(id).unwrap_or_default();
                    tell(News::Files(id, files, why));
                });
                Ok(())
            }
            About::Send(letter, from) => {
                let line = self.lines.get(&letter.account);
                let commands = line.map(|l| l.commands.clone());
                tokio::task::spawn_blocking(move || {
                    if let Err(flaw) = hand_over(&store, &letter, &from) {
                        tell(News::NotSent(Box::new(letter), flaw));
                    } else if let Some(commands) = commands {
                        let _ = commands.try_send(Command::Push);
                    }
                    tell_letters(&store, tell.as_ref());
                });
                Ok(())
            }
            About::Answer(mail, how, id, own) => {
                let commands = self.commands(&store, mail);
                tokio::spawn(async move {
                    let begun = match whole(&store, mail, commands).await {
                        Ok((row, raw)) => {
                            let make = move || begin(&store, &row, &raw, how, id, &own);
                            tokio::task::spawn_blocking(make).await.ok().flatten()
                        }
                        Err(_) => None,
                    };
                    tell(match begun {
                        Some(letter) => News::Letter(Box::new(letter)),
                        None => News::NoAnswer,
                    });
                });
                Ok(())
            }
        };
        if let Err(e) = done {
            tracing::warn!("letter: {e}");
        }
        if !sends {
            self.letters();
        }
    }

    pub(super) fn letters(&self) {
        if let Some(open) = &self.open {
            tell_letters(&open.store, self.tell.as_ref());
        }
    }
}

pub(super) fn tell_letters(store: &Shared, tell: &dyn Fn(News)) {
    let letters = lock(store).letters();
    match letters {
        Ok(letters) => tell(News::Letters(letters)),
        Err(e) => tracing::warn!("letters: {e}"),
    }
}

/// 32 random digits: the name of a message says nothing about this one.
fn token() -> std::io::Result<String> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}

fn hand_over(store: &Shared, letter: &Letter, from: &Person) -> Result<(), Flaw> {
    let odd = |e: Broken| {
        tracing::warn!("letter: {e}");
        Flaw::Odd
    };
    let files = {
        let mut store = lock(store);
        if !store.save_letter(letter).map_err(odd)? {
            // A second click: it is on its way.
            return Ok(());
        }
        store.letter_files(letter.id).map_err(odd)?
    };
    let token = token().map_err(|_| Flaw::Odd)?;
    let now = niwoe_sys::local_time::unix_now();
    let mail: Built = letter::build(letter, from, files, &token, now)?;
    lock(store).hand_over(letter.id, &mail).map_err(odd)?;
    Ok(())
}

/// In base64, in lines.
fn on_the_way(size: u64) -> u64 {
    size.div_ceil(57) * 78
}

fn attach(store: &Shared, id: i64, paths: &[PathBuf]) -> Result<(), NoFile> {
    let there = lock(store).attached(id).unwrap_or_default();
    let mut size: u64 = there.iter().map(|f| on_the_way(f.size)).sum();
    let kinds = niwoe_mime::MimeDb::load(&niwoe_mime::XdgDirs::from_env());
    for path in paths {
        let file = read_file(path, MOST as u64 - size.min(MOST as u64))?;
        size += on_the_way(file.len() as u64);
        if size > MOST as u64 {
            return Err(NoFile::TooLarge);
        }
        let name = path.file_name().unwrap_or_default().to_string_lossy();
        let file = File {
            name: letter::file_name(&name),
            kind: kinds.type_of_path(path),
            data: file,
        };
        lock(store).attach(id, &file).map_err(|e| {
            tracing::warn!("letter: {e}");
            NoFile::Unreadable
        })?;
    }
    Ok(())
}

fn read_file(path: &Path, room: u64) -> Result<Vec<u8>, NoFile> {
    let no = |_| NoFile::Unreadable;
    // Asked before it is opened: a pipe would wait for ever.
    if !std::fs::metadata(path).map_err(no)?.is_file() {
        return Err(NoFile::Unreadable);
    }
    let file = std::fs::File::open(path).map_err(no)?;
    let mut data = Vec::new();
    file.take(room + 1).read_to_end(&mut data).map_err(no)?;
    match data.len() as u64 > room {
        true => Err(NoFile::TooLarge),
        false => Ok(data),
    }
}

/// Keep the letter an answer begins with; a forwarded mail takes its files
/// along.
fn begin(
    store: &Shared,
    row: &crate::store::MessageRow,
    raw: &[u8],
    how: Answer,
    id: i64,
    own: &[String],
) -> Option<Letter> {
    let clean = |all: Vec<mime::RawAddress>| {
        let one = |(name, address): mime::RawAddress| {
            (
                clean_text(&name.unwrap_or_default(), 128),
                clean_text(&address, 320),
            )
        };
        all.into_iter().map(one).collect()
    };
    let (to, cc) = mime::to_and_cc(raw);
    let m = &row.message;
    let original = Original {
        from: (m.from_name.clone(), m.from_address.clone()),
        reply_to: parse_address_lines(&m.reply_to),
        to: clean(to),
        cc: clean(cc),
        subject: m.subject.clone(),
        date: m.date,
        text: desk::text(raw).0,
        message_id: m.message_id.clone(),
        references: m.references.clone().or_else(|| m.in_reply_to.clone()),
    };
    let mut letter = letter::answer(&original, how, own);
    (letter.id, letter.account) = (id, row.account);
    let mut store = lock(store);
    store.save_letter(&letter).ok()?;
    if how == Answer::Forward {
        let mut size = 0;
        for part in mime::parse_body(raw).attachments {
            size += on_the_way(part.size as u64);
            let data = mime::part_content(raw, part.index).filter(|_| size <= MOST as u64);
            let Some(data) = data else { continue };
            let file = File {
                name: letter::file_name(part.name.as_deref().unwrap_or_default()),
                kind: part.content_type,
                data,
            };
            store.attach(id, &file).ok()?;
        }
        letter.files = store.attached(id).ok()?;
    }
    Some(letter)
}

/// The address of an account, as its letters say it.
pub fn sender(address: &str, name: &str) -> Person {
    let whole = Address::parse(address).map_or_else(|| address.to_owned(), |a| a.whole());
    Person {
        name: clean_text(name, 128),
        address: whole,
    }
}

#[cfg(test)]
#[path = "letters_tests.rs"]
mod tests;
