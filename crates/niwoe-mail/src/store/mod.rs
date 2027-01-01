//! The mail on this computer: one encrypted database (SQLCipher) for all
//! accounts. It is only ever opened with a key; without encryption in the
//! library it stays shut, so nothing can end up readable on the disk.
//!
//! Everything in it can be fetched again, except `task`: what the user
//! changed and the server has not heard of yet, and `letter`: what is being
//! written.

mod calendar;
mod folders;
mod key;
mod letters;
mod messages;
mod search;
mod tasks;
#[cfg(test)]
pub(crate) mod tests;
#[cfg(test)]
mod tests_letters;
#[cfg(test)]
mod tests_tasks;

use std::fmt::Write as _;
use std::path::Path;

pub use calendar::{Card, Wanted};
pub use folders::Folder;
pub use key::{key, KeyTrouble, NAME as KEY_NAME};
pub use letters::{LetterLine, Outgoing, Stage};
pub use messages::{FolderSync, ListScope, MessageFlags, MessageRow, NewMessage, ToFetch};
pub use search::MOST_WORDS;
pub use tasks::{Change, Task};

use rusqlite::{Connection, ErrorCode};
use zeroize::Zeroizing;

/// Length of the key in bytes: 256 random bits, no password.
pub const KEY_LEN: usize = 32;
pub type Key = Zeroizing<[u8; KEY_LEN]>;

