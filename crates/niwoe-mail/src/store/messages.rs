//! Cached messages, their raw bodies and the sync state of a folder.
//!
//! Lists are paged by keyset (date, id), newest first; there is no `OFFSET`.
//! Writes come from the sync task in short transactions, one batch each.

use rusqlite::{params, OptionalExtension, Row};

use super::search::{keep_head, keep_text};
use super::tasks::STAYS;
use super::{Broken, Store};
use crate::clean::Dmarc;
use crate::mime::BodyTexts;

/// What the sync knows about a folder on the server.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct FolderSync {
    /// `None` until the folder was opened once.
    pub uidvalidity: Option<u32>,
    /// Highest UID whose headers are cached (0: initial sync not done).
    pub highest_uid: u32,
    /// Lowest UID of the cached window; older messages are fetched on
    /// demand. `None` while the window is empty.
    pub lowest_uid: Option<u32>,
    /// CONDSTORE state of the last complete sync.
    pub highest_modseq: Option<u64>,
    pub uidnext: Option<u32>,
    /// Number of messages on the server at the last sync.
    pub exists: Option<u32>,
    pub unseen: Option<u32>,
    /// Unread messages below `lowest_uid`.
    pub unread_older: u32,
    /// Every message of the folder is cached (nothing older on the server).
    pub complete: bool,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct MessageFlags {
    pub seen: bool,
    pub flagged: bool,
    pub answered: bool,
}

fn verdict_word(verdict: Dmarc) -> &'static str {
    match verdict {
        Dmarc::Pass => "pass",
        Dmarc::Fail => "fail",
        Dmarc::None => "none",
    }
}

fn verdict(word: &str) -> Dmarc {
    match word {
        "pass" => Dmarc::Pass,
        "fail" => Dmarc::Fail,
        _ => Dmarc::None,
    }
}

/// Headers of a message as the sync stores them, already cleaned.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct NewMessage {
    pub uid: u32,
    pub message_id: Option<String>,
    pub in_reply_to: Option<String>,
    pub references: Option<String>,
    pub from_name: String,
    pub from_address: String,
    /// Reply-To addresses, one `name\taddress` per line.
    pub reply_to: String,
    /// To and Cc, one `name\taddress` per line.
    pub recipients: String,
    pub subject: String,
    /// Unix seconds.
    pub date: i64,
    pub size: u32,
    pub flags: MessageFlags,
    pub has_attachment: bool,
    pub has_invitation: bool,
    /// Bit set of sender warnings (meaning defined by the caller).
    pub sender_warnings: u32,
    pub dmarc: Dmarc,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MessageRow {
    pub id: i64,
    pub account: u32,
    pub folder_id: i64,
    pub message: NewMessage,
    pub snippet: String,
    /// The raw message is cached.
    pub has_body: bool,
}

/// Which messages to list.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ListScope {
    Folder(i64),
    /// The inboxes of all accounts.
    Unified,
}

/// A recent message whose body is not cached yet.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ToFetch {
    pub id: i64,
    pub uid: u32,
}

pub(super) const MESSAGE_COLUMNS: &str = "m.id, m.account_id, m.folder_id, m.uid, m.message_id, \
    m.in_reply_to, m.refs, m.from_name, m.from_address, m.reply_to, m.recipients, m.subject, \
    m.date, m.size, m.seen, m.flagged, m.answered, m.has_attachment, m.has_invitation, \
    m.sender_warnings, m.dmarc, m.snippet, \
    EXISTS (SELECT 1 FROM message_body b WHERE b.message_id = m.id)";

pub(super) fn message_row(row: &Row<'_>) -> rusqlite::Result<MessageRow> {
    Ok(MessageRow {
        id: row.get(0)?,
        account: row.get(1)?,
        folder_id: row.get(2)?,
        message: NewMessage {
            uid: row.get(3)?,
            message_id: row.get(4)?,
            in_reply_to: row.get(5)?,
            references: row.get(6)?,
            from_name: row.get(7)?,
            from_address: row.get(8)?,
            reply_to: row.get(9)?,
            recipients: row.get(10)?,
            subject: row.get(11)?,
            date: row.get(12)?,
            size: row.get(13)?,
            flags: MessageFlags {
                seen: row.get(14)?,
                flagged: row.get(15)?,
                answered: row.get(16)?,
            },
            has_attachment: row.get(17)?,
            has_invitation: row.get(18)?,
            sender_warnings: row.get(19)?,
            dmarc: verdict(&row.get::<_, String>(20)?),
        },
        snippet: row.get(21)?,
        has_body: row.get(22)?,
    })
}

