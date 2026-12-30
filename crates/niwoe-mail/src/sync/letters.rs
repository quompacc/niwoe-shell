//! Sending what was written, and a copy of it to the sent mail.

use std::time::Duration;

use super::*;
use crate::net::tls::TIMEOUT;
use crate::net::{Refusal, Role, Went};
use crate::store::Stage;

/// So often a copy is tried; the letter itself is out by then.
const TRIES: u32 = 5;

/// Providers that keep what goes out over their server by themselves.
fn keeps_copies(host: &str) -> bool {
    matches!(
        host,
        "smtp.gmail.com" | "smtp.office365.com" | "smtp-mail.outlook.com"
    )
}

impl Engine {
    pub(super) async fn send_letters<S: Io>(&mut self, conn: &mut Conn<S>) -> Result<(), Stop> {
        while let Some(letter) = self.db(|s| s.next_letter(self.account))? {
            self.events.as_ref()(Event::Letters);
            let ask = self.login.password.clone();
            let password = tokio::task::spawn_blocking(move || ask()).await;
            let went = match password.ok().flatten() {
                Some(password) => (self.login.send)(password, letter.mail).await,
                None => Went::Not(Refusal::Net(Trouble::Rejected)),
            };
            let (stage, why) = match went {
                Went::Out if keeps_copies(&self.login.outgoing) => {
                    self.db(|s| s.letter_done(letter.id))?;
                    self.events.as_ref()(Event::Letters);
                    continue;
                }
                Went::Out => (Stage::Sent, ""),
                Went::Unsure => (Stage::Unsure, ""),
                Went::Not(why) => (Stage::Failed, why.word()),
            };
            self.db(|s| s.letter_is(letter.id, stage, why))?;
            self.events.as_ref()(Event::Letters);
        }
        self.copy_letters(conn).await
    }

    async fn copy_letters<S: Io>(&mut self, conn: &mut Conn<S>) -> Result<(), Stop> {
        let folders = self.db(|s| s.folders(self.account))?;
        let sent = folders.into_iter().find(|f| f.role == Some(Role::Sent));
        while let Some(letter) = self.db(|s| s.next_copy(self.account))? {
            let place = sent.as_ref().filter(|_| letter.tries < TRIES);
            if let Some(sent) = place {
                // It may be there: some providers keep one by themselves, and
                // the connection may have broken after the last try.
                conn.selected = None;
                let query = format!("HEADER Message-ID {}", letter.mail.message_id);
                let there = self.search(conn, sent, &query).await?;
                if there.is_some_and(|found| found.is_empty()) {
                    let size = letter.mail.raw.len() as u64;
                    let limit = TIMEOUT * 4 + Duration::from_secs(size / 20_000);
                    if !wire::append(conn, &sent.path, &letter.mail.raw, limit).await? {
                        self.problem(Problem::Refused);
                    }
                }
                self.sync_folder(conn, sent).await?;
            }
            self.db(|s| s.letter_done(letter.id))?;
            self.events.as_ref()(Event::Letters);
        }
        Ok(())
    }
}