/// Steps from one shape of the database to the next. The number of steps
/// taken is in `user_version`. A step that was released is never changed.
const STEPS: &[&str] = &[
    // `account` is the number in mail.toml. `path` is the name for IMAP
    // commands, `name` the one to show; a hidden folder is known but neither
    // shown nor fetched. Sender, recipients and subject are kept cleaned; the
    // message as it came lies in `message_body`, which is emptied by size
    // while the rest stays. `inbox` repeats the folder's role so that all
    // inboxes together have an index. Numbers are never used twice: the
    // window may still name a mail that is gone. `unread_older` counts below
    // `lowest_uid`, at the server. A message that is `apart` was found by a
    // search at the server and lies below that: no list shows it.
    // `message_text` is what a search here looks through.
    "CREATE TABLE folder (
        id             INTEGER PRIMARY KEY AUTOINCREMENT,
        account_id     INTEGER NOT NULL,
        path           TEXT NOT NULL,
        name           TEXT NOT NULL,
        role           TEXT,
        hidden         INTEGER NOT NULL DEFAULT 0,
        uidvalidity    INTEGER,
        highest_uid    INTEGER NOT NULL DEFAULT 0,
        lowest_uid     INTEGER,
        highest_modseq INTEGER,
        uidnext        INTEGER,
        exists_count   INTEGER,
        unseen         INTEGER,
        unread_older   INTEGER NOT NULL DEFAULT 0,
        complete       INTEGER NOT NULL DEFAULT 0,
        UNIQUE (account_id, path)
    ) STRICT;
    CREATE TABLE message (
        id              INTEGER PRIMARY KEY AUTOINCREMENT,
        account_id      INTEGER NOT NULL,
        folder_id       INTEGER NOT NULL REFERENCES folder (id) ON DELETE CASCADE,
        uid             INTEGER NOT NULL,
        inbox           INTEGER NOT NULL,
        message_id      TEXT,
        in_reply_to     TEXT,
        refs            TEXT,
        from_name       TEXT NOT NULL,
        from_address    TEXT NOT NULL,
        reply_to        TEXT NOT NULL,
        recipients      TEXT NOT NULL,
        subject         TEXT NOT NULL,
        date            INTEGER NOT NULL,
        size            INTEGER NOT NULL,
        seen            INTEGER NOT NULL,
        flagged         INTEGER NOT NULL,
        answered        INTEGER NOT NULL,
        has_attachment  INTEGER NOT NULL,
        has_invitation  INTEGER NOT NULL,
        sender_warnings INTEGER NOT NULL,
        dmarc           TEXT NOT NULL,
        snippet         TEXT NOT NULL DEFAULT '',
        apart           INTEGER NOT NULL DEFAULT 0,
        UNIQUE (folder_id, uid)
    ) STRICT;
    CREATE INDEX message_folder_date ON message (folder_id, date DESC, id DESC);
    CREATE INDEX message_unified_date ON message (date DESC, id DESC) WHERE inbox = 1;
    CREATE INDEX message_unread ON message (folder_id) WHERE seen = 0;
    CREATE INDEX message_account ON message (account_id);
    CREATE TABLE message_body (
        message_id INTEGER PRIMARY KEY REFERENCES message (id) ON DELETE CASCADE,
        raw        BLOB NOT NULL,
        size       INTEGER NOT NULL,
        last_used  INTEGER NOT NULL
    ) STRICT;
    CREATE TABLE message_text (
        message_id INTEGER PRIMARY KEY REFERENCES message (id) ON DELETE CASCADE,
        head       TEXT NOT NULL,
        body       TEXT NOT NULL DEFAULT ''
    ) STRICT;
    CREATE INDEX message_body_used ON message_body (last_used);
    CREATE TABLE task (
        id         INTEGER PRIMARY KEY,
        message_id INTEGER NOT NULL REFERENCES message (id) ON DELETE CASCADE,
        what       TEXT NOT NULL CHECK (what IN ('seen', 'flagged', 'leave')),
        value      INTEGER NOT NULL,
        target     INTEGER REFERENCES folder (id) ON DELETE CASCADE,
        copied     INTEGER NOT NULL DEFAULT 0,
        waits      INTEGER NOT NULL DEFAULT 1,
        tries      INTEGER NOT NULL DEFAULT 0,
        UNIQUE (message_id, what)
    ) STRICT;",
    // Mail that is written here. `raw` is the message as it goes out, with
    // its envelope: `sender`, `receivers` line by line.
    "CREATE TABLE letter (
        id         INTEGER PRIMARY KEY,
        account_id INTEGER NOT NULL,
        to_        TEXT NOT NULL,
        cc         TEXT NOT NULL,
        bcc        TEXT NOT NULL,
        subject    TEXT NOT NULL,
        text       TEXT NOT NULL,
        answers    TEXT NOT NULL,
        stage      TEXT NOT NULL DEFAULT 'written',
        why        TEXT NOT NULL DEFAULT '',
        raw        BLOB,
        message_id TEXT,
        sender     TEXT,
        receivers  TEXT,
        tries      INTEGER NOT NULL DEFAULT 0
    ) STRICT;
    CREATE TABLE letter_file (
        id        INTEGER PRIMARY KEY,
        letter_id INTEGER NOT NULL REFERENCES letter (id) ON DELETE CASCADE,
        name      TEXT NOT NULL,
        kind      TEXT NOT NULL,
        data      BLOB NOT NULL
    ) STRICT;
    CREATE INDEX letter_file_letter ON letter_file (letter_id);",
    // `href` is where it is at the provider, `tag` the version that is here;
    // a calendar has one once everything in it is here. `first` and `last`
    // are the days an event may be on, counted from the year 1; one without
    // `last` has no end.
    "CREATE TABLE calendar (
        id         INTEGER PRIMARY KEY AUTOINCREMENT,
        account_id INTEGER NOT NULL,
        href       TEXT NOT NULL,
        name       TEXT NOT NULL,
        color      INTEGER,
        tag        TEXT,
        shown      INTEGER NOT NULL DEFAULT 1,
        UNIQUE (account_id, href)
    ) STRICT;
    CREATE TABLE event (
        id          INTEGER PRIMARY KEY AUTOINCREMENT,
        calendar_id INTEGER NOT NULL REFERENCES calendar (id) ON DELETE CASCADE,
        href        TEXT NOT NULL,
        tag         TEXT NOT NULL,
        raw         TEXT NOT NULL,
        first       INTEGER NOT NULL,
        last        INTEGER,
        UNIQUE (calendar_id, href)
    ) STRICT;
    CREATE INDEX event_days ON event (first, last);",
    // 1: an address book, and what is in it are contacts.
    "ALTER TABLE calendar ADD COLUMN kind INTEGER NOT NULL DEFAULT 0;",
    // The pictures of contacts; `wanted` while the one at `address` is still
    // to be fetched. Contacts that came without are fetched once more.
    "CREATE TABLE face (
        event_id INTEGER PRIMARY KEY REFERENCES event (id) ON DELETE CASCADE,
        address  TEXT,
        cut      TEXT,
        data     BLOB,
        wanted   INTEGER NOT NULL
    ) STRICT;
    UPDATE event SET tag = '' WHERE calendar_id IN (SELECT id FROM calendar WHERE kind = 1);
    UPDATE calendar SET tag = NULL WHERE kind = 1;",
    // Whether the user may put something into it; the server is asked anew
    // each time.
    "ALTER TABLE calendar ADD COLUMN writable INTEGER NOT NULL DEFAULT 1;",
];

