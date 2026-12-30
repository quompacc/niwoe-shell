//! What the user changed and the server has not heard of yet.
//!
//! A change counts here at once: a flag is set, a mail that goes elsewhere
//! no longer shows. It waits in `task` until the server agreed, also over a
//! restart. When the server refuses, it is taken back.

use rusqlite::{params, OptionalExtension};

use super::folders::{folder, COLUMNS};
use super::{Broken, Folder, Store};

/// What happens to a mail.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Change {
    Seen(bool),
    Flagged(bool),
    /// To another folder of the same account.
    Move(i64),
    /// Away for ever.
    Erase,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Task {
    pub id: i64,
    pub message: i64,
    pub change: Change,
    /// Where the mail lies.
    pub folder: Folder,
    pub uid: u32,
    /// It is in the other folder already, and only has to go from this one.
    pub copied: bool,
    /// How often it was sent without an answer.
    pub tries: u32,
}

/// Mails (`m`) that do not go elsewhere.
pub(super) const STAYS: &str =
    "NOT EXISTS (SELECT 1 FROM task t WHERE t.message_id = m.id AND t.what = 'leave')";

impl Store {
    /// Whether anything is another way now.
    pub fn change(&mut self, message: i64, change: Change) -> Result<bool, Broken> {
        let tx = self.conn.transaction()?;
        let place =
            format!("SELECT m.account_id, m.folder_id FROM message m WHERE m.id = ?1 AND {STAYS}");
        let place = tx.query_row(&place, [message], |row| {
            Ok((row.get::<_, u32>(0)?, row.get::<_, i64>(1)?))
        });
        let Some((account, from)) = place.optional()? else {
            return Ok(false);
        };
        let (what, value, target) = match change {
            Change::Seen(on) => ("seen", on, None),
            Change::Flagged(on) => ("flagged", on, None),
            Change::Move(to) => {
                let known =
                    "SELECT EXISTS (SELECT 1 FROM folder WHERE id = ?1 AND account_id = ?2)";
                let known: bool =
                    tx.query_row(known, [to, i64::from(account)], |row| row.get(0))?;
                if !known || to == from {
                    return Ok(false);
                }
                ("leave", true, Some(to))
            }
            Change::Erase => ("leave", true, None),
        };
        if what != "leave" {
            let set = format!("UPDATE message SET {what} = ?2 WHERE id = ?1 AND {what} IS NOT ?2");
            if tx.execute(&set, params![message, value])? == 0 {
                return Ok(false);
            }
        }
        tx.execute(
            "INSERT INTO task (message_id, what, value, target) VALUES (?1, ?2, ?3, ?4)
             ON CONFLICT (message_id, what) DO UPDATE SET value = excluded.value, tries = 0",
            params![message, what, value, target],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// The next one to tell the server.
    pub fn next_task(&self, account: u32) -> Result<Option<Task>, Broken> {
        let next = self.conn.query_row(
            "SELECT t.id, m.id, m.uid, m.folder_id, t.what, t.value, t.target, t.copied, t.tries
             FROM task t JOIN message m ON m.id = t.message_id
             WHERE m.account_id = ?1 AND t.waits = 1 ORDER BY t.id LIMIT 1",
            [account],
            |row| {
                let (what, value): (String, bool) = (row.get(4)?, row.get(5)?);
                let change = match (what.as_str(), row.get(6)?) {
                    ("seen", _) => Change::Seen(value),
                    ("flagged", _) => Change::Flagged(value),
                    (_, Some(to)) => Change::Move(to),
                    (_, None) => Change::Erase,
                };
                let sql = format!("SELECT {COLUMNS} FROM folder WHERE id = ?1");
                let from: i64 = row.get(3)?;
                Ok(Task {
                    id: row.get(0)?,
                    message: row.get(1)?,
                    change,
                    folder: self.conn.query_row(&sql, [from], folder)?,
                    uid: row.get(2)?,
                    copied: row.get(7)?,
                    tries: row.get(8)?,
                })
            },
        );
        Ok(next.optional()?)
    }

    /// It is sent now.
    pub fn task_sent(&mut self, task: &Task) -> Result<(), Broken> {
        let sent = "UPDATE task SET tries = tries + 1 WHERE id = ?1";
        self.conn.execute(sent, [task.id])?;
        Ok(())
    }

    /// The copy in the other folder is made; it must not be made twice.
    pub fn task_copied(&mut self, task: &Task) -> Result<(), Broken> {
        let copied = "UPDATE task SET copied = 1 WHERE id = ?1";
        self.conn.execute(copied, [task.id])?;
        Ok(())
    }

    /// The server only marked the mail as deleted. It stays out of sight
    /// until the server has it no more.
    pub fn task_rests(&mut self, task: &Task) -> Result<(), Broken> {
        let rests = "UPDATE task SET waits = 0 WHERE id = ?1";
        self.conn.execute(rests, [task.id])?;
        Ok(())
    }

    /// The server agreed. What the user changed once more meanwhile stays.
    pub fn task_done(&mut self, task: &Task) -> Result<(), Broken> {
        match task.change {
            Change::Seen(on) | Change::Flagged(on) => self.conn.execute(
                "DELETE FROM task WHERE id = ?1 AND value = ?2",
                params![task.id, on],
            )?,
            Change::Move(_) | Change::Erase => {
                let gone = "DELETE FROM message WHERE id = ?1";
                self.conn.execute(gone, [task.message])?
            }
        };
        Ok(())
    }

    /// The server refused: as it was before.
    pub fn task_undone(&mut self, task: &Task) -> Result<(), Broken> {
        let tx = self.conn.transaction()?;
        let flag = match task.change {
            Change::Seen(on) => Some(("seen", on)),
            Change::Flagged(on) => Some(("flagged", on)),
            Change::Move(_) | Change::Erase => None,
        };
        let on = flag.is_none_or(|(_, on)| on);
        let gone = "DELETE FROM task WHERE id = ?1 AND value = ?2";
        let same = tx.execute(gone, params![task.id, on])? > 0;
        if let (Some((what, on)), true) = (flag, same) {
            let back = format!("UPDATE message SET {what} = ?2 WHERE id = ?1");
            tx.execute(&back, params![task.message, !on])?;
        }
        tx.commit()?;
        Ok(())
    }
}