impl Store {
    /// The folder's sync state; `None` if the folder does not exist.
    pub fn folder_sync(&self, folder_id: i64) -> Result<Option<FolderSync>, Broken> {
        Ok(self
            .conn
            .query_row(
                "SELECT uidvalidity, highest_uid, lowest_uid, highest_modseq, uidnext,
                        exists_count, unseen, complete, unread_older
                 FROM folder WHERE id = ?1",
                [folder_id],
                |row| {
                    Ok(FolderSync {
                        uidvalidity: row.get(0)?,
                        highest_uid: row.get(1)?,
                        lowest_uid: row.get(2)?,
                        highest_modseq: row.get::<_, Option<i64>>(3)?.map(|v| v as u64),
                        uidnext: row.get(4)?,
                        exists: row.get(5)?,
                        unseen: row.get(6)?,
                        complete: row.get(7)?,
                        unread_older: row.get(8)?,
                    })
                },
            )
            .optional()?)
    }

    pub fn set_folder_sync(&mut self, folder_id: i64, sync: &FolderSync) -> Result<(), Broken> {
        self.conn.execute(
            "UPDATE folder SET uidvalidity = ?2, highest_uid = ?3, lowest_uid = ?4,
                 highest_modseq = ?5, uidnext = ?6, exists_count = ?7, unseen = ?8, complete = ?9,
                 unread_older = ?10
             WHERE id = ?1",
            params![
                folder_id,
                sync.uidvalidity,
                sync.highest_uid,
                sync.lowest_uid,
                // SQLite integers are signed; modseqs stay far below 2^63.
                sync.highest_modseq.map(|v| v as i64),
                sync.uidnext,
                sync.exists,
                sync.unseen,
                sync.complete,
                sync.unread_older
            ],
        )?;
        Ok(())
    }

