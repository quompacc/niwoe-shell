//! Two versions of one database become one, and nothing gets lost.
//!
//! keepass does the merging, but has known faults there (issues 418 to 420).
//! So its result is checked: whatever either side holds must be in it, as
//! the present state or in the history. If not, it is not used.

use keepass::db::{EntryId, EntryRef, History};
use keepass::Database;

/// `ours` with everything `theirs` has. None when that does not work out;
/// the caller then leaves the file alone.
pub fn merged(ours: &Database, theirs: &Database) -> Option<Database> {
    let mut both = ours.clone();
    both.merge(theirs).ok()?;
    keep_what_was_replaced(&mut both, ours);
    keep_what_was_replaced(&mut both, theirs);
    order_histories(&mut both);
    (holds(&both, ours) && holds(&both, theirs)).then_some(both)
}

/// Every history oldest first, as KeePass writes it, each state once.
/// keepass puts new states in front of the loaded ones (issue 389), and
/// takes a state for another when a program only added empty fields to it.
pub fn order_histories(db: &mut Database) {
    let ids: Vec<EntryId> = db.iter_all_entries().map(|e| e.id()).collect();
    for id in ids {
        let Some(order) = db.entry(id).map(|e| order(&e)) else {
            continue;
        };
        let Some(mut entry) = db.entry_mut(id) else {
            continue;
        };
        let Some(history) = entry.history.take() else {
            continue;
        };
        let mut ordered = History::default();
        // Each goes to the front: the newest first, so the oldest ends there.
        for i in order.into_iter().rev() {
            ordered.add_entry(history.get_entries()[i].clone());
        }
        entry.history = Some(ordered);
    }
}

/// Which states of the history stay, oldest first.
fn order(entry: &EntryRef<'_>) -> Vec<usize> {
    let past: Vec<EntryRef<'_>> = past(entry).collect();
    let mut stay: Vec<usize> = Vec::with_capacity(past.len());
    for (i, state) in past.iter().enumerate() {
        let twice = stay.iter().any(|&k| {
            past[k].times.last_modification == state.times.last_modification
                && past[k].tags == state.tags
                && same_state(&past[k], state)
        });
        if !twice {
            stay.push(i);
        }
    }
    stay.sort_by_key(|&i| past[i].times.last_modification);
    stay
}

/// A state that lost and is in no history goes there.
fn keep_what_was_replaced(both: &mut Database, side: &Database) {
    for was in side.iter_all_entries() {
        let known = both.entry(was.id()).is_none_or(|now| knows(&now, &was));
        // Attachments are numbered per database: only fields can be carried.
        if known || was.attachments().next().is_some() {
            continue;
        }
        if let Some(mut now) = both.entry_mut(was.id()) {
            now.history
                .get_or_insert_default()
                .add_entry((*was).clone());
        }
    }
}

fn holds(both: &Database, side: &Database) -> bool {
    let deleted = |id| both.deleted_objects.contains_key(&id);
    let entries = side
        .iter_all_entries()
        .all(|was| match both.entry(was.id()) {
            Some(now) => knows(&now, &was) && past(&was).all(|p| knows(&now, &p)),
            None => deleted(was.id().uuid()),
        });
    let groups = side
        .iter_all_groups()
        .all(|g| both.group(g.id()).is_some() || deleted(g.id().uuid()));
    entries && groups
}

/// Whether `state` is what `now` holds, or once held.
fn knows(now: &EntryRef<'_>, state: &EntryRef<'_>) -> bool {
    same_state(now, state) || past(now).any(|p| same_state(&p, state))
}

/// The states in the history, in the order they are stored.
pub fn past<'a>(entry: &'a EntryRef<'_>) -> impl Iterator<Item = EntryRef<'a>> {
    (0..).map_while(|i| entry.historical(i))
}

/// Same fields and same files. An empty field is as good as none:
/// KeePassXC writes the usual ones even when nobody filled them in.
pub fn same_state(a: &EntryRef<'_>, b: &EntryRef<'_>) -> bool {
    let within = |a: &EntryRef<'_>, b: &EntryRef<'_>| {
        a.fields
            .iter()
            .all(|(name, value)| value.is_empty() || b.get(name) == Some(value.as_str()))
    };
    within(a, b)
        && within(b, a)
        && a.attachments().count() == b.attachments().count()
        && a.attachments_named().all(|(name, x)| {
            b.attachment_by_name(name)
                .is_some_and(|y| *x.data == *y.data)
        })
}
