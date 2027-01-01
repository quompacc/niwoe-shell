//! The folders of the accounts.

use rusqlite::{params, Row};

use super::{Broken, Store};
use crate::net::{self, Role};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Folder {
    pub id: i64,
    pub account: u32,
    /// For IMAP commands.
    pub path: String,
    pub name: String,
    pub role: Option<Role>,
}

pub(super) const COLUMNS: &str = "id, account_id, path, name, role";

pub(super) fn folder(row: &Row<'_>) -> rusqlite::Result<Folder> {
    Ok(Folder {
        id: row.get(0)?,
        account: row.get(1)?,
        path: row.get(2)?,
        name: row.get(3)?,
        role: row
            .get::<_, Option<String>>(4)?
            .as_deref()
            .and_then(Role::named),
    })
}

impl Store {
    /// The account has these folders now. One that stays keeps its number;
    /// one that is gone takes its messages along.
    pub fn set_folders(&mut self, account: u32, folders: &[net::Folder]) -> Result<(), Broken> {
        let tx = self.conn.transaction()?;
        {
            let mut upsert = tx.prepare(
                "INSERT INTO folder (account_id, path, name, role, hidden)
                 VALUES (?1, ?2, ?3, ?4, ?5)
                 ON CONFLICT (account_id, path) DO UPDATE SET
                     name = excluded.name, role = excluded.role, hidden = excluded.hidden",
            )?;
            for f in folders {
                let role = f.role.map(Role::word);
                upsert.execute(params![account, f.path, f.name, role, f.repeats()])?;
            }
            let mut known = tx.prepare("SELECT id, path FROM folder WHERE account_id = ?1")?;
            let known = known.query_map([account], |row| {
                Ok((row.get::<_, i64>(0)?, row.get::<_, String>(1)?))
            })?;
            for one in known.collect::<rusqlite::Result<Vec<_>>>()? {
                if !folders.iter().any(|f| f.path == one.1) {
                    tx.execute("DELETE FROM folder WHERE id = ?1", [one.0])?;
                }
            }
        }
        // A folder may be the inbox now, or no longer.
        tx.execute(
            "UPDATE message SET inbox = COALESCE(
                 (SELECT folder.role = 'inbox' FROM folder WHERE folder.id = message.folder_id), 0)
             WHERE account_id = ?1",
            [account],
        )?;
        tx.commit()?;
        Ok(())
    }

    /// The folders to show, the inbox first.
    pub fn folders(&self, account: u32) -> Result<Vec<Folder>, Broken> {
        let mut stmt = self.conn.prepare(&format!(
            "SELECT {COLUMNS} FROM folder WHERE account_id = ?1 AND hidden = 0
             ORDER BY role IS NOT 'inbox', id"
        ))?;
        let rows = stmt.query_map([account], folder)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    /// The folders of all accounts, without those that repeat others.
    pub fn all_folders(&self) -> Result<Vec<Folder>, Broken> {
        self.folders_with("hidden = 0")
    }

    /// The inboxes of all accounts.
    pub fn inboxes(&self) -> Result<Vec<Folder>, Broken> {
        self.folders_with("role = 'inbox'")
    }

    fn folders_with(&self, what: &str) -> Result<Vec<Folder>, Broken> {
        let all = format!("SELECT {COLUMNS} FROM folder WHERE {what}");
        let mut stmt = self.conn.prepare(&all)?;
        let rows = stmt.query_map([], folder)?;
        Ok(rows.collect::<rusqlite::Result<_>>()?)
    }

    pub fn folder(&self, id: i64) -> Result<Option<Folder>, Broken> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {COLUMNS} FROM folder WHERE id = ?1"))?;
        let row = stmt.query_map([id], folder)?.next().transpose()?;
        Ok(row)
    }

    /// Forget every account but these, with all its mail. What the user
    /// wrote and did not send is nowhere else: it goes to the first of
    /// `accounts`, never out by itself, or waits until there is one.
    pub fn keep_only(&mut self, accounts: &[u32]) -> Result<(), Broken> {
        let mut stmt = self
            .conn
            .prepare("SELECT account_id FROM folder UNION SELECT account_id FROM letter")?;
        let known = stmt.query_map([], |row| row.get::<_, u32>(0))?;
        let known = known.collect::<rusqlite::Result<Vec<_>>>()?;
        drop(stmt);
        for gone in known.iter().filter(|id| !accounts.contains(id)) {
            let out = "DELETE FROM letter WHERE account_id = ?1 AND stage = 'sent'";
            self.conn.execute(out, [gone])?;
            let folders = "DELETE FROM folder WHERE account_id = ?1";
            self.conn.execute(folders, [gone])?;
            if let Some(first) = accounts.first() {
                let stays = "UPDATE letter SET account_id = ?2, stage =
                     CASE stage WHEN 'leaves' THEN 'unsure' WHEN 'waits' THEN 'written'
                     ELSE stage END WHERE account_id = ?1";
                self.conn.execute(stays, [gone, first])?;
            }
        }
        Ok(())
    }
}
