//! The calendars and address books: a line of its own for every account that
//! has some.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use chrono::NaiveDate;
use tokio::sync::mpsc;
use tokio::task::JoinHandle;

use super::{lock, password, News, Office, Open, Order, Post, Tell};
use crate::accounts::Account;
use crate::cal::change::Job;
use crate::cal::write::{self, NotDone};
use crate::cal::{dates, people, sync, Kind};
use crate::store::{Card, Store};

pub(super) enum Dates {
    /// What takes place on these days.
    Days(NaiveDate, NaiveDate),
    /// Show a calendar, or not.
    Show(i64, bool),
    /// Everybody in the address books.
    People,
    /// Ask the providers now.
    Again,
    /// Make, change or take away an appointment.
    Write(u64, Box<Job>),
}

struct Line {
    account: Account,
    again: mpsc::Sender<()>,
    task: JoinHandle<()>,
}

#[derive(Default)]
pub(super) struct Desk(HashMap<(u32, Kind), Line>);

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

    pub fn people(&self) {
        let _ = self.0.send(Order::Dates(Dates::People));
    }

    pub fn show_calendar(&self, id: i64, shown: bool) {
        let _ = self.0.send(Order::Dates(Dates::Show(id, shown)));
    }

    /// What became of it is told under the same number.
    pub fn write_date(&self, number: u64, job: Job) {
        let _ = self
            .0
            .send(Order::Dates(Dates::Write(number, Box::new(job))));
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
        let Some(open) = &self.open else {
            if let Dates::Write(number, _) = dates {
                (self.tell)(News::Written(number, Err(NotDone::Elsewhere)));
            }
            return;
        };
        match dates {
            Dates::Again => self.dates.again(),
            Dates::Write(number, job) => self.write_date(open, number, *job),
            Dates::People => {
                let all = match lock(&open.store).contacts() {
                    Ok(all) => all,
                    Err(e) => return tracing::warn!("contacts: {e}"),
                };
                let read = |card: Card| {
                    let mut contact = people::read((card.id, card.book), &card.raw)?;
                    contact.face = card.face.map(Arc::from);
                    Some(contact)
                };
                let mut all: Vec<_> = all.into_iter().filter_map(read).collect();
                people::in_order(&mut all);
                (self.tell)(News::People(all));
            }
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

    fn write_date(&self, open: &Open, number: u64, job: Job) {
        let about = {
            let store = lock(&open.store);
            let calendar = write::calendar_of(&store, &job);
            calendar.and_then(|id| Some((id, store.calendar_place(id).ok()??.0)))
        };
        let account = |id| self.accounts.iter().find(|a| a.id == id);
        let account = about.and_then(|(id, account_id)| Some((id, account(account_id)?.clone())));
        let Some((calendar, account)) = account else {
            return (self.tell)(News::Written(number, Err(NotDone::Elsewhere)));
        };
        let line = self.dates.0.get(&(account.id, Kind::Dates));
        let again = line.map(|line| line.again.clone());
        let (store, tell) = (open.store.clone(), self.tell.clone());
        tokio::task::spawn_blocking(move || {
            let password = password(account.id);
            let done = write::write(&account, &password, &store, (calendar, &job));
            if let Err(why) = done {
                tracing::warn!("appointment: {why:?}");
            }
            tell(News::Written(number, done));
            tell_calendars(&store, &tell);
            // A round that was under way may have brought the old one back.
            let _ = again.map(|again| again.try_send(()));
        });
    }

    /// Bring the lines in line with the accounts.
    pub(super) async fn connect_dates(&mut self) {
        let Some(open) = &self.open else { return };
        let mut wanted: Vec<(Kind, &Account)> = Vec::new();
        for kind in [Kind::Dates, Kind::People] {
            let all = self.accounts.iter().filter(|a| a.place(kind).is_some());
            wanted.extend(all.map(|a| (kind, a)));
        }
        let lines = &mut self.dates.0;
        let same = |kind: Kind, line: &Line| {
            let mut all = wanted.iter();
            all.any(|(k, a)| *k == kind && line.fits(kind, a))
        };
        let ended: Vec<(u32, Kind)> = lines
            .iter()
            .filter(|((_, kind), line)| !same(*kind, line))
            .map(|(key, _)| *key)
            .collect();
        for line in ended.iter().filter_map(|key| lines.remove(key)) {
            line.task.abort();
            let _ = line.task.await;
        }
        for kind in [Kind::Dates, Kind::People] {
            let ids = wanted.iter().filter(|w| w.0 == kind).map(|w| w.1.id);
            let ids: Vec<u32> = ids.collect();
            if let Err(e) = lock(&open.store).keep_only_calendars(kind, &ids) {
                tracing::warn!("calendars: {e}");
            }
        }
        tell_calendars(&open.store, &self.tell);
        for (kind, account) in wanted {
            let id = account.id;
            if lines.contains_key(&(id, kind)) {
                continue;
            }
            let (again, asked) = mpsc::channel(1);
            let (tell, store) = (self.tell.clone(), open.store.clone());
            let hear = move |event| match event {
                sync::Event::State(state) => tell(News::Dates(id, kind, state)),
                sync::Event::Changed => tell_calendars(&store, &tell),
            };
            let (store, hear) = (open.store.clone(), Arc::new(hear));
            let task = sync::run(account.clone(), kind, password(id), store, hear, asked);
            let line = Line {
                account: account.clone(),
                again,
                task: tokio::spawn(task),
            };
            lines.insert((id, kind), line);
        }
    }
}

impl Line {
    /// It asks as this account wants it: what else changed does not matter.
    fn fits(&self, kind: Kind, account: &Account) -> bool {
        let own = &self.account;
        let (a, b) = (
            (own.id, &own.imap, &own.address),
            (account.id, &account.imap, &account.address),
        );
        a == b && own.place(kind) == account.place(kind)
    }
}
