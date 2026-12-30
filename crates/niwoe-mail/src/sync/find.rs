//! Looking for mail at the server, among what is not here.

use super::*;
use crate::store::FolderSync;

/// So many of a folder are taken, the newest.
const MOST: usize = 200;

type Reply = oneshot::Sender<Result<Found, FetchError>>;

impl Engine {
    /// The mails with all these words. Those that are not here come here,
    /// their heads only. It ends early when nobody waits for `reply`.
    pub(super) async fn look_for<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folders: &[i64],
        words: &[String],
        reply: &Reply,
    ) -> Result<Found, Stop> {
        let mut found = Found::default();
        for id in folders {
            self.poll_commands(conn).await?;
            if reply.is_closed() {
                break;
            }
            let Some(folder) = self.db(|s| s.folder(*id))? else {
                continue;
            };
            if folder.account != self.account {
                continue;
            }
            match self.look_in(conn, &folder, words).await? {
                Some(ids) => found.ids.extend(ids),
                None => found.partly = true,
            }
        }
        Ok(found)
    }

    /// `None`: the server said no.
    async fn look_in<S: Io>(
        &mut self,
        conn: &mut Conn<S>,
        folder: &Folder,
        words: &[String],
    ) -> Result<Option<Vec<i64>>, Stop> {
        let Some(mailbox) = self.examine(conn, folder).await? else {
            return Ok(None);
        };
        let known =
            |s: &FolderSync| s.uidvalidity.is_some() && s.uidvalidity == mailbox.uid_validity;
        if !self
            .db(|s| s.folder_sync(folder.id))?
            .is_some_and(|s| known(&s))
        {
            // Its numbers mean other messages now.
            self.sync_folder(conn, folder).await?;
            if self.examine(conn, folder).await?.is_none() {
                return Ok(None);
            }
        }
        let Some(mut uids) = wire::look_for(conn, words, BATCH_TIMEOUT).await? else {
            self.problem(Problem::Refused);
            return Ok(None);
        };
        uids.sort_unstable_by(|a, b| b.cmp(a));
        uids.truncate(MOST);
        let here = self.db(|s| s.numbers_here(folder.id, &uids))?;
        let away = |uid: &u32| !here.iter().any(|(known, _)| known == uid);
        let missing: Vec<u32> = uids.iter().copied().filter(away).collect();
        self.fetch_headers(conn, folder, &missing, true).await?;
        let here = self.db(|s| s.numbers_here(folder.id, &uids))?;
        Ok(Some(here.into_iter().map(|(_, id)| id).collect()))
    }
}
