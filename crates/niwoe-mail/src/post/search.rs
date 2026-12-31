//! Looking for mails: here at once, at the providers when the user asks.

use tokio::sync::oneshot;
use tokio::task::JoinHandle;

use super::{lock, News, Office, Order, Post};
use crate::desk;
use crate::store::{ListScope, MOST_WORDS};
use crate::sync::Command;

/// What is looked for, and where it began.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Query {
    pub text: String,
    pub scope: ListScope,
}

pub(super) enum Look {
    /// The first so many, with those a provider found.
    Here(Query, Vec<i64>, u32),
    Further(Query),
}

/// A search at the providers that is on its way.
pub(super) type Away = Option<(Query, JoinHandle<()>)>;

impl Post {
    pub fn find(&self, query: Query, also: Vec<i64>, count: u32) {
        let _ = self.0.send(Order::Look(Look::Here(query, also, count)));
    }

    /// Also at the providers, among what is not here.
    pub fn find_further(&self, query: Query) {
        let _ = self.0.send(Order::Look(Look::Further(query)));
    }
}

impl Office {
    /// Nobody waits any more for what is not `query`.
    pub(super) fn look_no_more(&mut self, query: Option<&Query>) {
        if let Some((_, task)) = self.away.take_if(|(q, _)| Some(&*q) != query) {
            task.abort();
        }
    }

    pub(super) fn look(&mut self, look: Look) {
        match look {
            Look::Here(query, also, count) => {
                self.look_no_more(Some(&query));
                let Some(open) = &self.open else { return };
                let found = desk::find(&lock(&open.store), &query, &also, count);
                match found {
                    Ok(lines) => (self.tell)(News::Found(query, lines)),
                    Err(e) => tracing::warn!("search: {e}"),
                }
            }
            Look::Further(query) => {
                self.look_no_more(None);
                self.look_further(query);
            }
        }
    }

    fn look_further(&mut self, query: Query) {
        let Some(open) = &self.open else { return };
        let folders = desk::looked_through(&lock(&open.store), query.scope).unwrap_or_default();
        // A provider knows about case by itself.
        let words = query.text.split_whitespace().take(MOST_WORDS);
        let words: Vec<String> = words.map(str::to_owned).collect();
        let mut answers = Vec::new();
        let mut whole = true;
        for (account, line) in &self.lines {
            let own = folders.iter().filter(|f| f.account == *account);
            let folders: Vec<i64> = own.map(|f| f.id).collect();
            if folders.is_empty() {
                continue;
            }
            let (reply, answer) = oneshot::channel();
            let ask = Command::Search {
                folders,
                words: words.clone(),
                reply,
            };
            match line.commands.try_send(ask) {
                Ok(()) => answers.push(answer),
                Err(_) => whole = false,
            }
        }
        let (tell, asked) = (self.tell.clone(), query.clone());
        let task = tokio::spawn(async move {
            let mut ids = Vec::new();
            for answer in answers {
                match answer.await {
                    Ok(Ok(found)) => {
                        ids.extend(found.ids);
                        whole &= !found.partly;
                    }
                    _ => whole = false,
                }
            }
            tell(News::Further(asked, ids, whole));
        });
        self.away = Some((query, task));
    }
}
