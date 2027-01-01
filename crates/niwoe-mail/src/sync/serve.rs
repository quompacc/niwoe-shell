//! What the window asks for, and what is fetched ahead.

use std::time::Duration;

use super::time::now;
use super::*;
use crate::mime;

impl Engine {
    /// Serves requests that arrived meanwhile: bodies right away (the user
    /// waits for them), the rest after the current sync step.
    pub(super) async fn poll_commands<S: Io>(&mut self, conn: &mut Conn<S>) -> Result<(), Stop> {
        loop {
            match self.commands.try_recv() {
                Ok(Command::FetchBody { message_id, reply }) => {
                    self.serve_body(conn, message_id, reply).await?;
                }
                Ok(other) => self.pending.push_back(other),
                Err(mpsc::error::TryRecvError::Empty) => return Ok(()),
                Err(mpsc::error::TryRecvError::Disconnected) => return Err(Stop::Shutdown),
            }
        }
    }

    pub(super) async fn serve<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        command: Command,
    ) -> Result<(), Stop> {
        match command {
            Command::FetchBody { message_id, reply } => {
                self.serve_body(conn, message_id, reply).await
            }
            Command::LoadOlder { folder_id, reply } => {
                match self.load_older(conn, folder_id).await {
                    Ok(result) => {
                        let _ = reply.send(result);
                        Ok(())
                    }
                    Err(stop) => {
                        let _ = reply.send(Err(FetchError::Failed));
                        Err(stop)
                    }
                }
            }
            Command::Search {
                folders,
                words,
                reply,
            } => {
                let found = self.look_for(conn, &folders, &words, &reply).await;
                let (answer, stop) = match found {
                    Ok(found) => (Ok(found), Ok(())),
                    Err(stop) => (Err(FetchError::Failed), Err(stop)),
                };
                let _ = reply.send(answer);
                stop
            }
            // Connected already; changes go out after every command.
            Command::Push | Command::Retry => Ok(()),
        }
    }

    async fn serve_body<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        message_id: i64,
        reply: oneshot::Sender<Result<(), FetchError>>,
    ) -> Result<(), Stop> {
        match self.fetch_body(conn, message_id).await {
            Ok(result) => {
                let _ = reply.send(result);
                Ok(())
            }
            Err(stop) => {
                let _ = reply.send(Err(FetchError::Failed));
                Err(stop)
            }
        }
    }

    /// Fetches and caches one body with `BODY.PEEK[]` (leaves `\Seen` alone).
    async fn fetch_body<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        message_id: i64,
    ) -> Result<Result<(), FetchError>, Stop> {
        let Some(row) = self.db(|s| s.message(message_id))? else {
            return Ok(Err(FetchError::NotFound));
        };
        if row.account != self.account {
            return Ok(Err(FetchError::NotFound));
        }
        if row.has_body {
            return Ok(Ok(()));
        }
        if row.message.size > MAX_BODY {
            return Ok(Err(FetchError::TooLarge));
        }
        let Some(folder) = self.db(|s| s.folder(row.folder_id))? else {
            return Ok(Err(FetchError::NotFound));
        };
        let size = row.message.size as usize;
        let limit = Duration::from_secs(60 + size as u64 / (32 * 1024));
        let uid = row.message.uid;
        let query = "(UID BODY.PEEK[])";
        let Some(fetched) = self
            .fetch(
                conn,
                &folder,
                &uid.to_string(),
                query,
                size + CAP_SMALL,
                limit,
            )
            .await?
        else {
            return Ok(Err(FetchError::Failed));
        };
        let Some(raw) = fetched
            .into_iter()
            .find(|f| f.uid == Some(uid))
            .and_then(|f| f.body)
        else {
            return Ok(Err(FetchError::NotFound));
        };
        if raw.len() > MAX_BODY as usize {
            return Ok(Err(FetchError::TooLarge));
        }
        // Not here, where all accounts and the window wait.
        let read = tokio::task::spawn_blocking(move || {
            let texts = mime::texts(&raw);
            (raw, texts)
        });
        let Ok((raw, texts)) = read.await else {
            return Ok(Err(FetchError::Failed));
        };
        if !self.db(|s| s.save_body(message_id, &raw, &texts, now(), BODY_BUDGET))? {
            return Ok(Err(FetchError::NotFound));
        }
        let mut changes = Changes::default();
        self.mark(&mut changes, &folder);
        changes.bodies.push(message_id);
        self.emit(changes);
        Ok(Ok(()))
    }

    /// The next older messages below the cached window.
    async fn load_older<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folder_id: i64,
    ) -> Result<Result<u32, FetchError>, Stop> {
        let folder = match self.db(|s| s.folder(folder_id))? {
            Some(f) if f.account == self.account => f,
            _ => return Ok(Err(FetchError::NotFound)),
        };
        let Some(state) = self.db(|s| s.folder_sync(folder_id))? else {
            return Ok(Err(FetchError::NotFound));
        };
        if state.complete {
            return Ok(Ok(0));
        }
        if state.uidnext.is_none() {
            // The first sync of the folder has not run yet.
            self.sync_folder(conn, &folder).await?;
        }
        let Some(mut state) = self.db(|s| s.folder_sync(folder_id))? else {
            return Ok(Err(FetchError::NotFound));
        };
        let lowest = state
            .lowest_uid
            .unwrap_or(state.highest_uid.saturating_add(1));
        let mut older = Vec::new();
        if lowest > 1 {
            let below = lowest - 1;
            let query = format!("UID 1:{below}");
            let Some(found) = self.search(conn, &folder, &query).await? else {
                return Ok(Err(FetchError::Failed));
            };
            older = found.into_iter().filter(|&uid| uid < lowest).collect();
        }
        older.sort_unstable_by(|a, b| b.cmp(a));
        let rest = older.len().saturating_sub(OLDER_BATCH);
        older.truncate(OLDER_BATCH);
        self.fetch_headers(conn, &folder, &older, false).await?;
        if let Some(&oldest) = older.last() {
            state.lowest_uid = Some(oldest);
        }
        state.complete = rest == 0;
        self.count_older(conn, &folder, &mut state).await?;
        self.db(|s| s.set_folder_sync(folder_id, &state))?;
        let mut changes = Changes::default();
        self.mark(&mut changes, &folder);
        self.emit(changes);
        Ok(Ok(u32::try_from(older.len()).unwrap_or(u32::MAX)))
    }

    /// Fetches the bodies of the newest small inbox messages ahead.
    pub(super) async fn prefetch<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        inbox: &Folder,
    ) -> Result<usize, Stop> {
        let candidates =
            self.db(|s| s.prefetch_candidates(inbox.id, PREFETCH_COUNT, PREFETCH_MAX))?;
        let mut fetched = 0;
        for candidate in candidates {
            self.poll_commands(conn).await?;
            // A message that vanished meanwhile is no reason to stop.
            if self.fetch_body(conn, candidate.id).await?.is_ok() {
                fetched += 1;
            }
        }
        Ok(fetched)
    }
}

pub(super) fn answer_offline(command: Command) {
    match command {
        Command::FetchBody { reply, .. } => {
            let _ = reply.send(Err(FetchError::Offline));
        }
        Command::LoadOlder { reply, .. } => {
            let _ = reply.send(Err(FetchError::Offline));
        }
        Command::Search { reply, .. } => {
            let _ = reply.send(Err(FetchError::Offline));
        }
        // Changes go out with the next connection.
        Command::Push | Command::Retry => {}
    }
}
