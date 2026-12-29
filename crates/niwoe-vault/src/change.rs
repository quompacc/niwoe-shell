//! Changing entries as a person does in a form: all fields at once, the
//! folder, into the bin and out of it.

use keepass::db::{fields, Entry, EntryId, GroupId, Times};
use keepass::Database;
use zeroize::Zeroizing;

use crate::Vault;

/// KeePass programs expect these in every entry, if only empty.
const USUAL: [&str; 5] = [
    fields::TITLE,
    fields::USERNAME,
    fields::PASSWORD,
    fields::URL,
    fields::NOTES,
];
/// The sign of a bin among KeePass's own icons.
const BIN_ICON: usize = 43;

pub struct Filled {
    pub name: String,
    pub value: Zeroizing<String>,
    /// Hidden until asked for.
    pub secret: bool,
}

pub enum Folder {
    There(GroupId),
    /// To be made, beside the outermost ones.
    New(String),
}

/// An entry as it shall be.
pub struct Change {
    /// None makes a new one.
    pub id: Option<EntryId>,
    pub folder: Folder,
    /// All fields: one that is missing here goes.
    pub fields: Vec<Filled>,
}

/// The recycle bin, if there is one.
pub fn bin(db: &Database) -> Option<GroupId> {
    let uuid = db.meta.recyclebin_uuid?;
    let mut groups = db.iter_all_groups();
    groups.find(|g| g.id().uuid() == uuid).map(|g| g.id())
}

/// Whether the entry lies in the bin, in a folder of it or not.
pub fn in_bin(db: &Database, id: EntryId) -> bool {
    let (Some(bin), Some(entry)) = (bin(db), db.entry(id)) else {
        return false;
    };
    let mut at = Some(entry.parent().id());
    while let Some(id) = at {
        if id == bin {
            return true;
        }
        at = db.group(id).and_then(|g| g.parent().map(|p| p.id()));
    }
    false
}

/// Whether deleting the entry is for ever: it is in the bin already, or the
/// database shall have none.
pub fn for_ever(db: &Database, id: EntryId) -> bool {
    db.meta.recyclebin_enabled == Some(false) || in_bin(db, id)
}

impl Vault {
    /// Make or change an entry; its state before goes to its history. None
    /// when the entry or its folder is no longer there.
    pub fn put(&mut self, change: &Change) -> Option<EntryId> {
        let db = self.db_mut();
        if change.id.is_some_and(|id| db.entry(id).is_none()) {
            return None;
        }
        let folder = match &change.folder {
            Folder::There(id) => db.group(*id)?.id(),
            Folder::New(name) => {
                let mut root = db.root_mut();
                let mut group = root.add_group();
                group.name.clone_from(name);
                group.is_expanded = true;
                group.as_ref().id()
            }
        };
        let Some(id) = change.id else {
            let mut group = db.group_mut(folder)?;
            let mut entry = group.add_entry();
            for name in USUAL {
                match name == fields::PASSWORD {
                    true => entry.set_protected(name, ""),
                    false => entry.set_unprotected(name, ""),
                }
            }
            write(&mut entry, &change.fields);
            return Some(entry.id());
        };
        move_to(db, id, folder);
        if db.entry(id).is_some_and(|e| differs(&e, &change.fields)) {
            self.edit(id, |entry| {
                let mut entry = entry.as_mut();
                let before = password(&entry);
                write(&mut entry, &change.fields);
                let now = Times::now();
                // Told to change it, and done: that reminder is over.
                let over = entry.times.expires == Some(true) && entry.times.expiry <= now;
                if over && password(&entry) != before {
                    entry.times.expires = Some(false);
                }
                entry.times.last_modification = Some(now);
            });
        }
        Some(id)
    }

    /// Put an entry into the bin, which is made if there is none and then
    /// called `name`. What is there already goes for ever.
    pub fn delete(&mut self, id: EntryId, name: &str) -> bool {
        let db = self.db_mut();
        if db.entry(id).is_none() {
            return false;
        }
        if for_ever(db, id) {
            if let Some(mut entry) = db.entry_mut(id) {
                // Tracked, so other devices delete it too.
                entry.track_changes().remove();
            }
            return true;
        }
        let bin = bin(db).unwrap_or_else(|| {
            let mut root = db.root_mut();
            let mut group = root.add_group();
            group.name = name.into();
            group.enable_searching = Some(false);
            group.enable_autotype = Some(false);
            group.set_icon_builtin(BIN_ICON);
            let id = group.as_ref().id();
            db.meta.recyclebin_uuid = Some(id.uuid());
            db.meta.recyclebin_enabled = Some(true);
            db.meta.recyclebin_changed = Some(Times::now());
            id
        });
        move_to(db, id, bin);
        true
    }
}

fn password(entry: &Entry) -> Zeroizing<String> {
    Zeroizing::new(entry.get(fields::PASSWORD).unwrap_or_default().to_owned())
}

fn move_to(db: &mut Database, id: EntryId, folder: GroupId) {
    let Some(mut entry) = db.entry_mut(id) else {
        return;
    };
    if entry.as_ref().parent().id() != folder && entry.move_to(folder).is_ok() {
        // Other devices follow the newer move.
        entry.times.location_changed = Some(Times::now());
    }
}

fn differs(entry: &Entry, filled: &[Filled]) -> bool {
    let changed = |f: &Filled| {
        let was = entry.fields.get(&f.name);
        was.map_or("", |v| v.as_str()) != f.value.as_str()
            || was.is_some_and(|v| !v.is_empty() && v.is_protected() != f.secret)
    };
    let gone = |name: &String| !filled.iter().any(|f| f.name == *name);
    let mut there = entry.fields.iter().filter(|(_, v)| !v.is_empty());
    filled.iter().any(changed) || there.any(|(name, _)| gone(name))
}

fn write(entry: &mut Entry, filled: &[Filled]) {
    let stays = |name: &str| {
        let filled = filled.iter().find(|f| f.name == name);
        USUAL.contains(&name) || filled.is_some_and(|f| !f.value.is_empty())
    };
    entry.fields.retain(|name, _| stays(name));
    for f in filled.iter().filter(|f| stays(&f.name)) {
        match f.secret {
            true => entry.set_protected(&f.name, f.value.as_str()),
            false => entry.set_unprotected(&f.name, f.value.as_str()),
        }
    }
}
