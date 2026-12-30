//! Mail that is being written or on its way out, with its files.
//!
//! While it is written every pause keeps it here. Handed over, the finished
//! message lies beside it, and `state` says how far it came. What may have
//! gone out is never sent again without the user.

use rusqlite::{params, OptionalExtension, Row};

use super::{Broken, Store};
use crate::letter::{Attached, Built, File, Letter};

/// How far a letter is.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Written,
    /// Goes out as soon as there is a connection.
    Waits,
    /// On its way this moment.
    Leaves,
    /// It went out whole, but whether it was taken nobody said.
    Unsure,
    /// It did not go out.
    Failed,
    /// It is out, and still has to go to the sent mail.
    Sent,
}

const STAGES: [(Stage, &str); 6] = [
    (Stage::Written, "written"),
    (Stage::Waits, "waits"),
    (Stage::Leaves, "leaves"),
    (Stage::Unsure, "unsure"),
    (Stage::Failed, "failed"),
    (Stage::Sent, "sent"),
];

impl Stage {
    fn word(self) -> &'static str {
        let known = STAGES.iter().find(|s| s.0 == self);
        known.map_or("written", |s| s.1)
    }

    fn named(word: &str) -> Stage {
        let known = STAGES.iter().find(|s| s.1 == word);
        known.map_or(Stage::Written, |s| s.0)
    }
}

/// A letter as the window lists it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LetterLine {
    pub id: i64,
    pub account: u32,
    pub to: String,
    pub subject: String,
    pub stage: Stage,
    /// Why it did not go out ([`crate::net::Refusal`], as a word).
    pub why: String,
}

/// One that goes out, or to the sent mail.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Outgoing {
    pub id: i64,
    pub mail: Built,
    /// How often it was tried to put it into the sent mail.
    pub tries: u32,
}

fn outgoing(row: &Row<'_>) -> rusqlite::Result<Outgoing> {
    let to: String = row.get(4)?;
    Ok(Outgoing {
        id: row.get(0)?,
        mail: Built {
            raw: row.get(1)?,
            message_id: row.get(2)?,
            from: row.get(3)?,
            to: to.lines().map(str::to_owned).collect(),
        },
        tries: row.get(5)?,
    })
}

impl Store {
    /// Keep what was written. One that is on its way is left alone.
    pub fn save_letter(&mut self, l: &Letter) -> Result<bool, Broken> {
        let kept = self.conn.execute(
            "INSERT INTO letter (id, account_id, to_, cc, bcc, subject, text, answers)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
             ON CONFLICT (id) DO UPDATE SET
                 account_id = excluded.account_id, to_ = excluded.to_, cc = excluded.cc,
                 bcc = excluded.bcc, subject = excluded.subject, text = excluded.text,
                 stage = 'written', why = '', raw = NULL
             WHERE stage IN ('written', 'waits', 'failed', 'unsure')",
            params![
                l.id,
                l.account,
                l.to,
                l.cc,
                l.bcc,
                l.subject,
                l.text,
                l.answers.join(" ")
            ],
        )?;
        Ok(kept > 0)
    }

    /// The user goes on with it: it does not go out meanwhile.
    pub fn hold_letter(&mut self, id: i64) -> Result<(), Broken> {
        let held = "UPDATE letter SET stage = 'written' WHERE id = ?1 AND stage = 'waits'";
        self.conn.execute(held, [id])?;
        Ok(())
    }

    pub fn letter(&self, id: i64) -> Result<Option<Letter>, Broken> {
        let letter = self.conn.query_row(
            "SELECT id, account_id, to_, cc, bcc, subject, text, answers FROM letter
             WHERE id = ?1 AND stage NOT IN ('leaves', 'sent')",
            [id],
            |row| {
                let answers: String = row.get(7)?;
                Ok(Letter {
                    id: row.get(0)?,
                    account: row.get(1)?,
                    to: row.get(2)?,
                    cc: row.get(3)?,
                    bcc: row.get(4)?,
                    subject: row.get(5)?,
                    text: row.get(6)?,
                    answers: answers.split_whitespace().map(str::to_owned).collect(),
                    files: Vec::new(),
                })
            },
        );
        let Some(mut letter) = letter.optional()? else {
            return Ok(None);
        };
        letter.files = self.attached(id)?;
        Ok(Some(letter))
    }

    pub fn attached(&self, letter: i64) -> Result<Vec<Attached>, Broken> {
        let files = "SELECT id, name, length(data) FROM letter_file WHERE letter_id = ?1
             ORDER BY id";
        let mut files = self.conn.prepare(files)?;
        let files = files.query_map([letter], |row| {
            Ok(Attached {
                id: row.get(0)?,
                name: row.get(1)?,
                size: row.get::<_, u32>(2)?.into(),
            })
        })?;
        Ok(files.collect::<rusqlite::Result<_>>()?)
    }

