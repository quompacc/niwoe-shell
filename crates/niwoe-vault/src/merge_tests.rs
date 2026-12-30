//! Two devices change one database as they like and save in any order. What
//! somebody typed must never be lost: a book kept beside the databases says
//! what has to be there.

use std::collections::{HashMap, HashSet};
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::time::Duration;

use keepass::db::{fields, EntryId, GroupId, Times, Value};
use keepass::Database;
use proptest::prelude::*;
use zeroize::Zeroizing;

use crate::change::{expires, in_bin, Change, Filled, Folder};
use crate::merge::{merged, order_histories, past};
use crate::Vault;

/// Seconds since the story began.
type Moment = u64;

const BIN: &str = "Papierkorb";

/// What a person does. The numbers choose among what the device knows.
#[derive(Debug, Clone)]
enum Deed {
    Add(usize),
    AddInNew,
    Password(usize),
    Expire(usize, bool),
    Move(usize, usize),
    Delete(usize),
    Rename(usize),
    DeleteFolder(usize),
    RestoreFolder(usize),
}

/// One device does something some seconds later, and may save then.
#[derive(Debug, Clone)]
struct Step {
    second: bool,
    deed: Deed,
    pause: Moment,
    saves: bool,
}

fn entry_deed() -> impl Strategy<Value = Deed> {
    prop_oneof![
        2 => (0..4usize).prop_map(Deed::Add),
        1 => Just(Deed::AddInNew),
        5 => (0..6usize).prop_map(Deed::Password),
        2 => (0..6usize, any::<bool>()).prop_map(|(i, on)| Deed::Expire(i, on)),
        3 => (0..6usize, 0..4usize).prop_map(|(i, g)| Deed::Move(i, g)),
        4 => (0..6usize).prop_map(Deed::Delete),
    ]
}

fn deed() -> impl Strategy<Value = Deed> {
    prop_oneof![
        8 => entry_deed(),
        1 => (0..4usize).prop_map(Deed::Rename),
        2 => (0..4usize).prop_map(Deed::DeleteFolder),
        2 => (0..4usize).prop_map(Deed::RestoreFolder),
    ]
}

fn steps(
    deed: impl Strategy<Value = Deed>,
    pause: std::ops::Range<Moment>,
) -> impl Strategy<Value = Vec<Step>> {
    let step = (any::<bool>(), deed, pause, prop::bool::weighted(0.4));
    let step = step.prop_map(|(second, deed, pause, saves)| Step {
        second,
        deed,
        pause,
        saves,
    });
    prop::collection::vec(step, 1..24)
}

/// What the book knows of an entry.
#[derive(Debug, Default, Clone)]
struct Known {
    /// Every password somebody gave it, and when.
    passwords: Vec<(Moment, String)>,
    /// When it last went for ever.
    gone: Option<Moment>,
    /// After its last change: password, expiry.
    last: (Moment, String, bool),
    /// After its last move: whether it is in the bin.
    place: (Moment, bool),
}

type Book = HashMap<EntryId, Known>;

struct Device {
    vault: Vault,
    entries: Vec<EntryId>,
    groups: Vec<GroupId>,
    /// The version of the file it has seen.
    seen: usize,
    /// Done and not saved yet.
    book: Vec<(EntryId, Note)>,
}

#[derive(Debug, Clone)]
enum Note {
    Changed(Moment, String, bool),
    Moved(Moment, bool),
    Gone(Moment),
}

struct World {
    start: Database,
    devices: [Device; 2],
    file: Database,
    version: usize,
    now: Moment,
    count: usize,
    book: Book,
}

fn password_of(db: &Database, id: EntryId) -> Option<String> {
    let entry = db.entry(id)?;
    Some(entry.get(fields::PASSWORD).unwrap_or_default().to_owned())
}

