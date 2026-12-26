//! Copying and moving. A file is written under a hidden name and gets its
//! own only when it is whole. Over to another drive, the originals go only
//! after the copies are safely written.

use std::fs::{File, Metadata, OpenOptions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};

use niwoe_folder::{disk, format, trash};
use niwoe_i18n::t;
use niwoe_sys::{copy, rename};

use super::{exists, free, Answer, Clash, Run, Undo};

/// To another drive so much is written at a time before it has to be there:
/// the progress shows what is on the stick, not what waits in memory.
const FLUSH: u64 = 64 * 1024 * 1024;

/// Something copied that goes from its old place once the copy is safe.
pub(super) struct Copied {
    from: PathBuf,
    target: PathBuf,
    /// As it was when it was read.
    was: Metadata,
}

impl Copied {
    /// Whether it still is what was copied, and the copy is all of it.
    fn safe(&self) -> bool {
        let same = |a: &Metadata, b: &Metadata| {
            let id = |m: &Metadata| (m.dev(), m.ino(), m.len(), m.mtime(), m.mtime_nsec());
            id(a) == id(b)
        };
        let whole = |copy: Metadata| !self.was.is_file() || copy.len() == self.was.len();
        std::fs::symlink_metadata(&self.from).is_ok_and(|now| same(&now, &self.was))
            && std::fs::symlink_metadata(&self.target).is_ok_and(whole)
    }
}

/// What came of one thing.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Placed {
    /// All of it is at its new place.
    Whole,
    /// Something was left out, failed or was stopped.
    Part,
}

