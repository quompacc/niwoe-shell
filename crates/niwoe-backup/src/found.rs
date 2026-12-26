//! The backups that are in a place already, as people can tell them apart.

use crate::places::{is_repository, new_target, repositories, FOLDER};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub path: PathBuf,
    /// Its folder: account and computer when NIWOE made it.
    pub name: String,
    /// When something was added last; `None` while it is empty.
    pub last: Option<i64>,
}

/// The name of the backup in `target`.
pub fn name(target: &Path) -> String {
    target
        .file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}

/// Needs no key: restic keeps a file for each backup in `snapshots`.
fn last(repository: &Path) -> Option<i64> {
    std::fs::read_dir(repository.join("snapshots"))
        .ok()?
        .flatten()
        .filter_map(|entry| Some(entry.metadata().ok()?.mtime()))
        .max()
}

/// May block on a dead server; call it on a worker.
pub fn list(place: &Path) -> Vec<Found> {
    let found = repositories(place).into_iter();
    found
        .map(|path| Found {
            name: name(&path),
            last: last(&path),
            path,
        })
        .collect()
}

/// A folder for a new backup beside those that are there: "mara-pc", then
/// "mara-pc 2".
pub fn free_target(place: &Path, user: &str, host: &str) -> PathBuf {
    let first = new_target(place, user, host);
    let mut target = first.clone();
    let mut count = 2;
    while is_repository(&target) {
        target = first.with_file_name(format!("{} {count}", name(&first)));
        count += 1;
    }
    target
}

/// Whether NIWOE made the backup in `target`: only then its folder says
/// something its place does not.
pub fn is_ours(target: &Path) -> bool {
    target.parent().is_some_and(|dir| dir.ends_with(FOLDER))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_backup_never_takes_the_folder_of_another() {
        let place = std::env::temp_dir().join(format!("niwoe-found-{}", std::process::id()));
        let ours = free_target(&place, "mara", "pc");
        assert_eq!(ours, place.join("NIWOE-Sicherung/mara-pc"));
        assert!(list(&place).is_empty());
        std::fs::create_dir_all(ours.join("keys")).unwrap();
        std::fs::create_dir_all(ours.join("snapshots")).unwrap();
        std::fs::write(ours.join("config"), b"x").unwrap();
        let second = free_target(&place, "mara", "pc");
        assert_eq!(name(&second), "mara-pc 2");
        assert!(is_ours(&second) && !is_ours(&place));
        let there = list(&place);
        assert_eq!((there[0].name.as_str(), there[0].last), ("mara-pc", None));
        std::fs::write(ours.join("snapshots/ab"), b"x").unwrap();
        assert!(list(&place)[0].last.is_some_and(|at| at > 1_700_000_000));
        std::fs::remove_dir_all(&place).unwrap();
    }
}
