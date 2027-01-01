//! An open database and its file.
//!
//! The file often lies on a server and is open on other devices too. So
//! saving reads it again first, takes over what others wrote, opens the new
//! file once from memory before it replaces the old one, and keeps the old
//! one at home.

use std::fs::{self, File};
use std::io::{self, Read};
use std::os::unix::fs::OpenOptionsExt;
use std::panic::{catch_unwind, AssertUnwindSafe};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use keepass::config::DatabaseConfig;
use keepass::db::{DatabaseOpenError, DatabaseSaveError, EntryId, EntryTrack, Times};
use keepass::{Database, DatabaseKey, DatabaseVersion};
use niwoe_sys::atomic_file::{write_atomic, MODE_PRIVATE};

use crate::stick::{self, Stick};
use crate::{cipher, header, merge};

/// No database is this large; a file that is was not made by a person.
const LARGEST: u64 = 256 * 1024 * 1024;
/// Old versions kept at home.
const KEPT: usize = 20;
/// Others may write while we do: so often it is tried again.
const TRIES: usize = 3;

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    /// The password or the key file is another one.
    WrongKey,
    /// Not a KeePass database, or a broken one.
    Damaged,
    /// Opening it would take far more memory or time than any program
    /// chooses (`header.rs`).
    TooMuch,
    /// An old format that can be read but not written (`strengthen` first).
    OldFormat,
    /// Others changed the file and it cannot be brought together safely.
    /// The file is as they left it.
    Conflict,
    /// Others gave the file another password or key file, or put another
    /// database there. The file is as they left it.
    KeyChanged,
    /// The hardware key did not answer.
    Stick(stick::Error),
    /// The key file for the new key cannot be read.
    NoKeyFile(io::Error),
    /// What was to be written did not open again. The file is untouched.
    NotVerified,
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Error::Io(e) => write!(f, "{e}"),
            Error::WrongKey => f.write_str("wrong password or key file"),
            Error::Damaged => f.write_str("not a KeePass database, or a damaged one"),
            Error::TooMuch => f.write_str("asks for too much memory or work"),
            Error::OldFormat => f.write_str("old format, can only be read"),
            Error::Conflict => f.write_str("changed elsewhere and not safe to merge"),
            Error::KeyChanged => f.write_str("has another password or key file now"),
            Error::Stick(e) => write!(f, "{e}"),
            Error::NoKeyFile(e) => write!(f, "key file: {e}"),
            Error::NotVerified => f.write_str("the new file did not open, the old one stays"),
        }
    }
}

impl std::error::Error for Error {}

impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Error::Io(e)
    }
}

/// What opens a database.
pub struct Unlock<'a> {
    pub password: &'a str,
    pub key_file: Option<&'a Path>,
    /// Asked at every opening and every saving.
    pub stick: Option<&'a Stick>,
}

impl Unlock<'_> {
    /// The key file alone opens it.
    fn is_bare(&self) -> bool {
        self.password.is_empty() && self.key_file.is_some()
    }

    fn key(&self) -> Result<DatabaseKey, Error> {
        let mut key = DatabaseKey::new();
        if !self.is_bare() {
            key = key.with_password(self.password);
        }
        if let Some(path) = self.key_file {
            key = key.with_keyfile(&mut File::open(path)?.take(LARGEST))?;
        }
        if let Some(stick) = self.stick {
            let part = stick.part().map_err(Error::Stick)?;
            key = key.with_challenge_response_key(part);
        }
        Ok(key)
    }
}

/// A copy can be changed and saved while the first is shown.
#[derive(Clone)]
pub struct Vault {
    db: Database,
    pub(crate) key: DatabaseKey,
    /// `key` has no password.
    bare: bool,
    /// `key` asks a YubiKey every time.
    stick: bool,
    path: PathBuf,
    /// Where old versions go.
    pub(crate) kept: PathBuf,
    /// The file as last read or written (encrypted).
    seen: Vec<u8>,
    /// The copy that waits at home and is this one's own (`waiting.rs`).
    pub(crate) waits: Arc<Mutex<Option<u64>>>,
}

impl Vault {
    /// Open `path`. Old versions of it are kept in the folder `kept`.
    pub fn open(path: &Path, unlock: &Unlock<'_>, kept: &Path) -> Result<Vault, Error> {
        let _once = stick::Once;
        let key = unlock.key()?;
        let seen = read(path)?;
        let db = parse(&seen, &key)?;
        Ok(Vault {
            db,
            key,
            bare: unlock.is_bare(),
            stick: unlock.stick.is_some(),
            path: path.to_owned(),
            kept: kept.to_owned(),
            seen,
            waits: Arc::default(),
        })
    }