impl Run<'_> {
    pub(super) fn place_all(&mut self, items: &[PathBuf], to: &Path, moving: bool) {
        let device = match std::fs::metadata(to) {
            Ok(m) if m.is_dir() => m.dev(),
            Ok(_) => return self.fail(to, &io::ErrorKind::NotADirectory.into()),
            Err(e) => return self.fail(to, &e),
        };
        // What stays on its drive is only renamed; the rest is counted.
        let mut far = false;
        for item in items {
            let there = std::fs::symlink_metadata(item).is_ok_and(|m| m.dev() == device);
            far |= !there;
            if !(moving && there) {
                self.count(item);
            }
        }
        if let (true, Some((_, room))) = (far, disk::space(to)) {
            let need = self.progress.total;
            if need > room {
                let (need, room) = (format::size(need), format::size(room));
                let text = t!(
                    "Not enough room: {need} needed, {room} free.",
                    need = need,
                    room = room
                );
                return self.fail_with(to, text);
            }
        }
        let mut made = Vec::new();
        for item in items {
            if self.stopped() {
                break;
            }
            let Some(name) = item.file_name() else {
                continue;
            };
            let mut target = to.join(name);
            if item.parent() == Some(to) || same_folder(item, to) {
                if moving {
                    continue;
                }
                target = free(&target);
            }
            let before = self.out.made.len();
            self.place(item, &target, moving, &mut made);
            // Only the things themselves are chosen, not what is in them.
            self.out.made.truncate(before);
            if exists(&target) {
                self.out.made.push(target);
            }
        }
        if far {
            if let Err(e) = copy::settle(to) {
                self.fail(to, &e);
            }
        }
        if !moving && !made.is_empty() {
            self.out.undo = Some(Undo::Throw(made));
        }
    }

    pub(super) fn count(&mut self, path: &Path) {
        let mut open = vec![path.to_owned()];
        while let Some(path) = open.pop() {
            if self.stopped() {
                return;
            }
            let Ok(meta) = std::fs::symlink_metadata(&path) else {
                continue;
            };
            if meta.is_dir() {
                let inside = std::fs::read_dir(&path).into_iter().flatten().flatten();
                open.extend(inside.map(|e| e.path()));
            } else if meta.is_file() {
                self.progress.total += meta.len();
            }
        }
    }

    /// Put one thing at `target`. `made` collects what was not there
    /// before, `moved` where moved things were.
    pub(super) fn place(
        &mut self,
        from: &Path,
        target: &Path,
        moving: bool,
        made: &mut Vec<PathBuf>,
    ) -> Placed {
        self.at(from);
        let meta = match std::fs::symlink_metadata(from) {
            Ok(meta) => meta,
            Err(e) => {
                self.fail(from, &e);
                return Placed::Part;
            }
        };
        if meta.is_dir() && inside(target, from) {
            self.fail_with(from, t!("A folder cannot be put into itself."));
            return Placed::Part;
        }
        if moving && meta.is_dir() && trash::mount_in(from).is_some() {
            self.fail_with(from, t!("A drive is mounted in it."));
            return Placed::Part;
        }
        let mut target = target.to_owned();
        let mut over = false;
        if let Ok(old) = std::fs::symlink_metadata(&target) {
            if (old.dev(), old.ino()) == (meta.dev(), meta.ino()) {
                self.fail_with(from, t!("It is the same file."));
                return Placed::Part;
            }
            let clash = match (meta.is_dir(), old.is_dir()) {
                (true, true) => Clash::Folder,
                (false, false) => Clash::File,
                _ => Clash::Mixed,
            };
            match self.ask(clash, from, &target) {
                Answer::KeepBoth => target = free(&target),
                Answer::Replace if clash == Clash::Folder => {
                    return self.merge(from, &target, moving, made);
                }
                // A link in the place of what it leads to would lead to itself.
                Answer::Replace if clash == Clash::File && leads_to(from, &meta, &old) => {
                    self.fail_with(from, t!("It is the same file."));
                    return Placed::Part;
                }
                Answer::Replace if clash == Clash::File => over = true,
                _ => {
                    self.skip(from);
                    return Placed::Part;
                }
            }
        }
        if moving {
            let done = match over {
                true => std::fs::rename(from, &target),
                false => rename::new(from, &target),
            };
            match done {
                Ok(()) => {
                    self.moved.push((target, from.to_owned()));
                    return Placed::Whole;
                }
                Err(e) if e.raw_os_error() == Some(libc::EXDEV) => {}
                Err(e) => {
                    self.fail(from, &e);
                    return Placed::Part;
                }
            }
        }
        self.copied.clear();
        self.begun = None;
        let mut placed = self.duplicate(from, &target, &meta, over);
        if self.stopped() && meta.is_dir() && placed == Placed::Part {
            // Half a folder helps nobody. Only one made here: somebody else
            // may have been quicker with the name.
            if self.begun.take().is_some_and(|begun| begun == target) {
                let _ = std::fs::remove_dir_all(&target);
            }
            return Placed::Part;
        }
        if moving && placed == Placed::Whole {
            placed = self.leave(from, &target);
        }
        if exists(&target) && !over {
            made.push(target);
        }
        placed
    }

    /// What is left out counts as done.
    fn skip(&mut self, from: &Path) {
        let before = std::mem::take(&mut self.progress.total);
        self.count(from);
        self.progress.done += self.progress.total;
        self.progress.total = before;
        self.progress.done = self.progress.done.min(before);
    }

    /// The copy is whole: once it is written, the original goes. Only what
    /// was copied and has not changed since; what came into a folder or was
    /// saved meanwhile stays where it is.
    pub(super) fn leave(&mut self, from: &Path, target: &Path) -> Placed {
        let copied = std::mem::take(&mut self.copied);
        let mut failed = copy::settle(target.parent().unwrap_or(target)).err();
        let mut stays = false;
        for one in &copied {
            if failed.is_some() {
                break;
            }
            let gone = match one.was.is_dir() {
                // Its content went before it.
                true => match std::fs::remove_dir(&one.from) {
                    Err(e) if e.raw_os_error() == Some(libc::ENOTEMPTY) => {
                        stays = true;
                        Ok(())
                    }
                    done => done,
                },
                false if one.safe() => std::fs::remove_file(&one.from),
                false => {
                    stays |= exists(&one.from);
                    Ok(())
                }
            };
            failed = gone.err().filter(|e| e.kind() != io::ErrorKind::NotFound);
        }
        match failed {
            Some(e) => self.fail(from, &e),
            None if stays => {
                let text = t!("Something in it changed meanwhile. That is still at the old place.");
                self.fail_with(from, text);
            }
            None => {
                self.moved.push((target.to_owned(), from.to_owned()));
                return Placed::Whole;
            }
        }
        Placed::Part
    }

    /// The content of one folder into another that is there.
    fn merge(
        &mut self,
        from: &Path,
        target: &Path,
        moving: bool,
        made: &mut Vec<PathBuf>,
    ) -> Placed {
        let names = match read(from) {
            Ok(names) => names,
            Err(e) => {
                self.fail(from, &e);
                return Placed::Part;
            }
        };
        let mut placed = Placed::Whole;
        for name in names {
            if self.stopped() {
                return Placed::Part;
            }
            if self.place(&from.join(&name), &target.join(&name), moving, made) == Placed::Part {
                placed = Placed::Part;
            }
        }
        if moving && placed == Placed::Whole {
            // Empty now; what came into it meanwhile stays.
            let _ = std::fs::remove_dir(from);
        }
        placed
    }

    /// A copy at a place that is free (or, for a file, to be taken `over`).
    fn duplicate(&mut self, from: &Path, target: &Path, meta: &Metadata, over: bool) -> Placed {
        let kind = meta.file_type();
        let done = if kind.is_dir() {
            return self.duplicate_folder(from, target, meta);
        } else if kind.is_symlink() {
            self.link(from, target, over).map(|()| {
                copy::times(target, meta);
                true
            })
        } else if kind.is_file() {
            self.file(from, target, meta, over)
        } else {
            self.fail_with(from, t!("This is no file that can be copied."));
            return Placed::Part;
        };
        match done {
            Ok(true) => {
                self.keep_in_mind(from, target, meta);
                Placed::Whole
            }
            Ok(false) => Placed::Part,
            Err(e) => {
                self.fail(from, &e);
                Placed::Part
            }
        }
    }

    fn keep_in_mind(&mut self, from: &Path, target: &Path, meta: &Metadata) {
        self.copied.push(Copied {
            from: from.to_owned(),
            target: target.to_owned(),
            was: meta.clone(),
        });
    }

    fn duplicate_folder(&mut self, from: &Path, target: &Path, meta: &Metadata) -> Placed {
        // Closed to others until its own rights are set at the end.
        let made = std::fs::DirBuilder::new().mode(0o700).create(target);
        if made.is_ok() && self.begun.is_none() {
            self.begun = Some(target.to_owned());
        }
        let names = match made.and_then(|()| read(from)) {
            Ok(names) => names,
            Err(e) => {
                self.fail(from, &e);
                return Placed::Part;
            }
        };
        let mut placed = Placed::Whole;
        for name in names {
            if self.stopped() {
                return Placed::Part;
            }
            let (from, target) = (from.join(&name), target.join(&name));
            self.at(&from);
            let one = match std::fs::symlink_metadata(&from) {
                Ok(meta) => self.duplicate(&from, &target, &meta, false),
                Err(e) => {
                    self.fail(&from, &e);
                    Placed::Part
                }
            };
            if one == Placed::Part {
                placed = Placed::Part;
            }
        }
        rights(target, meta);
        copy::times(target, meta);
        self.keep_in_mind(from, target, meta);
        placed
    }

    fn link(&self, from: &Path, target: &Path, over: bool) -> io::Result<()> {
        let to = std::fs::read_link(from)?;
        let part = part(target);
        std::os::unix::fs::symlink(to, &part)?;
        finish(&part, target, over)
    }

    /// Whether the file was copied to its end.
    fn file(
        &mut self,
        from: &Path,
        target: &Path,
        meta: &Metadata,
        over: bool,
    ) -> io::Result<bool> {
        let source = OpenOptions::new()
            .read(true)
            // Not what took its place meanwhile, and no waiting for a pipe.
            .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK)
            .open(from)?;
        let part = part(target);
        let copy = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&part)?;
        let done = self.fill(&source, &copy, meta);
        let done = done.and_then(|whole| {
            if whole {
                copy::attributes(&source, &copy);
                rights(&part, meta);
                // A drive in the network may only say now that it failed.
                copy::close(copy)?;
                copy::times(&part, meta);
                finish(&part, target, over)?;
            }
            Ok(whole)
        });
        if !matches!(done, Ok(true)) {
            let _ = std::fs::remove_file(&part);
        }
        done
    }

    fn fill(&mut self, source: &File, to: &File, meta: &Metadata) -> io::Result<bool> {
        let far = to.metadata()?.dev() != meta.dev();
        let mut open = 0;
        let mut failed = Ok(());
        let whole = copy::content(source, to, &mut |n| {
            self.progress.done += n;
            open += n;
            if far && open >= FLUSH {
                open = 0;
                failed = to.sync_data();
            }
            self.report();
            failed.is_ok() && !self.stopped()
        })?;
        failed?;
        Ok(whole)
    }

    /// Move `now` back to `was`, making folders that are gone and never
    /// replacing anything.
    pub(super) fn bring(&mut self, now: &Path, was: &Path) -> bool {
        let parent = was.parent().unwrap_or(was);
        if let Err(e) = std::fs::create_dir_all(parent) {
            self.fail(now, &e);
            return false;
        }
        let target = if exists(was) {
            free(was)
        } else {
            was.to_owned()
        };
        let before = self.moved.len();
        self.place(now, &target, true, &mut Vec::new());
        let done = self.moved.len() > before;
        if done {
            self.out.made.push(target);
        }
        done
    }
}

