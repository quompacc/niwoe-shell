//! The calendars: a line of its own for every account that has some.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::NaiveDate;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::{lock, password, News, Office, Order, Post, Tell};
use crate::accounts::Account;
use crate::cal::{dates, sync};
use crate::store::Store;

pub(super) enum Dates {
    /// What takes place on these days.
    Days(NaiveDate, NaiveDate),
    /// Show a calendar, or not.
    Show(i64, bool),
    /// Ask the providers now.
    Again,
}

struct Line {
    account: Account,
    again: mpsc::Sender<()>,
    task: JoinHandle<()>,
}

#[derive(Default)]
pub(super) struct Desk(HashMap<u32, Line>);

impl Desk {
    pub(super) fn again(&self) {
        for line in self.0.values() {
            // Full: it is about to ask anyway.
            let _ = line.again.try_send(());
        }
    }
}

impl Post {
    pub fn days(&self, from: NaiveDate, to: NaiveDate) {
        let _ = self.0.send(Order::Dates(Dates::Days(from, to)));
    }

    pub fn show_calendar(&self, id: i64, shown: bool) {
        let _ = self.0.send(Order::Dates(Dates::Show(id, shown)));
    }

    pub fn dates_again(&self) {
        let _ = self.0.send(Order::Dates(Dates::Again));
    }
}

fn tell_calendars(store: &Mutex<Store>, tell: &Tell) {
    let all = lock(store).calendars();
    match all {
        Ok(all) => tell(News::Calendars(all)),
        Err(e) => tracing::warn!("calendars: {e}"),
    }
}

impl Office {
    pub(super) fn dates(&self, dates: Dates) {
        let Some(open) = &self.open else { return };
        match dates {
            Dates::Again => self.dates.again(),
            Dates::Show(id, shown) => {
                if let Err(e) = lock(&open.store).show_calendar(id, shown) {
                    tracing::warn!("calendar: {e}");
                }
                tell_calendars(&open.store, &self.tell);
            }
            Dates::Days(from, to) => {
                let events = lock(&open.store).events(from, to);
                let events = match events {
                    Ok(events) => events,
                    Err(e) => return tracing::warn!("days: {e}"),
                };
                let (zone, days) = (dates::here(), (from, to));
                let all = events.iter().flat_map(|(event, calendar, raw)| {
                    dates::happenings((*event, *calendar), raw, zone, days)
                });
                let mut all: Vec<_> = all.collect();
                dates::in_order(&mut all);
                (self.tell)(News::Days(days, all));
            }
        }
    }

    /// Bring the lines in line with the accounts.
    pub(super) async fn connect_dates(&mut self) {
        let Some(open) = &self.open else { return };
        let wanted = self.accounts.iter().filter(|a| a.calendar.is_some());
        let wanted: Vec<&Account> = wanted.collect();
        let lines = &mut self.dates.0;
        let ended: Vec<u32> = lines
            .iter()
            .filter(|(_, l)| !wanted.contains(&&l.account))
            .map(|(id, _)| *id)
            .collect();
        for line in ended.iter().filter_map(|id| lines.remove(id)) {
            line.task.abort();
            let _ = line.task.await;
        }
        let ids: Vec<u32> = wanted.iter().map(|a| a.id).collect();
        let kept = lock(&open.store).keep_only_calendars(&ids);
        if let Err(e) = kept {
            tracing::warn!("calendars: {e}");
        }
        tell_calendars(&open.store, &self.tell);
        for account in wanted {
            let id = account.id;
            if lines.contains_key(&id) {
                continue;
            }
            let (again, asked) = mpsc::channel(1);
            let (tell, store) = (self.tell.clone(), open.store.clone());
            let hear = move |event| match event {
                sync::Event::State(state) => tell(News::Dates(id, state)),
                sync::Event::Changed => tell_calendars(&store, &tell),
            };
            let (store, hear) = (open.store.clone(), Arc::new(hear));
            let task = sync::run(account.clone(), password(id), store, hear, asked);
            let line = Line {
                account: account.clone(),
                again,
                task: tokio::spawn(task),
            };
            lines.insert(id, line);
        }
    }
}
