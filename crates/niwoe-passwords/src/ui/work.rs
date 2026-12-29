//! What takes a while and goes on threads: opening, saving, making a
//! database, asking for files.

use std::io::ErrorKind;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};

use niwoe_i18n::t;
use niwoe_vault::{cipher, Error, Unlock, Vault};
use zeroize::Zeroizing;

use super::app::State;
use super::edit::{self, Job, Saved};
use super::{in_thread, kept, Got, Ui};

impl Ui {
    pub(super) fn unlock(&mut self) {
        let State::Locked(locked) = &mut self.app.state else {
            return;
        };
        let password = std::mem::replace(&mut locked.password, niwoe_sys::password::new());
        let settings = self.app.settings.clone();
        let got = self.got.clone();
        in_thread("open", move || {
            let unlock = Unlock {
                password: &password,
                key_file: settings.key_file.as_deref(),
            };
            let path = settings.database.unwrap_or_default();
            let opened = answered(|| Vault::open(&path, &unlock, &kept()));
            let _ = got.send(Got::Opened(opened.map(Box::new)));
        });
    }

    /// Do `job` on a copy and write that: what is open stays as it is until
    /// the file is.
    pub(super) fn save(&mut self, job: Job) {
        let State::Open(open) = &self.app.state else {
            return;
        };
        if std::mem::replace(&mut self.saving, true) {
            return self.tell(t!("Another change is still being saved").into());
        }
        let mut vault = Box::new(open.vault.clone());
        self.app.set_busy(true);
        let got = self.got.clone();
        let bin = t!("Trash");
        in_thread("save", move || {
            let saved = answered(move || {
                let id = match job {
                    Job::Renew => {
                        vault.strengthen(cipher::measured_rounds());
                        None
                    }
                    Job::Put(change) => vault.put(&change),
                    Job::Delete(id) => {
                        vault.delete(id, bin);
                        None
                    }
                };
                let taken = vault.save()?;
                Ok(Saved { vault, id, taken })
            });
            let _ = got.send(Got::Saved(saved));
        });
    }

    pub(super) fn saved(&mut self, saved: Result<Saved, Error>) {
        self.saving = false;
        let closing = std::mem::take(&mut self.closing);
        match saved {
            Ok(saved) => {
                self.running = !closing;
                let taken = saved.taken;
                if let State::Open(_) = &self.app.state {
                    self.app.saved(saved);
                    self.tell(match taken {
                        true => t!("Saved, with changes from another device").into(),
                        false => t!("Saved").into(),
                    });
                }
            }
            Err(e) => {
                tracing::warn!("not saved: {e}");
                if let State::Locked(locked) = &mut self.app.state {
                    locked.error = Some(edit::trouble(&e));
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
            crate::choose::file(title, dir.filter(|d| d.is_dir()))
        });
    }

    /// Ask the user for a path, one question at a time.
    pub(super) fn ask(
        &mut self,
        then: fn(Option<PathBuf>) -> Got,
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
        let path = with_ending(path);
        let password = Zeroizing::new(new.passwords[0].to_string());
        let (key_file, manual) = (new.key_file.clone(), new.manual);
        locked.busy = true;
        locked.error = None;
        let got = self.got.clone();
        in_thread("create", move || {
            let unlock = Unlock {
                password: &password,
                key_file: key_file.as_deref(),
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

/// A panic is an answer too: without one the window would wait for ever.
fn answered<T>(work: impl FnOnce() -> Result<T, Error>) -> Result<T, Error> {
    catch_unwind(AssertUnwindSafe(work)).unwrap_or(Err(Error::NotVerified))
}

fn not_made(error: &Error) -> String {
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

/// Programs know a database by the end of its name.
fn with_ending(path: PathBuf) -> PathBuf {
    let ends = path
        .extension()
        .is_some_and(|e| e.eq_ignore_ascii_case("kdbx"));
    if ends {
        return path;
    }
    let mut name = path.into_os_string();
    name.push(".kdbx");
    name.into()
}

#[cfg(test)]
mod tests {
    use super::{answered, with_ending};

    #[test]
    fn a_thread_that_panics_still_answers() {
        let fails = || -> Result<(), super::Error> { panic!("on purpose") };
        assert!(answered(fails).is_err());
    }

    #[test]
    fn a_database_has_its_ending_once() {
        for (typed, name) in [("a", "a.kdbx"), ("a.KDBX", "a.KDBX"), ("a.b", "a.b.kdbx")] {
            assert_eq!(with_ending(typed.into()).to_str(), Some(name));
        }
    }
}