fn change(db: &Database, id: Option<EntryId>, folder: Folder, password: &str) -> Change {
    let expires = id.and_then(|id| db.entry(id)).and_then(|e| expires(&e));
    Change {
        id,
        folder,
        fields: vec![Filled {
            name: fields::PASSWORD.into(),
            value: Zeroizing::new(password.into()),
            secret: true,
        }],
        expires,
    }
}

/// Entries in the folder, however deep.
fn within(db: &Database, id: GroupId) -> Vec<EntryId> {
    let Some(group) = db.group(id) else {
        return Vec::new();
    };
    let mut out: Vec<EntryId> = group.entries().map(|e| e.id()).collect();
    for inner in group.groups() {
        out.extend(within(db, inner.id()));
    }
    out
}

impl World {
    fn new() -> World {
        let start = Database::new();
        let device = || Device {
            vault: Vault::loose(start.clone()),
            entries: Vec::new(),
            groups: vec![start.root().id()],
            seen: 0,
            book: Vec::new(),
        };
        World {
            devices: [device(), device()],
            file: start.clone(),
            start,
            version: 0,
            now: 0,
            count: 0,
            book: Book::new(),
        }
    }

    fn step(&mut self, step: &Step) -> Result<(), TestCaseError> {
        self.now += step.pause;
        let which = usize::from(step.second);
        self.act(which, &step.deed);
        if step.saves {
            self.save(which)?;
        }
        Ok(())
    }

    fn act(&mut self, which: usize, deed: &Deed) {
        let now = self.now;
        self.count += 1;
        let password = format!("p{}", self.count);
        let device = &mut self.devices[which];
        let before = device.vault.db().clone();
        let pick = |i: usize| device.entries.get(i % device.entries.len().max(1)).copied();
        let folder = |i: usize| device.groups[i % device.groups.len()];
        let vault = &mut device.vault;
        let mut notes = Vec::new();
        let note_change = |vault: &Vault, id: EntryId, notes: &mut Vec<(EntryId, Note)>| {
            let db = vault.db();
            let on = db.entry(id).is_some_and(|e| expires(&e).is_some());
            let password = password_of(db, id).unwrap();
            notes.push((id, Note::Changed(now, password, on)));
        };
        match *deed {
            Deed::Add(_) | Deed::AddInNew => {
                let to = match *deed {
                    Deed::Add(g) => Folder::There(folder(g)),
                    _ => Folder::New(password.clone()),
                };
                if let Some(id) = vault.put(&change(&before, None, to, &password)) {
                    device.entries.push(id);
                    let parent = vault.db().entry(id).unwrap().parent().id();
                    if !device.groups.contains(&parent) {
                        device.groups.push(parent);
                    }
                    note_change(vault, id, &mut notes);
                    notes.push((id, Note::Moved(now, in_bin(vault.db(), id))));
                }
            }
            Deed::Password(i) | Deed::Expire(i, _) => {
                let there = pick(i).filter(|id| before.entry(*id).is_some());
                if let Some(id) = there {
                    let parent = before.entry(id).unwrap().parent().id();
                    let was = password_of(&before, id).unwrap();
                    let mut next = change(&before, Some(id), Folder::There(parent), &was);
                    match *deed {
                        Deed::Expire(_, on) => next.expires = on.then_some(4_000_000_000),
                        _ => next.fields[0].value = Zeroizing::new(password),
                    }
                    let another = next.expires != expires(&before.entry(id).unwrap())
                        || next.fields[0].value.as_str() != was;
                    vault.put(&next).unwrap();
                    if another {
                        note_change(vault, id, &mut notes);
                    }
                }
            }
            Deed::Move(i, g) => {
                let there = pick(i).filter(|id| before.entry(*id).is_some());
                let to = folder(g);
                if let Some(id) = there.filter(|_| before.group(to).is_some()) {
                    if before.entry(id).unwrap().parent().id() != to {
                        let was = password_of(&before, id).unwrap();
                        vault.put(&change(&before, Some(id), Folder::There(to), &was));
                        notes.push((id, Note::Moved(now, in_bin(vault.db(), id))));
                    }
                }
            }
            Deed::Delete(i) => {
                if let Some(id) = pick(i).filter(|id| before.entry(*id).is_some()) {
                    vault.delete(id, BIN);
                    notes.push(match vault.db().entry(id) {
                        Some(_) => (id, Note::Moved(now, true)),
                        None => (id, Note::Gone(now)),
                    });
                }
            }
            Deed::Rename(g) => {
                vault.rename(folder(g), &password);
            }
            Deed::DeleteFolder(g) | Deed::RestoreFolder(g) => {
                let id = folder(g);
                let inside = within(&before, id);
                let done = match *deed {
                    Deed::DeleteFolder(_) => vault.delete_folder(id, BIN),
                    _ => vault.restore_folder(id),
                };
                for entry in inside.into_iter().filter(|_| done) {
                    notes.push(match vault.db().entry(entry) {
                        Some(_) => (entry, Note::Moved(now, in_bin(vault.db(), entry))),
                        None => (entry, Note::Gone(now)),
                    });
                }
            }
        }
        stamp(vault.db_mut(), &before, now);
        device.book.extend(notes);
    }

