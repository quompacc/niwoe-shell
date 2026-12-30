//! A mail with all that is in it, fetched when it is not here yet.

use std::sync::{Arc, Mutex};

use tokio::sync::{mpsc, oneshot};

use super::{lock, News, Office};
use crate::desk::{self, Reading};
use crate::pictures;
use crate::store::{MessageRow, Store};
use crate::sync::{Command, FetchError};

impl Office {
    pub(super) fn read(&self, id: i64, pictures: bool) {
        let Some(open) = &self.open else { return };
        let (store, tell) = (open.store.clone(), self.tell.clone());
        let commands = self.commands(&store, id);
        tokio::spawn(async move {
            let read = read(&store, id, commands, pictures).await;
            tell(News::Read(id, read.map(Box::new)));
        });
    }

    /// The way to the connection of the account a mail is in.
    pub(super) fn commands(&self, store: &Mutex<Store>, id: i64) -> Option<mpsc::Sender<Command>> {
        let row = lock(store).message(id).ok().flatten()?;
        Some(self.lines.get(&row.account)?.commands.clone())
    }
}

async fn read(
    store: &Arc<Mutex<Store>>,
    id: i64,
    commands: Option<mpsc::Sender<Command>>,
    pictures: bool,
) -> Result<Reading, FetchError> {
    let (row, body) = whole(store, id, commands).await?;
    // A large one takes a while; the connections go on meanwhile.
    let made = tokio::task::spawn_blocking(move || {
        let mail = desk::reading(&row, &body, None);
        match &mail.web {
            Some(web) if pictures => desk::reading(&row, &body, Some(&pictures::load(&web.remote))),
            _ => mail,
        }
    })
    .await;
    made.map_err(|_| FetchError::Failed)
}

/// The mail `id`, fetched if it is not here yet.
pub(super) async fn whole(
    store: &Arc<Mutex<Store>>,
    id: i64,
    commands: Option<mpsc::Sender<Command>>,
) -> Result<(MessageRow, Vec<u8>), FetchError> {
    let here = || {
        let mut store = lock(store);
        let row = store.message(id).ok()?;
        let body = store.body(id, niwoe_sys::local_time::unix_now()).ok()?;
        Some((row, body))
    };
    let (row, mut body) = here().ok_or(FetchError::Failed)?;
    let row = row.ok_or(FetchError::NotFound)?;
    if body.is_none() {
        let (reply, answer) = oneshot::channel();
        let ask = Command::FetchBody {
            message_id: id,
            reply,
        };
        let commands = commands.ok_or(FetchError::Offline)?;
        commands.send(ask).await.map_err(|_| FetchError::Offline)?;
        answer.await.map_err(|_| FetchError::Failed)??;
        body = here().and_then(|(_, body)| body);
    }
    Ok((row, body.ok_or(FetchError::NotFound)?))
}
