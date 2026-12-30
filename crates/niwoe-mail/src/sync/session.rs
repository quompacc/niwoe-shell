//! From logging in to the end of the connection.

use std::convert::Infallible;
use std::sync::PoisonError;
use std::time::Duration;

use async_imap::imap_proto::{MailboxDatum, Response};
use tokio::time::{sleep_until, Instant};

use super::serve::answer_offline;
use super::*;
use crate::net::folders;
use crate::net::tls::{within, TIMEOUT};
use crate::net::Role;
use crate::store::Broken;

impl Engine {
    /// While offline: answers requests with `Offline` until `pause` is over
    /// or a retry is asked for. `false` once the channel is closed.
    pub(super) async fn wait(&mut self, pause: Option<Duration>) -> bool {
        for command in self.pending.drain(..) {
            answer_offline(command);
        }
        let deadline = pause.map(|p| Instant::now() + p);
        loop {
            let command = match deadline {
                Some(deadline) => tokio::select! {
                    command = self.commands.recv() => command,
                    () = sleep_until(deadline) => return true,
                },
                None => self.commands.recv().await,
            };
            match command {
                None => return false,
                Some(Command::Retry) => return true,
                Some(other) => answer_offline(other),
            }
        }
    }

    pub(super) async fn connect<C: Connector>(
        &mut self,
        connector: &C,
    ) -> Result<Conn<C::Io>, Trouble> {
        // The keyring is asked on a thread: it may wait for the user.
        let ask = self.login.password.clone();
        let password = tokio::task::spawn_blocking(move || ask()).await;
        // Without a password the server is not even bothered.
        let password = password.ok().flatten().ok_or(Trouble::Network)?;
        let client = connector.connect().await?;
        let mut session = imap::log_in(client, &self.login.server.user, &password).await?;
        drop(password);

        session.get_mut().allow(CAP_SMALL);
        let can = within(TIMEOUT, session.capabilities()).await?;
        let can = can.map_err(|e| imap::trouble(&e))?;
        let idle = can.has_str("IDLE");
        let (can_move, uidplus) = (can.has_str("MOVE"), can.has_str("UIDPLUS"));
        if can.has_str("CONDSTORE") && can.has_str("ENABLE") {
            // EXAMINE then tells whether anything changed at all. After a no
            // all flags are compared.
            let enable = session.run_command_and_check_ok("ENABLE CONDSTORE");
            let _ = within(TIMEOUT, enable).await?;
        }
        Ok(Conn {
            session,
            idle,
            can_move,
            uidplus,
            selected: None,
            changing: false,
            news: false,
        })
    }

    pub(super) async fn session<S: Io>(&mut self, mut conn: Conn<S>) -> Stop {
        let stop = match self.serve_session(&mut conn).await {
            Err(stop) => stop,
            Ok(never) => match never {},
        };
        if matches!(stop, Stop::Shutdown) {
            // Best effort; the connection is dropped anyway.
            conn.allow(CAP_SMALL);
            let _ = within(TIMEOUT, conn.session.logout()).await;
        }
        stop
    }

    async fn serve_session<S: Io>(&mut self, conn: &mut Conn<S>) -> Result<Infallible, Stop> {
        self.refresh_folders(conn).await?;
        let mut folders = self.db(|s| s.folders(self.account))?;
        let new = |f: &Folder| {
            let state = self.db(|s| s.folder_sync(f.id)).ok().flatten();
            state.is_some_and(|s| s.uidnext.is_none())
        };
        self.first_sync = folders.iter().any(new).then_some(0);
        self.status(Connection::Connected);
        for folder in &folders {
            self.poll_commands(conn).await?;
            self.push(conn).await?;
            self.sync_folder(conn, folder).await?;
            if is_inbox(folder) {
                self.prefetch(conn, folder).await?;
            }
        }
        if self.first_sync.take().is_some() {
            self.status(Connection::Connected);
        }

        let mut next_check = Instant::now() + FOLDER_CHECK;
        loop {
            while let Some(command) = self.pending.pop_front() {
                self.serve(conn, command).await?;
            }
            self.push(conn).await?;
            let inbox = folders.iter().find(|f| is_inbox(f)).cloned();
            let wake = match conn.idle {
                true => next_check,
                false => next_check.min(Instant::now() + POLL),
            };
            let (command, changed) = match &inbox {
                Some(inbox) if conn.idle => self.idle(conn, inbox, wake).await?,
                _ => (self.sleep(wake).await?, false),
            };
            if let Some(command) = command {
                self.serve(conn, command).await?;
            }
            if let Some(inbox) = &inbox {
                if changed || (!conn.idle && Instant::now() >= wake) {
                    self.sync_folder(conn, inbox).await?;
                    self.prefetch(conn, inbox).await?;
                }
            }
            if Instant::now() >= next_check {
                self.refresh_folders(conn).await?;
                folders = self.db(|s| s.folders(self.account))?;
                self.check_folders(conn, &folders).await?;
                next_check = Instant::now() + FOLDER_CHECK;
            }
        }
    }

    /// Waits for a command or the deadline (without IDLE).
    pub(super) async fn sleep(&mut self, until: Instant) -> Result<Option<Command>, Stop> {
        tokio::select! {
            command = self.commands.recv() => command.map(Some).ok_or(Stop::Shutdown),
            () = sleep_until(until) => Ok(None),
        }
    }

    /// Which folders there are.
    async fn refresh_folders<S: Io>(&mut self, conn: &mut Conn<S>) -> Result<(), Stop> {
        let mut there = Vec::new();
        let list = "LIST \"\" \"*\"";
        let whole = self
            .command(conn, list, CAP_LIST, TIMEOUT, |response| {
                let Response::MailboxData(MailboxDatum::List(data)) = response else {
                    return false;
                };
                if there.len() < folders::MOST {
                    let between = data.delimiter.as_deref();
                    there.extend(folders::folder(&data.name, between, &data.name_attributes));
                }
                true
            })
            .await?;
        folders::one_each(&mut there);
        folders::by_name(&mut there);
        // Half a list, or one without an inbox, would take the mail of the
        // missing folders along.
        if !whole || !there.iter().any(|f| f.role == Some(Role::Inbox)) {
            self.problem(Problem::Refused);
            return Ok(());
        }
        self.db(|s| s.set_folders(self.account, &there))?;
        self.events.as_ref()(Event::Folders);
        Ok(())
    }

    pub(super) fn status(&self, connection: Connection) {
        self.events.as_ref()(Event::Status {
            connection,
            first_sync: self.first_sync,
        });
    }

    pub(super) fn problem(&self, problem: Problem) {
        self.events.as_ref()(Event::Problem(problem));
    }

    pub(super) fn mark(&self, changes: &mut Changes, folder: &Folder) {
        if !changes.folders.contains(&folder.id) {
            changes.folders.push(folder.id);
        }
        changes.inbox |= is_inbox(folder);
    }

    pub(super) fn emit(&self, changes: Changes) {
        if changes != Changes::default() {
            self.events.as_ref()(Event::Changed(changes));
        }
    }

    pub(super) fn db<T>(&self, f: impl FnOnce(&mut Store) -> Result<T, Broken>) -> Result<T, Stop> {
        let mut store = self.store.lock().unwrap_or_else(PoisonError::into_inner);
        f(&mut store).map_err(|_| Stop::Failed(Problem::Store))
    }
}