    /// As `Vault::save`, without the encryption.
    fn save(&mut self, which: usize) -> Result<(), TestCaseError> {
        let device = &mut self.devices[which];
        let mut db = device.vault.db().clone();
        if device.seen != self.version {
            let both = catch_unwind(AssertUnwindSafe(|| merged(&db, &self.file)));
            let both = both.map_err(|_| TestCaseError::fail("keepass panics"))?;
            let Some(both) = both else {
                return Err(TestCaseError::fail("a conflict: this device cannot save"));
            };
            db = both;
        }
        order_histories(&mut db);
        self.version += 1;
        device.seen = self.version;
        *device.vault.db_mut() = db.clone();
        for id in db.iter_all_entries().map(|e| e.id()) {
            if !device.entries.contains(&id) {
                device.entries.push(id);
            }
        }
        for id in db.iter_all_groups().map(|g| g.id()) {
            if !device.groups.contains(&id) && crate::change::bin(&db) != Some(id) {
                device.groups.push(id);
            }
        }
        for (id, note) in std::mem::take(&mut device.book) {
            let known = self.book.entry(id).or_default();
            match note {
                Note::Changed(t, password, on) => {
                    known.passwords.push((t, password.clone()));
                    if t >= known.last.0 {
                        known.last = (t, password, on);
                    }
                }
                Note::Moved(t, binned) => {
                    if t >= known.place.0 {
                        known.place = (t, binned);
                    }
                }
                Note::Gone(t) => known.gone = known.gone.max(Some(t)),
            }
        }
        self.file = db;
        self.nothing_is_lost()
    }

    fn nothing_is_lost(&self) -> Result<(), TestCaseError> {
        let db = &self.file;
        for (id, known) in &self.book {
            let Some(entry) = db.entry(*id) else {
                // Into the bin is no wish to keep it, all else is.
                let (moved, binned) = known.place;
                let wanted = known.last.0.max(if binned { 0 } else { moved });
                let gone = known.gone.is_some_and(|gone| gone >= wanted);
                prop_assert!(gone, "an entry is lost: {known:?}");
                continue;
            };
            let mut there: HashSet<String> = HashSet::new();
            there.extend(entry.get(fields::PASSWORD).map(str::to_owned));
            there.extend(past(&entry).filter_map(|p| Some(p.get(fields::PASSWORD)?.to_owned())));
            // Who deletes it for ever gives up what was typed until then.
            let kept = |t: &Moment| known.gone.is_none_or(|gone| *t > gone);
            for (_, password) in known.passwords.iter().filter(|(t, _)| kept(t)) {
                prop_assert!(there.contains(password), "{password} is lost: {known:?}");
            }
        }
        // Everything hangs together, without a ring.
        let mut found = within(db, db.root().id());
        found.sort_by_key(|id| id.uuid());
        found.dedup();
        prop_assert_eq!(found.len(), db.iter_all_entries().count(), "out of reach");
        Ok(())
    }

