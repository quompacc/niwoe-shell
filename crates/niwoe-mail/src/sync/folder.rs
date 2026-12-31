//! Bringing one folder up to date.

use std::collections::HashSet;
use std::time::Duration;

use async_imap::imap_proto::Response;
use async_imap::types::Mailbox;

use super::entry::{fetched, header_message, Fetched};
use super::time::{imap_date, now, uid_set};
use super::wire::{self, net_stop, refused_or_stop};
use super::*;
use crate::net::tls::{within, TIMEOUT};
use crate::store::{FolderSync, MessageFlags, NewMessage};

impl Engine {
    /// Brings the cached headers and flags of one folder up to date.
    pub(super) async fn sync_folder<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folder: &Folder,
    ) -> Result<(), Stop> {
        let Some(mailbox) = self.examine(conn, folder).await? else {
            return Ok(());
        };
        let Some(uidvalidity) = mailbox.uid_validity else {
            // Without UIDs nothing can be cached reliably.
            self.problem(Problem::Refused);
            return Ok(());
        };
        let Some(mut state) = self.db(|s| s.folder_sync(folder.id))? else {
            return Ok(());
        };
        let mut changes = Changes::default();
        if state.uidvalidity != Some(uidvalidity) {
            // The server renumbered the folder: the cached UIDs mean
            // nothing any more (RFC 3501 2.3.1.1).
            if state.uidvalidity.is_some() {
                self.mark(&mut changes, folder);
            }
            self.db(|s| s.reset_folder(folder.id, uidvalidity))?;
            state = FolderSync {
                uidvalidity: Some(uidvalidity),
                ..FolderSync::default()
            };
        }
        let modseq = mailbox.highest_modseq;
        // Mail above this came since it was looked last, however long ago.
        let known = state.uidnext.map(|_| state.highest_uid);
        let done = if state.uidnext.is_none() {
            self.initial_sync(conn, folder, &mailbox, &mut state)
                .await?
        } else if modseq.is_none() || state.highest_modseq != modseq {
            self.incremental_sync(conn, folder, &mailbox, &mut state, &mut changes)
                .await?
        } else {
            true
        };
        if done && (modseq.is_none() || state.highest_modseq != modseq) {
            let before = state.unread_older;
            self.count_older(conn, folder, &mut state).await?;
            if state.unread_older != before {
                self.mark(&mut changes, folder);
            }
        }
        if !done {
            self.emit(changes);
            // A step was refused; the state stays as it was, so the next
            // round repeats it.
            return Ok(());
        }
        state.uidnext = Some(
            mailbox
                .uid_next
                .unwrap_or(state.highest_uid.saturating_add(1)),
        );
        state.exists = Some(mailbox.exists);
        state.highest_modseq = modseq;
        self.db(|s| s.set_folder_sync(folder.id, &state))?;
        self.emit(changes);
        if let Some(above) = known.filter(|&k| is_inbox(folder) && k < state.highest_uid) {
            let folder = folder.id;
            self.events.as_ref()(Event::Arrived { folder, above });
        }
        Ok(())
    }

    /// How many are unread among those that are not here.
    pub(super) async fn count_older<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folder: &Folder,
        state: &mut FolderSync,
    ) -> Result<(), Stop> {
        let below = state.lowest_uid.map_or(state.highest_uid, |low| low - 1);
        if state.complete || below == 0 {
            state.unread_older = 0;
            return Ok(());
        }
        let unread = format!("UID 1:{below} UNSEEN");
        if let Some(found) = self.search(conn, folder, &unread).await? {
            state.unread_older = u32::try_from(found.len()).unwrap_or(u32::MAX);
        }
        Ok(())
    }

    /// The newest messages of the last days, and everything with a higher
    /// UID than the oldest of them. `false` if the server refused a step.
    async fn initial_sync<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folder: &Folder,
        mailbox: &Mailbox,
        state: &mut FolderSync,
    ) -> Result<bool, Stop> {
        let since = imap_date(now() - INITIAL_DAYS * 86_400);
        let Some(window) = self.search(conn, folder, &format!("SINCE {since}")).await? else {
            return Ok(false);
        };
        let mut uids: Vec<u32> = match window.iter().min() {
            Some(&lowest) => {
                let Some(all) = self
                    .search(conn, folder, &format!("UID {lowest}:*"))
                    .await?
                else {
                    return Ok(false);
                };
                all.into_iter().filter(|&uid| uid >= lowest).collect()
            }
            None => Vec::new(),
        };
        uids.sort_unstable_by(|a, b| b.cmp(a));
        // A sync that broke off earlier left some of them cached.
        let cached: HashSet<u32> = self
            .db(|s| s.cached_uids(folder.id, 0))?
            .into_iter()
            .collect();
        let missing: Vec<u32> = uids
            .iter()
            .copied()
            .filter(|u| !cached.contains(u))
            .collect();
        self.fetch_headers(conn, folder, &missing, false).await?;

        state.lowest_uid = uids.last().copied();
        let above = mailbox.uid_next.map_or(0, |n| n.saturating_sub(1));
        state.highest_uid = uids.first().copied().unwrap_or(0).max(above);
        if state.highest_uid == 0 && mailbox.uid_next.is_none() && mailbox.exists > 0 {
            // No UIDNEXT and nothing recent: new mail starts above the
            // highest UID there is.
            let Some(all) = self.search(conn, folder, "ALL").await? else {
                return Ok(false);
            };
            state.highest_uid = all.into_iter().max().unwrap_or(0);
        }
        state.complete = uids.len() >= mailbox.exists as usize;
        Ok(true)
    }

    /// New messages, changed flags, removed messages. `false` if the server
    /// refused a step.
    async fn incremental_sync<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folder: &Folder,
        mailbox: &Mailbox,
        state: &mut FolderSync,
        changes: &mut Changes,
    ) -> Result<bool, Stop> {
        let highest = state.highest_uid;
        let mut new = Vec::new();
        if mailbox
            .uid_next
            .is_none_or(|next| next > highest.saturating_add(1))
        {
            let from = highest.saturating_add(1);
            let Some(found) = self.search(conn, folder, &format!("UID {from}:*")).await? else {
                return Ok(false);
            };
            // `n:*` always matches the last message, even below n.
            new = found.into_iter().filter(|&uid| uid > highest).collect();
        }
        new.sort_unstable_by(|a, b| b.cmp(a));
        if let Some(&newest) = new.first() {
            self.fetch_headers(conn, folder, &new, false).await?;
            state.highest_uid = newest;
            if state.lowest_uid.is_none() {
                state.lowest_uid = new.last().copied();
            }
        }

        let Some(lowest) = state.lowest_uid else {
            return Ok(true);
        };
        // Flags of the cached window: only the changed ones with CONDSTORE.
        let query = match (mailbox.highest_modseq, state.highest_modseq) {
            (Some(_), Some(old)) => format!("(UID FLAGS) (CHANGEDSINCE {old})"),
            _ => "(UID FLAGS)".to_owned(),
        };
        let Some(fetched) = self
            .fetch(
                conn,
                folder,
                &format!("{lowest}:*"),
                &query,
                CAP_BATCH,
                BATCH_TIMEOUT,
            )
            .await?
        else {
            return Ok(false);
        };
        let flags: Vec<(u32, MessageFlags)> = fetched
            .iter()
            .filter_map(|f| Some((f.uid?, f.flags)))
            .filter(|(uid, _)| *uid >= lowest)
            .collect();
        if self.db(|s| s.set_flags(folder.id, &flags))? > 0 {
            self.mark(changes, folder);
        }

        // Something was removed if the count does not add up.
        let expected = state.exists.unwrap_or(0) as usize + new.len();
        if mailbox.exists as usize != expected {
            let Some(on_server) = self
                .search(conn, folder, &format!("UID {lowest}:*"))
                .await?
            else {
                return Ok(false);
            };
            let on_server: HashSet<u32> = on_server.into_iter().collect();
            let gone: Vec<u32> = self
                .db(|s| s.cached_uids(folder.id, lowest))?
                .into_iter()
                .filter(|uid| !on_server.contains(uid))
                .collect();
            if self.db(|s| s.delete_messages(folder.id, &gone))? > 0 {
                self.mark(changes, folder);
            }
        }
        Ok(true)
    }

    /// Fetches and stores headers, `uids` in the order given (newest
    /// first), in batches; `apart` from the lists when a search found them.
    /// Requests are served between batches.
    pub(super) async fn fetch_headers<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folder: &Folder,
        uids: &[u32],
        apart: bool,
    ) -> Result<(), Stop> {
        for chunk in uids.chunks(BATCH) {
            self.poll_commands(conn).await?;
            let query = if self.no_bodystructure {
                format!("(UID FLAGS INTERNALDATE RFC822.SIZE {HEADER_FIELDS})")
            } else {
                format!("(UID FLAGS INTERNALDATE RFC822.SIZE BODYSTRUCTURE {HEADER_FIELDS})")
            };
            let fetched = match self
                .fetch(
                    conn,
                    folder,
                    &uid_set(chunk),
                    &query,
                    CAP_BATCH,
                    BATCH_TIMEOUT,
                )
                .await
            {
                Err(Stop::Failed(Problem::Malformed)) if !self.no_bodystructure => {
                    // imap-proto rejects some unusual BODYSTRUCTUREs; the
                    // stream is stuck after that, so reconnect without it.
                    self.no_bodystructure = true;
                    return Err(Stop::Failed(Problem::Malformed));
                }
                other => other?.unwrap_or_default(),
            };
            let messages: Vec<NewMessage> = fetched
                .iter()
                .filter(|f| f.uid.is_some_and(|uid| chunk.contains(&uid)))
                .filter_map(|f| header_message(f, self.verdicts))
                .collect();
            let new = self.db(|s| match apart {
                true => s.save_apart(self.account, folder.id, &messages),
                false => s.save_messages(self.account, folder.id, &messages),
            })?;
            if let Some(count) = self.first_sync.as_mut() {
                *count = count.saturating_add(u32::try_from(new).unwrap_or(u32::MAX));
                self.status(Connection::Connected);
            }
            let mut changes = Changes::default();
            self.mark(&mut changes, folder);
            self.emit(changes);
        }
        Ok(())
    }

    /// Checks the other folders with STATUS and syncs those that changed.
    pub(super) async fn check_folders<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folders: &[Folder],
    ) -> Result<(), Stop> {
        for folder in folders {
            if is_inbox(folder) {
                continue;
            }
            self.poll_commands(conn).await?;
            let Some(state) = self.db(|s| s.folder_sync(folder.id))? else {
                continue;
            };
            let items = if state.highest_modseq.is_some() {
                "(MESSAGES UIDNEXT UIDVALIDITY UNSEEN HIGHESTMODSEQ)"
            } else {
                "(MESSAGES UIDNEXT UIDVALIDITY UNSEEN)"
            };
            conn.allow(CAP_SMALL);
            let status = match within(TIMEOUT, conn.session.status(&folder.path, items))
                .await
                .map_err(net_stop)?
            {
                Ok(status) => status,
                Err(e) => {
                    refused_or_stop(&e)?;
                    self.problem(Problem::Refused);
                    continue;
                }
            };
            let changed = state.uidvalidity != status.uid_validity
                || state.uidnext != status.uid_next
                || state.exists != Some(status.exists)
                || match status.highest_modseq {
                    Some(modseq) => state.highest_modseq != Some(modseq),
                    None => state.unseen != status.unseen,
                };
            if changed {
                self.sync_folder(conn, folder).await?;
                let state = self.db(|s| s.folder_sync(folder.id))?;
                if let (None, Some(mut state)) = (status.highest_modseq, state) {
                    state.unseen = status.unseen;
                    self.db(|s| s.set_folder_sync(folder.id, &state))?;
                }
            }
        }
        Ok(())
    }

    /// EXAMINE (read-only). `None` if the server refuses the folder.
    pub(super) async fn examine<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folder: &Folder,
    ) -> Result<Option<Mailbox>, Stop> {
        conn.allow(CAP_SMALL);
        // A failed EXAMINE closes the open folder, too.
        conn.selected = None;
        conn.changing = false;
        match within(TIMEOUT, conn.session.examine(&folder.path))
            .await
            .map_err(net_stop)?
        {
            Ok(mailbox) => {
                conn.selected = Some(folder.id);
                Ok(Some(mailbox))
            }
            Err(e) => {
                refused_or_stop(&e)?;
                self.problem(Problem::Refused);
                Ok(None)
            }
        }
    }

    /// Opens the folder unless it is open; `false` if refused.
    async fn ensure_selected<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folder: &Folder,
    ) -> Result<bool, Stop> {
        if conn.selected == Some(folder.id) {
            return Ok(true);
        }
        Ok(self.examine(conn, folder).await?.is_some())
    }

    /// `UID SEARCH` in the folder; `None` if the server refused.
    pub(super) async fn search<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folder: &Folder,
        query: &str,
    ) -> Result<Option<Vec<u32>>, Stop> {
        if !self.ensure_selected(conn, folder).await? {
            return Ok(None);
        }
        let mut uids = Vec::new();
        let command = format!("UID SEARCH {query}");
        let ok = self
            .command(conn, &command, CAP_BATCH, BATCH_TIMEOUT, |response| {
                let found = wire::found(response);
                uids.extend_from_slice(found.unwrap_or_default());
                found.is_some()
            })
            .await?;
        Ok(ok.then_some(uids))
    }

    /// `UID FETCH` in the folder; `None` if the server refused (Gmail
    /// answers NO when some of the messages are gone; the rest is skipped
    /// this round).
    pub(super) async fn fetch<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folder: &Folder,
        set: &str,
        query: &str,
        cap: usize,
        limit: Duration,
    ) -> Result<Option<Vec<Fetched>>, Stop> {
        if !self.ensure_selected(conn, folder).await? {
            return Ok(None);
        }
        let mut out = Vec::new();
        let command = format!("UID FETCH {set} {query}");
        let ok = self
            .command(conn, &command, cap, limit, |response| match response {
                Response::Fetch(_, attributes) => {
                    out.push(fetched(attributes));
                    true
                }
                _ => false,
            })
            .await?;
        Ok(ok.then_some(out))
    }

    /// Sends one command and reads up to its tagged answer, handing every
    /// untagged response to `each` (which says whether it was one of the
    /// expected ones). `Ok(false)` if the server answered NO or BAD.
    ///
    /// Written here instead of using `async-imap`'s helpers for SEARCH,
    /// FETCH and LIST: those end silently when the connection breaks and
    /// ignore a NO, so a cut-off answer would look complete.
    pub(super) async fn command<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        command: &str,
        cap: usize,
        limit: Duration,
        each: impl FnMut(&Response<'_>) -> bool,
    ) -> Result<bool, Stop> {
        let ok = wire::exchange(conn, command, cap, limit, each).await?;
        if !ok {
            self.problem(Problem::Refused);
        }
        Ok(ok)
    }
}
