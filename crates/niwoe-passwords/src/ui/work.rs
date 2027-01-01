//! What takes a while and goes on threads: opening, saving, making a
//! database, asking for files.

use std::cell::Cell;
use std::io::ErrorKind;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use niwoe_i18n::t;
use niwoe_vault::{cipher, key_file, Error, NotTaken, Unlock, Vault};
use zeroize::Zeroizing;

use super::app::State;
use super::edit::{self, Job, Saved};
use super::{in_thread, kept, Got, Ui};
use crate::settings::Yubikey;

impl Ui {
    pub(super) fn unlock(&mut self) {
        let State::Locked(locked) = &mut self.app.state else {
            return;
        };
        let password = std::mem::replace(&mut locked.password, niwoe_sys::password::new());
        let settings = self.app.settings.clone();
        let got = self.got.clone();
        self.follow_touch();
        in_thread("open", move || {
            let stick = settings.yubikey.map(Yubikey::stick);
            let unlock = Unlock {
                password: &password,
                key_file: settings.key_file.as_deref(),
                stick: stick.as_ref(),
            };
            let path = settings.database.unwrap_or_default();
            let opened = answered(|| {
                let mut vault = Box::new(Vault::open(&path, &unlock, &kept())?);
                let waited = vault.take_waiting();
                Ok((vault, waited))
            });
            let _ = got.send(Got::Opened(opened, password));
        });
    }

    /// Do `job` on a copy and write that: what is open stays as it is until
    /// the file is. `leaving`: the window locks or closes and nobody will see
    /// how it ended, so what was typed is put away at home first.
    pub(super) fn save(&mut self, job: Job, leaving: bool) {
        let State::Open(open) = &self.app.state else {
            return;
        };
        if std::mem::replace(&mut self.saving, true) {
            if let (Job::Put(change), true) = (job, leaving) {
                // The server may never answer the one before.
                let mut vault = open.vault.clone();
                in_thread("put-away", move || {
                    vault.put(&change);
                    if !vault.asks_stick() {
                        if let Err(e) = vault.wait() {
                            tracing::warn!("not kept at home: {e}");
                        }
                    }
                });
            }
            return self.tell(t!("Another change is still being saved").into());
        }
        let mut vault = Box::new(open.vault.clone());
        self.app.set_busy(true);
        let got = self.got.clone();
        let bin = t!("Trash");
        self.follow_touch();
        in_thread("save", move || {
            let waits = Cell::new(false);
            // Something older waits there too: it may not go with this.
            let older = vault.waits();
            let saved = answered(|| {
                let typed = matches!(job, Job::Put(_));
                if let Job::Key(new) = job {
                    let stick = new.yubikey.map(Yubikey::stick);
                    let unlock = Unlock {
                        password: &new.password,
                        key_file: new.key_file.as_deref(),
                        stick: stick.as_ref(),
                    };
                    let taken = vault.rekey(&new.current, &unlock)?;
                    return Ok(Saved {
                        vault,
                        id: None,
                        folder: None,
                        taken,
                        key: Some((new.key_file.clone(), new.yubikey)),
                    });
                }
                let mut folder = None;
                let id = match job {
                    Job::Renew => {
                        vault.strengthen(cipher::measured_rounds());
                        None
                    }
                    Job::Key(_) => None,
                    Job::Put(change) => vault.put(&change),
                    Job::Delete(id) => {
                        vault.delete(id, bin);
                        None
                    }
                    Job::Rename(id, name) => {
                        folder = Some(id).filter(|id| vault.rename(*id, &name));
                        None
                    }
                    Job::DeleteFolder(id) => {
                        vault.delete_folder(id, bin);
                        None
                    }
                    Job::Restore(id) => {
                        folder = Some(id).filter(|id| vault.restore_folder(*id));
                        None
                    }
                };
                let taken = write(&mut vault, typed, leaving, &waits)?;
                Ok(Saved {
                    vault,
                    id,
                    folder,
                    taken,
                    key: None,
                })
            });
            let _ = got.send(Got::Saved(saved.map_err(|e| (e, waits.get(), older))));
        });
    }

