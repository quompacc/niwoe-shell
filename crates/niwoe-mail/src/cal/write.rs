//! Hands what the user wants of an appointment to the provider. Nothing is
//! written over that is another there than here: then it is fetched, and
//! only what nobody else touched is changed.

use std::sync::Mutex;

use chrono::{DateTime, Utc};
use url::Url;

use super::change::{self, Job};
use super::dav::{self, Item};
use super::http::{self, ask, Ask, Login, Wrote};
use super::sync::{home, link, locked, user};
use super::{dates, Kind};
use crate::accounts::Account;
use crate::net::Trouble;
use crate::store::Store;
use crate::sync::Password;

/// Why it was not done.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum NotDone {
    /// Somebody changed the same meanwhile, or took it away.
    Elsewhere,
    /// The provider does not take it.
    Refused,
    Net(Trouble),
}

impl From<Trouble> for NotDone {
    fn from(why: Trouble) -> NotDone {
        NotDone::Net(why)
    }
}

/// The calendar a job is about.
pub fn calendar_of(store: &Store, job: &Job) -> Option<i64> {
    match job {
        Job::New { calendar, .. } => Some(*calendar),
        Job::Change { event, .. } | Job::Delete { event, .. } => {
            store.event(*event).ok()?.map(|(calendar, _)| calendar)
        }
    }
}

/// Does it; afterwards the database has what the provider has.
pub fn write(
    account: &Account,
    password: &Password,
    store: &Mutex<Store>,
    (calendar, job): (i64, &Job),
) -> Result<(), NotDone> {
    let at = account.place(Kind::Dates).as_deref();
    let at = at.and_then(|at| Url::parse(at).ok());
    let at = at.ok_or(Trouble::Answer)?;
    let password = password().ok_or(Trouble::Rejected)?;
    let login = Login {
        user: user(account),
        password,
    };
    there(&login, &at, store, (calendar, job), Utc::now())
}

pub(super) fn there(
    login: &Login,
    at: &Url,
    store: &Mutex<Store>,
    (calendar, job): (i64, &Job),
    now: DateTime<Utc>,
) -> Result<(), NotDone> {
    let place = locked(store, |s| s.calendar_place(calendar))?;
    let (_, place) = place.ok_or(NotDone::Elsewhere)?;
    let desk = Desk {
        login,
        store,
        calendar,
        folder: link(&home(Kind::Dates, login, at)?, &place)?,
        place,
        now,
    };
    match job {
        Job::New { name, plan, .. } => desk.put_new(name, plan),
        Job::Change {
            event,
            before,
            plan,
        } => desk.over(*event, |raw| {
            change::changed(raw, (before, plan), dates::zone(), now)
        }),
        Job::Delete { event, only: None } => desk.delete(*event),
        Job::Delete {
            event,
            only: Some(start),
        } => desk.over(*event, |raw| {
            change::without(raw, *start, dates::zone(), now)
        }),
    }
}

struct Desk<'a> {
    login: &'a Login,
    store: &'a Mutex<Store>,
    calendar: i64,
    folder: Url,
    /// The same as the server calls it.
    place: String,
    now: DateTime<Utc>,
}

impl Desk<'_> {
    fn send(&self, href: &str, ask: Ask, raw: &str) -> Result<Wrote, NotDone> {
        match ask {
            // Without a version it would be written over in any case.
            Ask::Over("") | Ask::Delete("") => Ok(Wrote::Elsewhere),
            _ => Ok(http::write(
                self.login,
                &link(&self.folder, href)?,
                ask,
                raw,
            )?),
        }
    }

    /// Fetches one anew; `None` when it is gone, then here, too.
    fn fetch(&self, href: &str) -> Result<Option<Item>, NotDone> {
        let hrefs = [href.to_owned()];
        let wanted = dav::fetch(Kind::Dates, &hrefs);
        let (_, said) = ask(self.login, &self.folder, Ask::Report, &wanted)?;
        let item = dav::items(&said).ok_or(Trouble::Answer)?.pop();
        locked(self.store, |s| match &item {
            // Under the name it has here: some tell it another way.
            Some(item) => {
                let item = Item {
                    href: href.to_owned(),
                    ..item.clone()
                };
                s.keep_events(self.calendar, &[item])
            }
            None => s.drop_events(self.calendar, &hrefs),
        })?;
        Ok(item)
    }

    /// It is done there; that it cannot be fetched is not its trouble.
    fn done(&self, href: &str) -> Result<(), NotDone> {
        if let Err(why) = self.fetch(href) {
            tracing::warn!("appointment written, not fetched: {why:?}");
        }
        Ok(())
    }

    fn put_new(&self, name: &str, plan: &change::Plan) -> Result<(), NotDone> {
        let href = format!("{}/{name}.ics", self.place.trim_end_matches('/'));
        let raw = change::new(name, plan, dates::zone(), self.now);
        let mut wrote = self.send(&href, Ask::New, &raw)?;
        if wrote == Wrote::Elsewhere {
            // Nobody else knows the name: it arrived at the first try, and
            // only the answer did not.
            if let Some(item) = self.fetch(&href)? {
                wrote = self.send(&href, Ask::Over(&item.tag), &raw)?;
            }
        }
        match wrote {
            Wrote::Done => self.done(&href),
            Wrote::Elsewhere => Err(NotDone::Elsewhere),
            Wrote::Refused => Err(NotDone::Refused),
        }
    }

    fn event(&self, event: i64) -> Result<Item, NotDone> {
        let known = locked(self.store, |s| s.event(event))?;
        Ok(known.ok_or(NotDone::Elsewhere)?.1)
    }

    fn over(&self, event: i64, work: impl Fn(&str) -> Option<String>) -> Result<(), NotDone> {
        let mut item = self.event(event)?;
        let href = item.href.clone();
        for again in [true, false] {
            let Some(raw) = work(&item.raw) else {
                self.fetch(&href)?;
                return Err(NotDone::Elsewhere);
            };
            match self.send(&href, Ask::Over(&item.tag), &raw)? {
                Wrote::Done => return self.done(&href),
                Wrote::Refused => return Err(NotDone::Refused),
                Wrote::Elsewhere => {}
            }
            match self.fetch(&href)? {
                Some(now) if again => item = now,
                _ => break,
            }
        }
        Err(NotDone::Elsewhere)
    }

    fn delete(&self, event: i64) -> Result<(), NotDone> {
        let Item { href, tag, .. } = self.event(event)?;
        match self.send(&href, Ask::Delete(&tag), "")? {
            Wrote::Done => {
                let gone = [href];
                Ok(locked(self.store, |s| s.drop_events(self.calendar, &gone))?)
            }
            Wrote::Refused => Err(NotDone::Refused),
            // It may be another one now: the user is to see it first.
            Wrote::Elsewhere => match self.fetch(&href)? {
                Some(_) => Err(NotDone::Elsewhere),
                None => Ok(()),
            },
        }
    }
}
