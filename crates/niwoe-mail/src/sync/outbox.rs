//! Telling the server what the user changed.
//!
//! The only place where a mailbox is changed. The folder is opened with
//! SELECT for it, and only while it is open that way the list in
//! [`super::wire`] lets such a command out. Every one names a single mail by
//! its number, and the numbering is checked before.

use std::time::Duration;

use super::wire::{self, net_stop, refused_or_stop};
use super::*;
use crate::net::tls::{within, TIMEOUT};
use crate::store::{Change, Task};

/// Moving a large mail takes some servers a while.
const LIMIT: Duration = Duration::from_secs(60);
/// So often a change is sent when the connection breaks every time.
const TRIES: u32 = 5;

/// How it went.
enum Went {
    Done,
    /// The server said no.
    Refused,
    /// Marked as deleted, but still there: others are marked, too, and
    /// removing would take them along.
    Marked,
}

impl Engine {
    pub(super) async fn push<S: Io>(&mut self, conn: &mut Conn<S>) -> Result<(), Stop> {
        let mut filled: Vec<Folder> = Vec::new();
        let mut any = false;
        while let Some(task) = self.db(|s| s.next_task(self.account))? {
            any = true;
            self.db(|s| s.task_sent(&task))?;
            let went = match task.tries < TRIES && self.open(conn, &task).await? {
                true => self.carry_out(conn, &task).await?,
                false => Went::Refused,
            };
            if let (Change::Move(to), Went::Done | Went::Marked) = (task.change, &went) {
                let to = self.db(|s| s.folder(to))?;
                filled.extend(to.filter(|to| !filled.contains(to)));
            }
            match went {
                Went::Done => self.db(|s| s.task_done(&task))?,
                Went::Marked => self.db(|s| s.task_rests(&task))?,
                Went::Refused => {
                    // A folder that was numbered anew took its mails along.
                    if self.db(|s| s.message(task.message))?.is_some() {
                        self.db(|s| s.task_undone(&task))?;
                        self.events.as_ref()(Event::Undone(task.change));
                    }
                }
            }
            let mut changes = Changes::default();
            self.mark(&mut changes, &task.folder);
            self.emit(changes);
        }
        if any {
            // From here on only reading again.
            conn.changing = false;
            conn.selected = None;
        }
        for folder in filled {
            self.sync_folder(conn, &folder).await?;
        }
        self.send_letters(conn).await
    }

    /// Open the task's folder for changes. `false`: refused, or its mails
    /// have other numbers now.
    async fn open<S: Io>(&mut self, conn: &mut Conn<S>, task: &Task) -> Result<bool, Stop> {
        if conn.changing && conn.selected == Some(task.folder.id) {
            return Ok(true);
        }
        conn.allow(CAP_SMALL);
        conn.changing = false;
        conn.selected = None;
        let selected = within(TIMEOUT, conn.session.select(&task.folder.path)).await;
        let mailbox = match selected.map_err(net_stop)? {
            Ok(mailbox) => mailbox,
            Err(e) => {
                refused_or_stop(&e)?;
                return Ok(false);
            }
        };
        let known = self.db(|s| s.folder_sync(task.folder.id))?;
        if mailbox.uid_validity.is_none()
            || known.and_then(|k| k.uidvalidity) != mailbox.uid_validity
        {
            self.sync_folder(conn, &task.folder).await?;
            return Ok(false);
        }
        conn.changing = true;
        conn.selected = Some(task.folder.id);
        Ok(true)
    }

    async fn carry_out<S: Io>(&mut self, conn: &mut Conn<S>, task: &Task) -> Result<Went, Stop> {
        let uid = task.uid;
        let flag = |on: bool, flag: &str| {
            let sign = if on { '+' } else { '-' };
            format!("UID STORE {uid} {sign}FLAGS.SILENT ({flag})")
        };
        let to = match task.change {
            Change::Seen(on) => return tell(conn, &flag(on, "\\Seen")).await,
            Change::Flagged(on) => return tell(conn, &flag(on, "\\Flagged")).await,
            Change::Erase => return erase(conn, uid).await,
            Change::Move(to) => self.db(|s| s.folder(to))?,
        };
        let Some(to) = to.and_then(|to| wire::quoted(&to.path)) else {
            return Ok(Went::Refused);
        };
        if conn.can_move && !task.copied {
            return tell(conn, &format!("UID MOVE {uid} {to}")).await;
        }
        if !task.copied {
            if let Went::Refused = tell(conn, &format!("UID COPY {uid} {to}")).await? {
                return Ok(Went::Refused);
            }
            self.db(|s| s.task_copied(task))?;
        }
        erase(conn, uid).await
    }
}

async fn tell<S: Io>(conn: &mut Conn<S>, command: &str) -> Result<Went, Stop> {
    let agreed = wire::exchange(conn, command, CAP_SMALL, LIMIT, |_| false).await?;
    Ok(if agreed { Went::Done } else { Went::Refused })
}

/// Remove one mail and no other: EXPUNGE alone takes all that any program
/// marked as deleted.
async fn erase<S: Io>(conn: &mut Conn<S>, uid: u32) -> Result<Went, Stop> {
    let mark = format!("UID STORE {uid} +FLAGS.SILENT (\\Deleted)");
    if let Went::Refused = tell(conn, &mark).await? {
        return Ok(Went::Refused);
    }
    let removed = if conn.uidplus {
        tell(conn, &format!("UID EXPUNGE {uid}")).await?
    } else {
        let mut marked = Vec::new();
        let ask = "UID SEARCH DELETED";
        let known = wire::exchange(conn, ask, CAP_BATCH, LIMIT, |response| {
            let found = wire::found(response);
            marked.extend_from_slice(found.unwrap_or_default());
            found.is_some()
        });
        let known = known.await?;
        if !known || marked.iter().any(|other| *other != uid) {
            return Ok(Went::Marked);
        }
        tell(conn, "EXPUNGE").await?
    };
    if let Went::Refused = removed {
        let back = format!("UID STORE {uid} -FLAGS.SILENT (\\Deleted)");
        tell(conn, &back).await?;
    }
    Ok(removed)
}