    pub(super) fn saved(&mut self, saved: Result<Saved, (Error, bool, bool)>) {
        self.saving = false;
        let closing = std::mem::take(&mut self.closing);
        match saved {
            Ok(saved) => {
                self.running = !closing;
                let taken = saved.taken;
                let rekeyed = saved.key.is_some();
                // Also when it was locked meanwhile: it opens with that only.
                if rekeyed {
                    self.app.reopen.forget();
                }
                if self.app.rekeyed(&saved) {
                    self.app.settings.save();
                }
                if let State::Open(_) = &self.app.state {
                    self.app.saved(saved);
                    self.tell(match taken {
                        _ if rekeyed => t!("The new master password is set").into(),
                        true => t!("Saved, with changes from another device").into(),
                        false => t!("Saved").into(),
                    });
                }
            }
            Err((e, waits, older)) => {
                tracing::warn!("not saved: {e}, waits at home: {waits}");
                if waits && !older {
                    self.app.still_typed();
                }
                if let State::Locked(locked) = &mut self.app.state {
                    locked.error = Some(match waits {
                        true => t!("Not in the file yet, kept here encrypted").into(),
                        false => edit::trouble(&e),
                    });
                } else if !self.app.not_saved(&e) {
                    self.tell(edit::trouble(&e));
                }
            }
        }
    }

    pub(super) fn pick(
        &mut self,
        title: &'static str,
        near: Option<PathBuf>,
        then: fn(Option<PathBuf>) -> Got,
    ) {
        self.ask(then, move || {
            let dir = near.as_deref().and_then(Path::parent);
            niwoe_client::choose::file(title, dir.filter(|d| d.is_dir()))
        });
    }

    /// Ask the user for a path, one question at a time.
    pub(super) fn ask(
        &mut self,
        then: impl FnOnce(Option<PathBuf>) -> Got + Send + 'static,
        ask: impl FnOnce() -> std::io::Result<Option<PathBuf>> + Send + 'static,
    ) {
        if std::mem::replace(&mut self.asking, true) {
            return;
        }
        let got = self.got.clone();
        in_thread("choose", move || {
            let _ = got.send(match ask() {
                Ok(picked) => then(picked),
                Err(e) => {
                    tracing::warn!("file dialog: {e}");
                    Got::NoDialog
                }
            });
        });
    }

    /// Ask where a new key file shall be, and make it there.
    pub(super) fn make_key(&mut self) {
        // At home, not beside the database: who gets that would get both.
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let dir = home.unwrap_or_else(|| "/".into());
        let name = format!("{}.keyx", t!("Passwords"));
        let make = |path: Option<PathBuf>| {
            let Some(path) = path.map(|p| with_ending(p, "keyx")) else {
                return Got::NewKey(None);
            };
            match key_file::make(&path) {
                Ok(()) => Got::NewKey(Some(path)),
                Err(e) => Got::NoKey(e),
            }
        };
        self.ask(make, move || {
            niwoe_client::choose::place(t!("New key file"), &dir, &name)
        });
    }

    /// Make the new database at `path`.
    pub(super) fn make(&mut self, path: PathBuf) {
        let State::Locked(locked) = &mut self.app.state else {
            return;
        };
        let Some(new) = locked.new.as_ref().filter(|_| !locked.busy) else {
            return;
        };
        // It could be changed while the dialog was open.
        if let Some(wrong) = new.wrong() {
            locked.error = Some(wrong.into());
            return;
        }
        let path = with_ending(path, "kdbx");
        let password = Zeroizing::new(new.passwords[0].to_string());
        let (key_file, manual) = (new.key_file.clone(), new.manual);
        locked.busy = true;
        locked.error = None;
        let got = self.got.clone();
        in_thread("create", move || {
            let unlock = Unlock {
                password: &password,
                key_file: key_file.as_deref(),
                stick: None,
            };
            let made = answered(|| {
                let config = match manual {
                    Some(manual) => manual.config(),
                    None => cipher::recommended(cipher::measured_rounds()),
                };
                Vault::create(&path, &unlock, &kept(), config)
            });
            let _ = got.send(Got::Made(made.map(Box::new), path, key_file));
        });
    }