fn read(dir: &Path) -> io::Result<Vec<std::ffi::OsString>> {
    std::fs::read_dir(dir)?
        .map(|e| e.map(|e| e.file_name()))
        .collect()
}

/// The hidden name a file has until it is whole.
pub(super) fn part(target: &Path) -> PathBuf {
    let dir = target.parent().unwrap_or(target);
    let stamp = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_nanos() as u64);
    dir.join(format!(".niwoe-{:x}-{stamp:x}.part", std::process::id()))
}

fn finish(part: &Path, target: &Path, over: bool) -> io::Result<()> {
    let done = match over {
        true => std::fs::rename(part, target),
        false => rename::new(part, target),
    };
    if done.is_err() {
        let _ = std::fs::remove_file(part);
    }
    done
}

/// Read, write, run: never the special bits of another user's program. A
/// drive that keeps no rights is no failure.
fn rights(path: &Path, meta: &Metadata) {
    let mode = std::fs::Permissions::from_mode(meta.mode() & 0o777);
    let _ = std::fs::set_permissions(path, mode);
}

fn same_folder(item: &Path, to: &Path) -> bool {
    let id = |p: &Path| std::fs::metadata(p).ok().map(|m| (m.dev(), m.ino()));
    item.parent()
        .is_some_and(|p| id(p).is_some() && id(p) == id(to))
}

/// Whether `from` is a link to the file `old` is.
fn leads_to(from: &Path, meta: &Metadata, old: &Metadata) -> bool {
    let id = |m: &Metadata| (m.dev(), m.ino());
    meta.is_symlink() && std::fs::metadata(from).is_ok_and(|end| id(&end) == id(old))
}

/// Whether `target` would lie in `folder`.
fn inside(target: &Path, folder: &Path) -> bool {
    let real = |p: &Path| p.canonicalize().ok();
    match (target.parent().and_then(real), real(folder)) {
        (Some(target), Some(folder)) => target.starts_with(folder),
        _ => target.starts_with(folder),
    }
}