/// Why the database did not do it.
#[derive(Debug)]
pub enum Broken {
    /// Another key, or no database.
    WrongKey,
    /// The library has no encryption.
    Open,
    /// Made by a newer NIWOE.
    Newer,
    Sqlite(rusqlite::Error),
}

impl std::fmt::Display for Broken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Broken::WrongKey => f.write_str("the key does not fit"),
            Broken::Open => f.write_str("SQLite has no encryption"),
            Broken::Newer => f.write_str("made by a newer version"),
            Broken::Sqlite(e) => e.fmt(f),
        }
    }
}

impl From<rusqlite::Error> for Broken {
    fn from(error: rusqlite::Error) -> Self {
        Broken::Sqlite(error)
    }
}

pub struct Store {
    conn: Connection,
}

impl Store {
    /// Open the database at `path`, or make it. The folder has to exist.
    pub fn open(path: &Path, key: &[u8; KEY_LEN]) -> Result<Store, Broken> {
        let mut conn = Connection::open(path)?;
        unlock(&conn, key)?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA foreign_keys = ON;
             PRAGMA temp_store = MEMORY;",
        )?;
        step_up(&mut conn, STEPS)?;
        let mut store = Store { conn };
        store.letters_after_break()?;
        store.forget_apart()?;
        Ok(store)
    }
}

/// Apply the key, and see that there is encryption and the key fits.
fn unlock(conn: &Connection, key: &[u8; KEY_LEN]) -> Result<(), Broken> {
    // Plain SQLite ignores `PRAGMA key` without a word. Only SQLCipher
    // answers `cipher_version`.
    match conn.pragma_query_value(None, "cipher_version", |row| row.get::<_, String>(0)) {
        Ok(version) if !version.is_empty() => {}
        Ok(_) | Err(rusqlite::Error::QueryReturnedNoRows) => return Err(Broken::Open),
        Err(other) => return Err(other.into()),
    }
    // As x'..' the key is taken as it is: it is random, not a password that
    // would have to be stretched.
    let mut raw = Zeroizing::new(String::with_capacity(KEY_LEN * 2 + 3));
    raw.push_str("x'");
    for byte in key {
        let _ = write!(raw, "{byte:02x}");
    }
    raw.push('\'');
    conn.pragma_update(None, "key", raw.as_str())?;
    // The key is only tried when the first page is read.
    let read = conn.query_row("SELECT count(*) FROM sqlite_master", [], |row| {
        row.get::<_, i64>(0)
    });
    match read {
        Ok(_) => Ok(()),
        Err(rusqlite::Error::SqliteFailure(e, _)) if e.code == ErrorCode::NotADatabase => {
            Err(Broken::WrongKey)
        }
        Err(other) => Err(other.into()),
    }
}

fn step_up(conn: &mut Connection, steps: &[&str]) -> Result<(), Broken> {
    let taken: u32 = conn.pragma_query_value(None, "user_version", |row| row.get(0))?;
    let taken = taken as usize;
    if taken > steps.len() {
        return Err(Broken::Newer);
    }
    for (i, sql) in steps.iter().enumerate().skip(taken) {
        let tx = conn.transaction()?;
        tx.execute_batch(sql)?;
        tx.pragma_update(None, "user_version", (i + 1) as u32)?;
        tx.commit()?;
    }
    Ok(())
}