    /// Both save until they have the same.
    fn settle(&mut self) -> Result<(), TestCaseError> {
        for which in [0, 1, 0] {
            self.save(which)?;
        }
        let again = merged(&self.file, &self.file);
        prop_assert!(again.is_some(), "with itself");
        prop_assert!(self.start.num_entries() == 0);
        Ok(())
    }
}

/// What the deed gave the time of the computer gets that of the story.
fn stamp(db: &mut Database, before: &Database, now: Moment) {
    let start = Times::epoch() + Duration::from_secs(1_700_000_000);
    let now = Some(start + Duration::from_secs(now));
    let entries: Vec<EntryId> = db.iter_all_entries().map(|e| e.id()).collect();
    for id in entries {
        let was = before.entry(id).map(|e| e.times.clone());
        let mut entry = db.entry_mut(id).unwrap();
        let times = &mut entry.times;
        if was
            .as_ref()
            .is_none_or(|w| w.last_modification != times.last_modification)
        {
            times.last_modification = now;
        }
        if was
            .as_ref()
            .is_none_or(|w| w.location_changed != times.location_changed)
        {
            times.location_changed = now;
        }
    }
    let groups: Vec<GroupId> = db.iter_all_groups().map(|g| g.id()).collect();
    for id in groups {
        let was = before.group(id).map(|g| g.times.clone());
        let mut group = db.group_mut(id).unwrap();
        let times = &mut group.times;
        if was
            .as_ref()
            .is_none_or(|w| w.last_modification != times.last_modification)
        {
            times.last_modification = now;
        }
        if was
            .as_ref()
            .is_none_or(|w| w.location_changed != times.location_changed)
        {
            times.location_changed = now;
        }
    }
    for (id, when) in &mut db.deleted_objects {
        if !before.deleted_objects.contains_key(id) {
            *when = now;
        }
    }
    if db.meta.recyclebin_changed != before.meta.recyclebin_changed {
        db.meta.recyclebin_changed = now;
    }
}

proptest! {
    // What is found gets a test with a name below, not a file of seeds.
    #![proptest_config(ProptestConfig {
        cases: 512,
        failure_persistence: None,
        ..ProptestConfig::default()
    })]

    /// Whatever two people do, in the same second or not.
    #[test]
    fn nothing_typed_is_ever_lost(steps in steps(deed(), 0..4)) {
        let mut world = World::new();
        for step in &steps {
            world.step(step)?;
        }
        world.settle()?;
    }

    /// The later deed counts, as long as nobody touches folders.
    #[test]
    fn the_later_deed_counts(steps in steps(entry_deed(), 1..4)) {
        let mut world = World::new();
        for step in &steps {
            world.step(step)?;
        }
        world.settle()?;
        for (id, known) in &world.book {
            let Some(entry) = world.file.entry(*id) else { continue };
            let now = (entry.get(fields::PASSWORD).unwrap_or_default(), expires(&entry).is_some());
            // Deleted for ever by one and kept by another: only that it is
            // there counts, which the other test looks at.
            if known.gone.is_none() {
                prop_assert_eq!(now, (known.last.1.as_str(), known.last.2), "{:?}", known);
                prop_assert_eq!(in_bin(&world.file, *id), known.place.1, "{:?}", known);
            }
        }
    }
}

fn play(deeds: &[(bool, Deed, bool)]) -> World {
    let mut world = World::new();
    for (second, deed, saves) in deeds.iter().cloned() {
        let step = Step {
            second,
            deed,
            pause: 1,
            saves,
        };
        world.step(&step).unwrap();
    }
    world.settle().unwrap();
    world
}

