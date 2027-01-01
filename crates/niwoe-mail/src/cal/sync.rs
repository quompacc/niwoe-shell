//! Keeps the calendars or address books of an account in line with its server. Asked are
//! the calendars, then for each that changed the versions of what is in it,
//! then what is new, whole. What is gone there goes here.

use std::sync::{Arc, Mutex, PoisonError};
use std::time::Duration;

use tokio::sync::mpsc;
use url::Url;

use super::dav::{self, Item};
use super::http::{ask, picture, Ask, Login};
use super::place::{is_home, may_lead};
use super::{faces, people, Kind, State};
use crate::accounts::Account;
use crate::net::Trouble;
use crate::store::{Broken, Store};
use crate::sync::Password;

/// Calendars change seldom; a server cannot tell us by itself.
const EVERY: Duration = Duration::from_secs(15 * 60);
/// So many appointments at once.
const BATCH: usize = 50;
/// Contacts may have their pictures in them.
const FEW: usize = 20;

/// The window hears of new pictures every so many.
const SOME: usize = 12;

/// What the window hears.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    State(State),
    /// Something in the calendars is different now.
    Changed,
}

pub type Tell = Arc<dyn Fn(Event) + Send + Sync>;

/// Until the channel is closed; anything on it asks at once.
pub async fn run(
    account: Account,
    kind: Kind,
    password: Password,
    store: Arc<Mutex<Store>>,
    tell: Tell,
    mut again: mpsc::Receiver<()>,
) {
    let Some(at) = account
        .place(kind)
        .as_deref()
        .and_then(|at| Url::parse(at).ok())
    else {
        return;
    };
    let id = account.id;
    let user = user(&account);
    let mut pictures = kind == Kind::People;
    loop {
        tell(Event::State(State::Asking));
        let (at, user) = (at.clone(), user.clone());
        let (password, store, hear) = (password.clone(), store.clone(), tell.clone());
        let round = tokio::task::spawn_blocking(move || {
            let password = password().ok_or(Trouble::Rejected)?;
            let login = Login { user, password };
            round((id, kind), &login, &at, &store, &hear)?;
            Ok(match pictures {
                true => portraits(id, &login, &at, &store, &hear),
                false => Ok(()),
            })
        });
        let done = round.await.unwrap_or(Err(Trouble::Answer));
        // The contacts are here without them; what is missing comes later.
        if let Ok(Err(why)) = done {
            tracing::warn!("pictures of contacts: {why:?}");
            pictures &= why != Trouble::Rejected;
        }
        let done = done.map(|_| ());
        tell(Event::State(match done {
            Ok(()) => State::Fresh,
            Err(why) => State::Stuck(why),
        }));
        // Providers lock an account after a few wrong passwords.
        let refused = done == Err(Trouble::Rejected);
        let more = match refused {
            true => Ok(again.recv().await),
            false => tokio::time::timeout(EVERY, again.recv()).await,
        };
        let asked = more.is_ok();
        let more = more.unwrap_or(Some(()));
        // The user asks: then the pictures too get another try.
        pictures |= asked && kind == Kind::People;
        if more.is_none() {
            return;
        }
    }
}

/// iCloud's mail takes the name alone, its calendar the whole address.
pub(super) fn user(account: &Account) -> String {
    match account.imap.user.contains('@') || !account.imap.host.ends_with(".me.com") {
        true => account.imap.user.clone(),
        false => account.address.clone(),
    }
}

pub(super) fn locked<T>(
    store: &Mutex<Store>,
    work: impl FnOnce(&mut Store) -> Result<T, Broken>,
) -> Result<T, Trouble> {
    let mut store = store.lock().unwrap_or_else(PoisonError::into_inner);
    work(&mut store).map_err(|e| {
        tracing::warn!("calendar: {e}");
        Trouble::Answer
    })
}

/// Where a link in an answer leads; not to anybody else.
pub(super) fn link(from: &Url, href: &str) -> Result<Url, Trouble> {
    let to = from.join(href).map_err(|_| Trouble::Answer)?;
    may_lead(from, &to).then_some(to).ok_or(Trouble::Answer)
}

