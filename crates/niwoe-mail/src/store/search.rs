//! Finding mail among what is here: in the heads of all mails, and in the
//! text of those that were here whole once.

use rusqlite::types::Value;
use rusqlite::{params, params_from_iter, Transaction};

use super::messages::{message_row, MessageRow, MESSAGE_COLUMNS};
use super::tasks::STAYS;
use super::{Broken, NewMessage, Store};
use niwoe_i18n::plain;

/// More words than that say nothing more.
pub const MOST_WORDS: usize = 8;

/// A head is found by who wrote it, who gets it and what it is about.
pub(super) fn keep_head(tx: &Transaction<'_>, id: i64, m: &NewMessage) -> Result<(), Broken> {
    let head = format!(
        "{}\n{}\n{}\n{}",
        m.from_name, m.from_address, m.recipients, m.subject
    );
    let keep = "INSERT INTO message_text (message_id, head) VALUES (?1, ?2)";
    tx.execute(keep, params![id, plain(&head)])?;
    Ok(())
}

pub(super) fn keep_text(tx: &Transaction<'_>, id: i64, text: &str) -> Result<(), Broken> {
    let set = "UPDATE message_text SET body = ?2 WHERE message_id = ?1";
    tx.execute(set, params![id, plain(text)])?;
    Ok(())
}

fn numbers(ids: &[i64]) -> String {
    let ids: Vec<String> = ids.iter().map(i64::to_string).collect();
    ids.join(",")
}

impl Store {
    /// The newest `limit` mails in these folders with every word of `text`
    /// somewhere in them, or that are among `also`.
    pub fn find(
        &self,
        text: &str,
        folders: &[i64],
        also: &[i64],
        limit: u32,
    ) -> Result<Vec<MessageRow>, Broken> {
        let text = plain(text);
        let words: Vec<&str> = text.split_whitespace().take(MOST_WORDS).collect();
        if words.is_empty() {
            return Ok(Vec::new());
        }
        let each = "(instr(t.head, ?) > 0 OR instr(t.body, ?) > 0)";
        let all = vec![each; words.len()].join(" AND ");
        let mut find = self.conn.prepare(&format!(
            "SELECT {MESSAGE_COLUMNS} FROM message m
             WHERE m.folder_id IN ({}) AND {STAYS} AND (m.id IN ({}) OR EXISTS (
                 SELECT 1 FROM message_text t WHERE t.message_id = m.id AND {all}))
             ORDER BY m.date DESC, m.id DESC LIMIT ?",
            numbers(folders),
            numbers(also)
        ))?;
        let twice = words.iter().flat_map(|w| [*w, *w]);
        let values = twice.map(|w| Value::from(w.to_owned()));
        let values = values.chain([Value::from(i64::from(limit))]);
        let rows = find.query_map(params_from_iter(values), message_row)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// Those of the messages that are here: number at the server, and here.
    pub fn numbers_here(&self, folder: i64, uids: &[u32]) -> Result<Vec<(u32, i64)>, Broken> {
        let mut one = self
            .conn
            .prepare("SELECT id FROM message WHERE folder_id = ?1 AND uid = ?2")?;
        let mut here = Vec::new();
        for uid in uids {
            let mut rows = one.query(params![folder, uid])?;
            if let Some(row) = rows.next()? {
                here.push((*uid, row.get(0)?));
            }
        }
        Ok(here)
    }

    /// Mails that only a search brought here go again, unless the server has
    /// yet to hear of a change to them.
    pub(super) fn forget_apart(&mut self) -> Result<(), Broken> {
        self.conn.execute(
            "DELETE FROM message WHERE apart = 1
                 AND NOT EXISTS (SELECT 1 FROM task t WHERE t.message_id = message.id)",
            [],
        )?;
        Ok(())
    }
}

#[cfg(test)]
#[path = "tests_search.rs"]
mod tests;