/// The first device adds an older state to the past of an entry the second
/// has as it is in the file. keepass did not take it over, and the second
/// could not save any more.
#[test]
fn a_past_that_grew_elsewhere_is_no_conflict() {
    play(&[
        (false, Deed::Add(0), true),
        (true, Deed::Rename(0), true),
        (false, Deed::Password(0), false),
        (true, Deed::Password(0), true),
        (false, Deed::Rename(0), true),
        (true, Deed::Rename(0), true),
    ]);
}

/// Taken out of the bin after somebody else deleted it for ever.
#[test]
fn what_was_brought_back_stays() {
    let world = play(&[
        (false, Deed::Add(0), false),
        (false, Deed::Delete(0), true),
        (true, Deed::Rename(0), true),
        (false, Deed::Delete(0), true),
        (true, Deed::Move(0, 0), true),
    ]);
    assert_eq!(world.file.num_entries(), 1);
}

/// The same with the folder it is in.
#[test]
fn what_came_back_with_its_folder_stays() {
    let world = play(&[
        (false, Deed::AddInNew, true),
        (true, Deed::Rename(0), true),
        (true, Deed::DeleteFolder(1), true),
        (false, Deed::Rename(0), true),
        (true, Deed::Delete(0), true),
        (false, Deed::RestoreFolder(1), true),
    ]);
    assert_eq!(world.file.num_entries(), 1);
}

/// Both delete something before they know of the other's bin.
#[test]
fn two_first_bins_become_one() {
    let world = play(&[
        (false, Deed::Add(0), true),
        (true, Deed::Add(0), true),
        (false, Deed::Rename(0), true),
        (false, Deed::Delete(0), false),
        (true, Deed::Delete(0), true),
    ]);
    let ids: Vec<EntryId> = world.file.iter_all_entries().map(|e| e.id()).collect();
    assert_eq!(ids.len(), 2);
    assert!(ids.iter().all(|id| in_bin(&world.file, *id)));
}

/// The same within one second, where no time says which bin is newer.
#[test]
fn two_first_bins_of_one_second() {
    for _ in 0..32 {
        let mut world = World::new();
        let step = |second, deed, pause, saves| Step {
            second,
            deed,
            pause,
            saves,
        };
        for step in [
            step(false, Deed::Add(0), 0, true),
            step(true, Deed::Rename(0), 0, true),
            step(false, Deed::Delete(0), 0, true),
            step(true, Deed::Delete(0), 0, true),
            step(false, Deed::Password(0), 0, true),
            step(true, Deed::Password(0), 1, true),
        ] {
            world.step(&step).unwrap();
        }
        world.settle().unwrap();
        let id = world.file.iter_all_entries().next().unwrap().id();
        assert!(in_bin(&world.file, id));
    }
}

/// Files in a past state come along too.
#[test]
fn a_past_with_files_grew_elsewhere() {
    let mut start = Database::new();
    let at = |s| Some(Times::epoch() + Duration::from_secs(s));
    let id = {
        let mut root = start.root_mut();
        let mut entry = root.add_entry();
        entry.set_protected(fields::PASSWORD, "new");
        entry.times.last_modification = at(50);
        entry.id()
    };
    let mut other = start.clone();
    other.entry_mut(id).unwrap().edit_tracking(|e| {
        let mut e = e.as_mut();
        e.set_protected(fields::PASSWORD, "old");
        e.add_attachment("codes.txt", Value::protected(b"1234".to_vec()));
        e.times.last_modification = at(20);
    });
    let theirs = merged(&start, &other).unwrap();
    for (a, b) in [(&start, &theirs), (&theirs, &start)] {
        let both = merged(a, b).unwrap();
        let entry = both.entry(id).unwrap();
        assert_eq!(entry.get(fields::PASSWORD), Some("new"));
        let old: Vec<_> = past(&entry)
            .filter(|p| p.get(fields::PASSWORD) == Some("old"))
            .collect();
        assert_eq!(old.len(), 1);
        let file = old[0].attachment_by_name("codes.txt").unwrap();
        assert_eq!(**file.data, *b"1234");
        assert!(past(&entry).all(|p| p.times.last_modification != at(49)));
    }
}