/// The page that lists the calendars.
pub(super) fn home(kind: Kind, login: &Login, at: &Url) -> Result<Url, Trouble> {
    let one = Ask::Find { inside: false };
    let who = |at: &Url| {
        let (at, said) = ask(login, at, one, dav::WHO)?;
        link(&at, &dav::who(&said).ok_or(Trouble::Answer)?)
    };
    let known = match kind {
        Kind::Dates => "/.well-known/caldav",
        Kind::People => "/.well-known/carddav",
    };
    // Some tell only at the place made for asking.
    let who = who(at).or_else(|why| match why {
        Trouble::Answer => who(&link(at, known)?),
        other => Err(other),
    })?;
    let (at, said) = ask(login, &who, one, dav::home_of(kind))?;
    link(&at, &dav::home(kind, &said).ok_or(Trouble::Answer)?)
}

pub(super) fn round(
    (account, kind): (u32, Kind),
    login: &Login,
    at: &Url,
    store: &Mutex<Store>,
    tell: &Tell,
) -> Result<(), Trouble> {
    let inside = Ask::Find { inside: true };
    let (home, said) = ask(login, &home(kind, login, at)?, inside, dav::CALENDARS)?;
    let found = dav::calendars(kind, &said).ok_or(Trouble::Answer)?;
    if locked(store, |s| s.set_calendars(account, kind, &found))? {
        tell(Event::Changed);
    }
    for calendar in found {
        let id = locked(store, |s| s.calendar_at(account, &calendar.href))?;
        let Some((id, tag)) = id else { continue };
        if tag.is_some() && tag == calendar.tag {
            continue;
        }
        let (at, said) = ask(login, &link(&home, &calendar.href)?, inside, dav::TAGS)?;
        let there = dav::tags(&said).ok_or(Trouble::Answer)?;
        let (new, gone) = locked(store, |s| s.compare_events(id, &there))?;
        if !gone.is_empty() {
            locked(store, |s| s.drop_events(id, &gone))?;
            tell(Event::Changed);
        }
        let mut whole = true;
        let batch = match kind {
            Kind::Dates => BATCH,
            Kind::People => FEW,
        };
        for some in new.chunks(batch) {
            let (_, said) = ask(login, &at, Ask::Report, &dav::fetch(kind, some))?;
            let mut items: Vec<Item> = dav::items(&said).ok_or(Trouble::Answer)?;
            if kind == Kind::People {
                for item in &mut items {
                    item.face = faces::of(&item.raw);
                    item.raw = people::slim(&item.raw);
                }
            }
            whole &= items.len() == some.len();
            locked(store, |s| s.keep_events(id, &items))?;
            tell(Event::Changed);
        }
        // Only now is everything here that it stands for.
        if whole {
            locked(store, |s| s.calendar_is(id, calendar.tag.as_deref()))?;
        }
    }
    Ok(())
}

/// Fetches the pictures that are not in the contacts, one by one. They may
/// be on another server, but of the same owner: anybody else would get the
/// password, or learn when we look.
pub(super) fn portraits(
    account: u32,
    login: &Login,
    from: &Url,
    store: &Mutex<Store>,
    tell: &Tell,
) -> Result<(), Trouble> {
    let mut count = 0;
    let mut all = || {
        // Asked each time: the user may have disconnected meanwhile.
        while let Some(want) = locked(store, |s| s.face_wanted(account))? {
            let at = Url::parse(&want.address).ok();
            let data = match at.filter(|at| is_home(from, at)) {
                Some(at) => picture(login, &at)?,
                None => None,
            };
            let small = data.and_then(|d| faces::small(&d, want.cut.as_deref()));
            locked(store, |s| s.keep_face(want.contact, small.as_deref()))?;
            count += 1;
            if count % SOME == 0 {
                tell(Event::Changed);
            }
        }
        Ok(())
    };
    let done = all();
    if count % SOME != 0 {
        tell(Event::Changed);
    }
    done
}