    pub(super) fn made(
        &mut self,
        made: Result<Box<Vault>, Error>,
        path: PathBuf,
        key_file: Option<PathBuf>,
    ) {
        // Locked while it was made: then it stays locked.
        let waits = matches!(&self.app.state, State::Locked(l) if l.busy);
        match made {
            Ok(_) if matches!(self.app.state, State::Open(_)) => {}
            Ok(vault) => {
                self.app.settings.database = Some(path);
                self.app.settings.key_file = key_file;
                self.app.settings.yubikey = None;
                self.app.settings.save();
                if waits {
                    self.app.open(*vault);
                    self.alive();
                }
            }
            Err(e) => {
                tracing::warn!("not made: {e}");
                if let State::Locked(locked) = &mut self.app.state {
                    locked.busy = false;
                    locked.error = Some(not_made(&e));
                }
            }
        }
    }
}

/// Write `vault`. What was typed also goes home, encrypted: before, when
/// the window is `leaving` (a server may not answer for minutes), or when it
/// fails, as the window may be locked by then. `waits` says whether it is
/// there. A YubiKey is not asked twice before.
fn write(vault: &mut Vault, typed: bool, leaving: bool, waits: &Cell<bool>) -> Result<bool, Error> {
    let put_away = |vault: &Vault| match vault.wait() {
        Ok(()) => waits.set(true),
        Err(e) => tracing::warn!("not kept at home: {e}"),
    };
    if typed && leaving && !vault.asks_stick() {
        put_away(vault);
    }
    let written = vault.save();
    match &written {
        Ok(_) => vault.forget_waiting(),
        Err(Error::Stick(_)) => {}
        Err(_) if typed && !waits.get() => put_away(vault),
        Err(_) => {}
    }
    written
}

/// What came of changes that waited at home, for people.
pub(super) fn waited(waited: &Result<bool, NotTaken>) -> Option<String> {
    match waited {
        Ok(false) => None,
        Ok(true) => Some(t!("Saved what you typed before it locked").into()),
        Err(NotTaken { error, place }) => {
            tracing::warn!("what waited was not written: {error}");
            Some(t!(
                "Typed before it locked, still only here: {place}",
                place = place.parent().unwrap_or(place).display()
            ))
        }
    }
}

/// A panic is an answer too: without one the window would wait for ever.
fn answered<T>(work: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or(Err(Error::NotVerified))
}

pub(super) fn not_made(error: &Error) -> String {
    match error {
        Error::Io(e) => match e.kind() {
            ErrorKind::AlreadyExists => t!("There is a file of that name, it stays").into(),
            ErrorKind::PermissionDenied | ErrorKind::ReadOnlyFilesystem => {
                t!("Not saved: you may not write there").into()
            }
            _ => t!("Not saved: {error}", error = e),
        },
        _ => edit::trouble(error),
    }
}

/// Programs know a file by the end of its name.
fn with_ending(path: PathBuf, ending: &str) -> PathBuf {
    let ends = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case(ending));
    if ends {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".");
    name.push(ending);
    name.into()
}

#[cfg(test)]
mod tests {
    use super::{answered, with_ending, write};
    use crate::ui::app::State;
    use crate::ui::tests::open;
    use std::cell::Cell;

    /// The folder of the database `open` makes is gone after it: a server
    /// that does not answer.
    #[test]
    fn what_was_typed_waits_at_home_when_the_file_is_out_of_reach() {
        for leaving in [true, false] {
            let app = open(&format!("waits-{leaving}"));
            let State::Open(o) = &app.state else { panic!() };
            let mut vault = o.vault.clone();
            for typed in [false, true] {
                let waits = Cell::new(false);
                assert!(write(&mut vault, typed, leaving, &waits).is_err());
                assert_eq!(waits.get(), typed);
                assert_eq!(vault.waiting_place().exists(), typed);
            }
            let kept = vault.waiting_place();
            let place = kept.parent().and_then(std::path::Path::parent).unwrap();
            std::fs::remove_dir_all(place).unwrap();
        }
    }

    #[test]
    fn a_thread_that_panics_still_answers() {
        let fails = || -> Result<(), super::Error> { panic!("on purpose") };
        assert!(answered(fails).is_err());
    }

    #[test]
    fn a_database_has_its_ending_once() {
        for (typed, name) in [("a", "a.kdbx"), ("a.KDBX", "a.KDBX"), ("a.b", "a.b.kdbx")] {
            assert_eq!(with_ending(typed.into(), "kdbx").to_str(), Some(name));
        }
    }
}
