//! Waiting for news of the inbox.

use async_imap::imap_proto::{MailboxDatum, Response, Status};
use async_imap::types::UnsolicitedResponse;
use tokio::time::{sleep_until, Instant};

use super::wire::{failed, io_stop, net_stop, LOST};
use super::*;
use crate::net::tls::{within, TIMEOUT};

impl Engine {
    /// IDLE on the inbox until something changes, a command arrives or
    /// `until` passes. IDLE is implemented here instead of using
    /// `async-imap`'s extension, which panics on some server answers.
    pub(super) async fn idle<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        inbox: &Folder,
        until: Instant,
    ) -> Result<(Option<Command>, bool), Stop> {
        if conn.selected != Some(inbox.id) {
            // Reopening the inbox is a sync step of its own: mail that came
            // in since the last one would not be announced in the IDLE.
            self.sync_folder(conn, inbox).await?;
            if conn.selected != Some(inbox.id) {
                return Ok((self.sleep(until).await?, false));
            }
        }
        // News that arrived during earlier commands.
        let mut changed = std::mem::take(&mut conn.news);
        while let Ok(response) = conn.session.unsolicited_responses.try_recv() {
            changed |= match response {
                UnsolicitedResponse::Exists(_) | UnsolicitedResponse::Expunge(_) => true,
                UnsolicitedResponse::Other(data) => is_change(data.parsed()),
                _ => false,
            };
        }
        if changed {
            return Ok((None, true));
        }

        conn.allow(CAP_SMALL);
        let tag = within(TIMEOUT, conn.session.run_command("IDLE"))
            .await
            .map_err(net_stop)?
            .map_err(|e| failed(&e))?;
        loop {
            let response = within(TIMEOUT, conn.session.read_response())
                .await
                .map_err(net_stop)?
                .map_err(|e| io_stop(&e))?
                .ok_or(LOST)?;
            match response.parsed() {
                Response::Continue(_) => break,
                Response::Done { tag: done, .. } if *done == tag => {
                    // The server refused: ask it now and then instead.
                    conn.idle = false;
                    return Ok((None, true));
                }
                other => changed |= is_change(other),
            }
        }

        let mut command = None;
        let mut shutdown = false;
        while !changed {
            enum Woke<R> {
                Response(R),
                Command(Option<Command>),
                Timeout,
            }
            let woke = tokio::select! {
                response = conn.session.read_response() => Woke::Response(response),
                received = self.commands.recv() => Woke::Command(received),
                () = sleep_until(until) => Woke::Timeout,
            };
            match woke {
                Woke::Response(response) => {
                    let response = response.map_err(|e| io_stop(&e))?.ok_or(LOST)?;
                    // Keep-alives must not use up the allowance.
                    conn.allow(CAP_SMALL);
                    match response.parsed() {
                        Response::Done { tag: done, .. } if *done == tag => {
                            // The server ended the IDLE itself.
                            return Ok((None, true));
                        }
                        other => changed = is_change(other),
                    }
                }
                Woke::Command(Some(received)) => {
                    command = Some(received);
                    break;
                }
                Woke::Command(None) => {
                    shutdown = true;
                    break;
                }
                Woke::Timeout => break,
            }
        }

        within(TIMEOUT, conn.session.run_command_untagged("DONE"))
            .await
            .map_err(net_stop)?
            .map_err(|e| failed(&e))?;
        loop {
            let response = within(TIMEOUT, conn.session.read_response())
                .await
                .map_err(net_stop)?
                .map_err(|e| io_stop(&e))?
                .ok_or(LOST)?;
            match response.parsed() {
                Response::Done {
                    tag: done, status, ..
                } if *done == tag => {
                    if *status != Status::Ok {
                        return Err(Stop::Failed(Problem::Refused));
                    }
                    break;
                }
                other => changed |= is_change(other),
            }
        }
        if shutdown {
            return Err(Stop::Shutdown);
        }
        Ok((command, changed))
    }
}

/// An untagged response that means the open folder changed.
pub(super) fn is_change(response: &Response<'_>) -> bool {
    matches!(
        response,
        Response::MailboxData(MailboxDatum::Exists(_) | MailboxDatum::Recent(_))
            | Response::Expunge(_)
            | Response::Vanished { .. }
            | Response::Fetch(..)
    )
}