    /// Drops the folder's cached messages (the server's UIDs are no longer
    /// valid) and starts its sync state anew.
    pub fn reset_folder(&mut self, folder_id: i64, uidvalidity: u32) -> Result<(), Broken> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM message WHERE folder_id = ?1", [folder_id])?;
        tx.execute(
            "UPDATE folder SET uidvalidity = ?2, highest_uid = 0, lowest_uid = NULL,
                 highest_modseq = NULL, uidnext = NULL, exists_count = NULL, unseen = NULL,
                 complete = 0, unread_older = 0
             WHERE id = ?1",
            params![folder_id, uidvalidity],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// Inserts a batch of messages in one transaction. A message that is
    /// cached already only gets its flags updated (unless a flag change of
    /// the user waits in `task`). Returns how many were new.
    pub fn save_messages(
        &mut self,
        account: u32,
        folder_id: i64,
        messages: &[NewMessage],
    ) -> Result<usize, Broken> {
        self.save(account, folder_id, messages, false)
    }

    /// The same for what a search found at the server, below the oldest one
    /// here: no list shows it, for between them some are missing.
    pub fn save_apart(
        &mut self,
        account: u32,
        folder_id: i64,
        messages: &[NewMessage],
    ) -> Result<usize, Broken> {
        self.save(account, folder_id, messages, true)
    }

    fn save(
        &mut self,
        account: u32,
        folder_id: i64,
        messages: &[NewMessage],
        apart: bool,
    ) -> Result<usize, Broken> {
        let tx = self.conn.transaction()?;
        let inbox: bool = tx.query_row(
            "SELECT COALESCE(role = 'inbox', 0) FROM folder WHERE id = ?1 AND account_id = ?2",
            params![folder_id, account],
            |row| row.get(0),
        )?;
        let mut new = 0;
        {
            let mut exists = tx.prepare(
                "SELECT EXISTS (SELECT 1 FROM message WHERE folder_id = ?1 AND uid = ?2)",
            )?;
            let mut insert = tx.prepare(
                "INSERT INTO message (account_id, folder_id, uid, inbox, message_id, in_reply_to,
                     refs, from_name, from_address, reply_to, recipients, subject, date, size,
                     seen, flagged, answered, has_attachment, has_invitation, sender_warnings,
                     dmarc, apart)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16,
                     ?17, ?18, ?19, ?20, ?21, ?22)
                 ON CONFLICT (folder_id, uid) DO UPDATE SET
                     seen = COALESCE((SELECT value FROM task
                         WHERE message_id = message.id AND what = 'seen'), excluded.seen),
                     flagged = COALESCE((SELECT value FROM task
                         WHERE message_id = message.id AND what = 'flagged'), excluded.flagged),
                     answered = excluded.answered,
                     apart = MIN(apart, excluded.apart)",
            )?;
            for m in messages {
                let known: bool = exists.query_row(params![folder_id, m.uid], |row| row.get(0))?;
                insert.execute(params![
                    account,
                    folder_id,
                    m.uid,
                    inbox,
                    m.message_id,
                    m.in_reply_to,
                    m.references,
                    m.from_name,
                    m.from_address,
                    m.reply_to,
                    m.recipients,
                    m.subject,
                    m.date,
                    m.size,
                    m.flags.seen,
                    m.flags.flagged,
                    m.flags.answered,
                    m.has_attachment,
                    m.has_invitation,
                    m.sender_warnings,
                    verdict_word(m.dmarc),
                    apart
                ])?;
                if !known {
                    keep_head(&tx, tx.last_insert_rowid(), m)?;
                    new += 1;
                }
            }
        }
        tx.commit()?;
        Ok(new)
    }

    /// Sets the flags of cached messages from the server, except where a
    /// flag change of the user waits in `task`; returns how many changed.
    pub fn set_flags(
        &mut self,
        folder_id: i64,
        flags: &[(u32, MessageFlags)],
    ) -> Result<usize, Broken> {
        let tx = self.conn.transaction()?;
        let mut changed = 0;
        {
            let own = |what: &str, from: &str| {
                format!(
                    "COALESCE((SELECT value FROM task
                         WHERE message_id = message.id AND what = '{what}'), {from})"
                )
            };
            let (seen, flagged) = (own("seen", "?3"), own("flagged", "?4"));
            let mut update = tx.prepare(&format!(
                "UPDATE message SET seen = {seen}, flagged = {flagged}, answered = ?5
                 WHERE folder_id = ?1 AND uid = ?2
                   AND (seen, flagged, answered) IS NOT ({seen}, {flagged}, ?5)"
            ))?;
            for (uid, f) in flags {
                changed +=
                    update.execute(params![folder_id, uid, f.seen, f.flagged, f.answered])?;
            }
        }
        tx.commit()?;
        Ok(changed)
    }

    /// Removes messages the server no longer has; returns how many.
    pub fn delete_messages(&mut self, folder_id: i64, uids: &[u32]) -> Result<usize, Broken> {
        let tx = self.conn.transaction()?;
        let mut deleted = 0;
        {
            let mut delete = tx.prepare("DELETE FROM message WHERE folder_id = ?1 AND uid = ?2")?;
            for uid in uids {
                deleted += delete.execute(params![folder_id, uid])?;
            }
        }
        tx.commit()?;
        Ok(deleted)
    }

    /// UIDs of the listed messages from `from_uid` on, ascending.
    pub fn cached_uids(&self, folder_id: i64, from_uid: u32) -> Result<Vec<u32>, Broken> {
        let mut stmt = self.conn.prepare(
            "SELECT uid FROM message WHERE folder_id = ?1 AND uid >= ?2 AND apart = 0
             ORDER BY uid",
        )?;
        let rows = stmt.query_map(params![folder_id, from_uid], |row| row.get(0))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Up to `limit` messages, newest first, older than `before` (date, id).
    pub fn list_messages(
        &self,
        scope: ListScope,
        before: Option<(i64, i64)>,
        limit: u32,
    ) -> Result<Vec<MessageRow>, Broken> {
        let (date, id) = before.unwrap_or((i64::MAX, i64::MAX));
        let (filter, folder) = match scope {
            ListScope::Folder(folder) => ("m.folder_id = ?4", folder),
            ListScope::Unified => ("m.inbox = 1 AND ?4 = ?4", 0),
        };
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {MESSAGE_COLUMNS} FROM message m
             WHERE {filter} AND m.apart = 0 AND {STAYS} AND (m.date, m.id) < (?1, ?2)
             ORDER BY m.date DESC, m.id DESC LIMIT ?3"
        ))?;
        let rows = stmt.query_map(params![date, id, limit, folder], message_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The unread ones of a folder with a higher UID, newest first.
    pub fn arrived(&self, folder: i64, above: u32) -> Result<Vec<MessageRow>, Broken> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {MESSAGE_COLUMNS} FROM message m
             WHERE m.folder_id = ?1 AND m.uid > ?2 AND m.seen = 0 AND m.apart = 0 AND {STAYS}
             ORDER BY m.uid DESC"
        ))?;
        let rows = stmt.query_map(params![folder, above], message_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn message(&self, id: i64) -> Result<Option<MessageRow>, Broken> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {MESSAGE_COLUMNS} FROM message m WHERE m.id = ?1"
        ))?;
        let row = stmt.query_map([id], message_row)?.next().transpose()?;
        Ok(row)
    }

    /// The id of the cached message with this UID.
    pub fn message_id_by_uid(&self, folder_id: i64, uid: u32) -> Result<Option<i64>, Broken> {
        Ok(self
            .conn
            .query_row(
                "SELECT id FROM message WHERE folder_id = ?1 AND uid = ?2",
                params![folder_id, uid],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// The raw message, if cached; marks it as used at `now`.
    pub fn body(&mut self, id: i64, now: i64) -> Result<Option<Vec<u8>>, Broken> {
        self.conn.execute(
            "UPDATE message_body SET last_used = ?2 WHERE message_id = ?1",
            params![id, now],
        )?;
        Ok(self
            .conn
            .query_row(
                "SELECT raw FROM message_body WHERE message_id = ?1",
                [id],
                |row| row.get(0),
            )
            .optional()?)
    }

    /// Stores the raw message and what it says, then evicts the bodies used
    /// least recently until all bodies together fit into `budget` bytes. Returns `false` if the message does
    /// not exist (any more).
    pub fn save_body(
        &mut self,
        id: i64,
        raw: &[u8],
        texts: &BodyTexts,
        now: i64,
        budget: u64,
    ) -> Result<bool, Broken> {
        let tx = self.conn.transaction()?;
        let known = tx
            .query_row("SELECT 1 FROM message WHERE id = ?1", [id], |_| Ok(()))
            .optional()?;
        if known.is_none() {
            return Ok(false);
        }
        tx.execute(
            "INSERT OR REPLACE INTO message_body
                 (message_id, raw, size, last_used)
             VALUES (?1, ?2, ?3, ?4)",
            params![id, raw, raw.len() as i64, now],
        )?;
        tx.execute(
            "UPDATE message SET snippet = ?2 WHERE id = ?1",
            params![id, texts.snippet],
        )?;
        keep_text(&tx, id, &texts.search)?;
        tx.execute(
            "DELETE FROM message_body WHERE message_id IN (
                 SELECT message_id FROM (
                     SELECT message_id,
                            SUM(size) OVER (ORDER BY last_used DESC, message_id DESC) AS total
                     FROM message_body)
                 WHERE total > ?1)",
            [i64::try_from(budget).unwrap_or(i64::MAX)],
        )?;
        tx.commit()?;
        Ok(true)
    }

    /// Bytes taken by cached bodies.
    pub fn body_bytes(&self) -> Result<u64, Broken> {
        Ok(self.conn.query_row(
            "SELECT COALESCE(SUM(size), 0) FROM message_body",
            [],
            |row| row.get::<_, i64>(0),
        )? as u64)
    }

    /// Among the `newest` most recent messages of the folder, those without
    /// a cached body and at most `max_size` bytes, newest first.
    pub fn prefetch_candidates(
        &self,
        folder_id: i64,
        newest: u32,
        max_size: u32,
    ) -> Result<Vec<ToFetch>, Broken> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT id, uid FROM (
                 SELECT m.id, m.uid, m.size, m.date FROM message m
                 WHERE m.folder_id = ?1 AND m.apart = 0 AND {STAYS}
                 ORDER BY m.date DESC, m.id DESC LIMIT ?2)
             WHERE size <= ?3
               AND NOT EXISTS (SELECT 1 FROM message_body b WHERE b.message_id = id)
             ORDER BY date DESC, id DESC"
        ))?;
        let rows = stmt.query_map(params![folder_id, newest, max_size], |row| {
            Ok(ToFetch {
                id: row.get(0)?,
                uid: row.get(1)?,
            })
        })?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// How many messages of the account are here.
    pub fn kept(&self, account: u32) -> Result<u32, Broken> {
        let count = "SELECT count(*) FROM message WHERE account_id = ?1";
        let count = self.conn.query_row(count, [account], |row| row.get(0));
        Ok(count?)
    }

    /// How many are unread in each folder of the account, here and among the
    /// older ones at the server.
    pub fn unread_counts(&self, account: u32) -> Result<Vec<(i64, u32)>, Broken> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT f.id, f.unread_older + (SELECT count(*) FROM message m
                 WHERE m.folder_id = f.id AND m.seen = 0 AND m.apart = 0 AND {STAYS})
             FROM folder f WHERE f.account_id = ?1 ORDER BY f.id"
        ))?;
        let rows = stmt.query_map([account], |row| Ok((row.get(0)?, row.get(1)?)))?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }
}
