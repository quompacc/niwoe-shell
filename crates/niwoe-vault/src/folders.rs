//! Folders: another name, into the bin and out of it, and gone for ever.

use keepass::db::{GroupId, Times};
use keepass::Database;

use crate::change::{bin, bin_or_new, lies_in};
use crate::Vault;

/// Whether the folder is the bin or lies in it.
pub fn in_bin(db: &Database, id: GroupId) -> bool {
    bin(db).is_some_and(|bin| lies_in(db, id, bin))
}

/// Whether the folder has to stay as it is: the outermost one, the bin, and
/// one that has the bin in it, as other programs can make it.
pub fn is_fixed(db: &Database, id: GroupId) -> bool {
    id == db.root().id() || bin(db).is_some_and(|bin| lies_in(db, bin, id))
}

/// Whether deleting the folder is for ever.
pub fn for_ever(db: &Database, id: GroupId) -> bool {
    db.meta.recyclebin_enabled == Some(false) || in_bin(db, id)
}

/// Whether another folder beside this one is called `name`.
pub fn is_taken(db: &Database, id: GroupId, name: &str) -> bool {
    let name = name.to_lowercase();
    let group = db.group(id);
    let Some(beside) = group.as_ref().and_then(|g| g.parent()) else {
        return false;
    };
    let mut others = beside.groups().filter(|g| g.id() != id);
    others.any(|g| g.name.to_lowercase() == name)
}

impl Vault {
    /// Whether the folder has that name now.
    pub fn rename(&mut self, id: GroupId, name: &str) -> bool {
        let db = self.db_mut();
        if is_fixed(db, id) {
            return false;
        }
        let Some(mut group) = db.group_mut(id) else {
            return false;
        };
        if group.name != name {
            group.track_changes().edit(|g| {
                g.as_mut().name = name.to_owned();
            });
        }
        true
    }

    /// Put a folder into the bin with all that is in it. From there, or
    /// without a bin, it goes for ever. A bin that is made is called `name`.
    pub fn delete_folder(&mut self, id: GroupId, name: &str) -> bool {
        let db = self.db_mut();
        if db.group(id).is_none() || is_fixed(db, id) {
            return false;
        }
        if !for_ever(db, id) {
            let bin = bin_or_new(db, name);
            return move_to(db, id, bin);
        }
        // Tracked, so other devices delete it too.
        db.group_mut(id)
            .is_some_and(|mut g| g.track_changes().remove().is_ok())
    }

    /// Take a folder out of the bin: to where it was, or the top when that
    /// is gone or not known.
    pub fn restore_folder(&mut self, id: GroupId) -> bool {
        let db = self.db_mut();
        if is_fixed(db, id) || !in_bin(db, id) {
            return false;
        }
        let was = db
            .group(id)
            .and_then(|g| g.previous_parent().map(|p| p.id()));
        let was = was.filter(|was| db.group(*was).is_some() && !in_bin(db, *was));
        let to = was.unwrap_or_else(|| db.root().id());
        let back = move_to(db, id, to);
        if back {
            // Told of each entry too: another device may have deleted one of
            // them for ever, and would not see that it is wanted again.
            let now = Some(Times::now());
            let ids: Vec<_> = db
                .iter_all_entries()
                .map(|e| (e.id(), e.parent().id()))
                .collect();
            for (entry, folder) in ids {
                if lies_in(db, folder, id) {
                    if let Some(mut entry) = db.entry_mut(entry) {
                        entry.times.location_changed = now;
                    }
                }
            }
        }
        back
    }
}

fn move_to(db: &mut Database, id: GroupId, to: GroupId) -> bool {
    let Some(mut group) = db.group_mut(id) else {
        return false;
    };
    let moved = group.move_to(to).is_ok();
    if moved {
        // Other devices follow the newer move.
        group.times.location_changed = Some(Times::now());
    }
    moved
}
