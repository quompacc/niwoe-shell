//! Throwing away, bringing back, deleting for good.

use std::io;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};

use niwoe_folder::trash;
use niwoe_i18n::t;

use super::{Run, Undo};

impl Run<'_> {
    pub(super) fn trash_all(&mut self, items: &[PathBuf]) {
        let mut stored = Vec::new();
        for item in items {
            if self.stopped() {
                break;
            }
            self.at(item);
            if trash::mount_in(item).is_some() {
                self.fail_with(item, t!("A drive is mounted in it."));
                continue;
            }
            match trash::put(item) {
                Ok(to) => stored.push(to),
                Err(e) if e.kind() == io::ErrorKind::Unsupported => {
                    self.out.no_trash.push(item.clone());
                }
                Err(e) => self.fail(item, &e),
            }
        }
        if !stored.is_empty() {
            self.out.undo = Some(Undo::Restore(stored));
        }
    }

    pub(super) fn restore_all(&mut self, stored: &[PathBuf]) {
        for path in stored {
            if self.stopped() {
                break;
            }
            let Some(thrown) = trash::look(path) else {
                self.fail_with(path, t!("Where it was is not known."));
                continue;
            };
            if self.bring(path, &thrown.original) {
                trash::forget(path);
            }
        }
        // Brought back is where it belongs: nothing to take back.
        self.moved.clear();
    }

    pub(super) fn delete_all(&mut self, items: &[PathBuf]) {
        for item in items {
            if self.stopped() {
                break;
            }
            self.at(item);
            if trash::mount_in(item).is_some() {
                self.fail_with(item, t!("A drive is mounted in it."));
                continue;
            }
            let known = trash::holds(item);
            match delete(item) {
                Ok(()) if known => trash::forget(item),
                Ok(()) => {}
                Err(e) => self.fail(item, &e),
            }
        }
    }
}

fn delete(path: &Path) -> io::Result<()> {
    if !std::fs::symlink_metadata(path)?.is_dir() {
        return std::fs::remove_file(path);
    }
    match std::fs::remove_dir_all(path) {
        Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
            // Folders their owner may not write to (caches of build tools).
            open_up(path);
            std::fs::remove_dir_all(path)
        }
        done => done,
    }
}

/// Take away a hidden folder of our own.
pub(super) fn clear(part: &Path) {
    if let Err(e) = delete(part) {
        if e.kind() != io::ErrorKind::NotFound {
            tracing::warn!(?part, "not removed: {e}");
        }
    }
}

fn open_up(dir: &Path) {
    let _ = std::fs::set_permissions(dir, std::fs::Permissions::from_mode(0o700));
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            open_up(&entry.path());
        }
    }
}