    /// Make a new, empty database. Never replaces a file.
    pub fn create(
        path: &Path,
        unlock: &Unlock<'_>,
        kept: &Path,
        config: DatabaseConfig,
    ) -> Result<Vault, Error> {
        let _once = stick::Once;
        let key = unlock.key()?;
        let db = Database::with_config(config);
        let (seen, db) = sealed(&db, &key)?;
        write_new(path, &seen)?;
        Ok(Vault {
            db,
            key,
            bare: unlock.is_bare(),
            stick: unlock.stick.is_some(),
            path: path.to_owned(),
            kept: kept.to_owned(),
            seen,
            waits: Arc::default(),
        })
    }

    /// Without a file, for tests of what happens before one is written.
    #[cfg(test)]
    pub(crate) fn loose(db: Database) -> Vault {
        Vault {
            db,
            key: DatabaseKey::new(),
            bare: true,
            stick: false,
            path: PathBuf::new(),
            kept: PathBuf::new(),
            seen: Vec::new(),
            waits: Arc::default(),
        }
    }

    pub fn db(&self) -> &Database {
        &self.db
    }

    /// Change the entry `id`; its state before goes to its history. Whether
    /// there is such an entry.
    pub fn edit(&mut self, id: EntryId, change: impl FnOnce(&mut EntryTrack<'_>)) -> bool {
        match self.db.entry_mut(id) {
            Some(mut entry) => {
                entry.edit_tracking(change);
                true
            }
            None => false,
        }
    }

    /// For what is not a change of one entry: groups, new entries.
    pub fn db_mut(&mut self) -> &mut Database {
        &mut self.db
    }

    pub fn is_weak(&self) -> bool {
        cipher::is_weak(&self.db.config)
    }

    /// Give it the recommended encryption, from the next `save` on.
    pub fn strengthen(&mut self, rounds: u64) {
        let public = self.db.config.public_custom_data.take();
        self.db.config = cipher::recommended(rounds);
        self.db.config.public_custom_data = public;
    }

    /// Whether a YubiKey must answer, and perhaps be touched, at every saving.
    pub fn asks_stick(&self) -> bool {
        self.stick
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Write it. Whether changes of others were taken over.
    pub fn save(&mut self) -> Result<bool, Error> {
        self.write(self.key.clone())
    }

    /// Write it so that `new` opens it from now on. `current` is the
    /// password so far: who only found the database open does not know it.
    /// When it fails everything stays as it was. The versions kept at home
    /// still open with the key they had.
    pub fn rekey(&mut self, current: &str, new: &Unlock<'_>) -> Result<bool, Error> {
        // The key file so far may be out of reach: only the password is asked.
        let knows = match self.bare {
            true => current.is_empty(),
            false => self.key.clone().with_password(current) == self.key,
        };
        if !knows {
            return Err(Error::WrongKey);
        }
        let key = new.key().map_err(|e| match e {
            Error::Io(e) => Error::NoKeyFile(e),
            e => e,
        })?;
        let before = self.db.meta.master_key_changed;
        self.db.meta.master_key_changed = Some(Times::now());
        let written = self.write(key.clone());
        match written {
            Ok(_) => {
                (self.key, self.bare) = (key, new.is_bare());
                self.stick = new.stick.is_some();
            }
            Err(_) => self.db.meta.master_key_changed = before,
        }
        written
    }

    /// Write it for `key`; what others wrote opens with the key so far.
    fn write(&mut self, key: DatabaseKey) -> Result<bool, Error> {
        if !writable(&self.db.config) {
            return Err(Error::OldFormat);
        }
        let _once = stick::Once;
        // On a copy: when it fails, what is open stays as it was.
        let mut db = self.db.clone();
        let mut seen = self.seen.clone();
        let mut taken = false;
        for _ in 0..TRIES {
            let there = read(&self.path)?;
            if there != seen {
                let theirs = parse(&there, &self.key).map_err(|e| match e {
                    Error::Stick(e) => Error::Stick(e),
                    Error::WrongKey => Error::KeyChanged,
                    _ => Error::Conflict,
                })?;
                db = merge::brought_together(&db, &theirs).ok_or(Error::Conflict)?;
                seen = there;
                taken = true;
            }
            merge::order_histories(&mut db);
            let (new, again) = sealed(&db, &key)?;
            self.keep(&seen)?;
            // Sealing takes a while; somebody may have written meanwhile.
            if read(&self.path)? != seen {
                continue;
            }
            write_atomic(&self.path, &new, MODE_PRIVATE)?;
            // What a program opening it now has: keepass numbers states and
            // attachments by the order, which was changed above.
            self.db = again;
            self.seen = new;
            return Ok(taken);
        }
        Err(Error::Conflict)
    }

    /// Put the version about to be replaced away, and drop the oldest.
    fn keep(&self, version: &[u8]) -> io::Result<()> {
        let name = self.path.file_stem().unwrap_or_default();
        let name = name.to_string_lossy();
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_millis();
        // Thirteen digits until the year 2286: by name is by age.
        // Two databases of the same name do not push each other out.
        let place = self.waiting_place();
        let sum = place.file_stem().unwrap_or_default().to_string_lossy();
        let file = self.kept.join(format!("{name}.{sum}.{now:013}.kdbx"));
        write_atomic(&file, version, MODE_PRIVATE)?;
        let mut old: Vec<PathBuf> = fs::read_dir(&self.kept)?
            .flatten()
            .map(|e| e.path())
            .filter(|p| is_kept(p, &name, &sum))
            .collect();
        old.sort_by_cached_key(|p| age(p));
        for path in old.iter().rev().skip(KEPT) {
            fs::remove_file(path)?;
        }
        Ok(())
    }
}

/// A file only its owner can read. Never replaces one.
pub(crate) fn write_new(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let mut file = File::options()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)?;
    let written = io::Write::write_all(&mut file, bytes).and_then(|()| file.sync_all());
    if written.is_err() {
        // Half a file is none, and it is our own.
        let _ = fs::remove_file(path);
    }
    written
}

/// The time in the name of an old version.
fn age(path: &Path) -> String {
    let stem = path.file_stem().unwrap_or_default().to_string_lossy();
    stem.rsplit('.').next().unwrap_or_default().to_owned()
}

/// Whether `path` is one of ours for the database `name`, and no other file.
/// Until 0.39 there was no `sum` of its folder in the name.
fn is_kept(path: &Path, name: &str, sum: &str) -> bool {
    let file = path.file_name().and_then(|f| f.to_str());
    file.and_then(|f| f.strip_prefix(name))
        .and_then(|f| f.strip_prefix('.'))
        .map(|f| {
            f.strip_prefix(sum)
                .and_then(|f| f.strip_prefix('.'))
                .unwrap_or(f)
        })
        .and_then(|f| f.strip_suffix(".kdbx"))
        .is_some_and(|n| n.len() == 13 && n.bytes().all(|b| b.is_ascii_digit()))
}

pub(crate) fn writable(config: &DatabaseConfig) -> bool {
    matches!(config.version, DatabaseVersion::KDB4(_))
}

pub(crate) fn read(path: &Path) -> Result<Vec<u8>, Error> {
    let mut bytes = Vec::new();
    File::open(path)?
        .take(LARGEST + 1)
        .read_to_end(&mut bytes)?;
    match bytes.len() as u64 > LARGEST {
        true => Err(Error::Damaged),
        false => Ok(bytes),
    }
}

/// A broken file may make the parser panic (keepass, issue 395): that is
/// a damaged file too, not the end of the program.
pub(crate) fn parse(bytes: &[u8], key: &DatabaseKey) -> Result<Database, Error> {
    header::check(bytes)?;
    let opened = catch_unwind(AssertUnwindSafe(|| Database::parse(bytes, key.clone())));
    match opened {
        Ok(Ok(db)) => Ok(db),
        Ok(Err(DatabaseOpenError::Key(e))) => Err(stick::failed(e).unwrap_or(Error::WrongKey)),
        Ok(Err(_)) | Err(_) => Err(Error::Damaged),
    }
}

/// The bytes of the file, and what they hold: opened once to see that
/// everything is in them.
pub(crate) fn sealed(db: &Database, key: &DatabaseKey) -> Result<(Vec<u8>, Database), Error> {
    let mut bytes = Vec::new();
    let not = |e| match e {
        Error::Stick(e) => Error::Stick(e),
        _ => Error::NotVerified,
    };
    db.save(&mut bytes, key.clone()).map_err(|e| match e {
        DatabaseSaveError::Key(e) => not(stick::failed(e).unwrap_or(Error::WrongKey)),
        _ => Error::NotVerified,
    })?;
    let again = parse(&bytes, key).map_err(not)?;
    match same(db, &again) {
        true => Ok((bytes, again)),
        false => Err(Error::NotVerified),
    }
}

/// Same entries at the same places, with the same past.
fn same(a: &Database, b: &Database) -> bool {
    a.num_entries() == b.num_entries()
        && a.num_groups() == b.num_groups()
        && a.iter_all_entries().all(|x| {
            b.entry(x.id()).is_some_and(|y| {
                x.parent().id() == y.parent().id()
                    && merge::same_state(&x, &y)
                    && merge::past(&x).count() == merge::past(&y).count()
                    && merge::past(&x)
                        .zip(merge::past(&y))
                        .all(|(p, q)| merge::same_state(&p, &q))
            })
        })
}