    pub fn attach(&mut self, letter: i64, file: &File) -> Result<(), Broken> {
        self.conn.execute(
            "INSERT INTO letter_file (letter_id, name, kind, data) VALUES (?1, ?2, ?3, ?4)",
            params![letter, file.name, file.kind, file.data],
        )?;
        Ok(())
    }

    pub fn detach(&mut self, file: i64) -> Result<(), Broken> {
        let gone = "DELETE FROM letter_file WHERE id = ?1";
        self.conn.execute(gone, [file])?;
        Ok(())
    }

    pub fn letter_files(&self, letter: i64) -> Result<Vec<File>, Broken> {
        let files = "SELECT name, kind, data FROM letter_file WHERE letter_id = ?1 ORDER BY id";
        let mut files = self.conn.prepare(files)?;
        let files = files.query_map([letter], |row| {
            Ok(File {
                name: row.get(0)?,
                kind: row.get(1)?,
                data: row.get(2)?,
            })
        })?;
        Ok(files.collect::<rusqlite::Result<_>>()?)
    }

    /// Throw it away. Not while it is on its way.
    pub fn drop_letter(&mut self, id: i64) -> Result<bool, Broken> {
        let gone = "DELETE FROM letter WHERE id = ?1 AND stage NOT IN ('leaves', 'sent')";
        Ok(self.conn.execute(gone, [id])? > 0)
    }

    pub fn letters(&self) -> Result<Vec<LetterLine>, Broken> {
        let all = "SELECT id, account_id, to_, subject, stage, why FROM letter
             WHERE stage <> 'sent' ORDER BY id";
        let mut all = self.conn.prepare(all)?;
        let all = all.query_map([], |row| {
            Ok(LetterLine {
                id: row.get(0)?,
                account: row.get(1)?,
                to: row.get(2)?,
                subject: row.get(3)?,
                stage: Stage::named(&row.get::<_, String>(4)?),
                why: row.get(5)?,
            })
        })?;
        Ok(all.collect::<rusqlite::Result<_>>()?)
    }

    /// The finished message goes out with the next connection. `false`: it
    /// is on its way already.
    pub fn hand_over(&mut self, id: i64, mail: &Built) -> Result<bool, Broken> {
        let done = self.conn.execute(
            "UPDATE letter SET stage = 'waits', why = '', raw = ?2, message_id = ?3,
                 sender = ?4, receivers = ?5, tries = 0
             WHERE id = ?1 AND stage NOT IN ('leaves', 'sent')",
            params![id, mail.raw, mail.message_id, mail.from, mail.to.join("\n")],
        )?;
        Ok(done > 0)
    }

    fn next(&self, account: u32, stage: Stage) -> Result<Option<Outgoing>, Broken> {
        let next = self.conn.query_row(
            "SELECT id, raw, message_id, sender, receivers, tries FROM letter
             WHERE account_id = ?1 AND stage = ?2 ORDER BY id LIMIT 1",
            params![account, stage.word()],
            outgoing,
        );
        Ok(next.optional()?)
    }

    /// The next one to send. It counts as on its way from now on: should
    /// everything end here, it is not sent a second time.
    pub fn next_letter(&mut self, account: u32) -> Result<Option<Outgoing>, Broken> {
        let next = self.next(account, Stage::Waits)?;
        if let Some(next) = &next {
            self.letter_is(next.id, Stage::Leaves, "")?;
        }
        Ok(next)
    }

    /// The next one for the sent mail; every asking counts as a try.
    pub fn next_copy(&mut self, account: u32) -> Result<Option<Outgoing>, Broken> {
        let next = self.next(account, Stage::Sent)?;
        if let Some(next) = &next {
            let tried = "UPDATE letter SET tries = tries + 1 WHERE id = ?1";
            self.conn.execute(tried, [next.id])?;
        }
        Ok(next)
    }

    pub fn letter_is(&mut self, id: i64, stage: Stage, why: &str) -> Result<(), Broken> {
        let is = "UPDATE letter SET stage = ?2, why = ?3 WHERE id = ?1";
        self.conn.execute(is, params![id, stage.word(), why])?;
        Ok(())
    }

    /// It is where it belongs, and done here.
    pub fn letter_done(&mut self, id: i64) -> Result<(), Broken> {
        let done = "DELETE FROM letter WHERE id = ?1";
        self.conn.execute(done, [id])?;
        Ok(())
    }

    /// At the start: what was on its way when everything ended.
    pub fn letters_after_break(&mut self) -> Result<(), Broken> {
        let left = "UPDATE letter SET stage = 'unsure' WHERE stage = 'leaves'";
        self.conn.execute(left, [])?;
        Ok(())
    }
}
