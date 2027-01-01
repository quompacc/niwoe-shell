//! What was typed and could not be written when the window locked: a copy
//! at home, encrypted with the same key as the database, until the file can
//! be reached again. One for each database.

use std::fs;
use std::io::{self, ErrorKind};
use std::os::unix::ffi::OsStrExt;
use std::path::PathBuf;
use std::sync::{MutexGuard, PoisonError};
use std::time::{SystemTime, UNIX_EPOCH};

use niwoe_sys::atomic_file::{write_atomic, MODE_PRIVATE};

use crate::vault::{parse, read, sealed};
use crate::{merge, stick, Error, Vault};

/// What waited is not in the file.
#[derive(Debug)]
pub struct NotTaken {
    pub error: Error,
    /// Where it lies now.
    pub place: PathBuf,
}

impl Vault {
    /// Where its copy lies. The name is made from the whole path: databases
    /// of the same name in two folders are two databases.
    pub fn waiting_place(&self) -> PathBuf {
        let path = std::path::absolute(self.path()).unwrap_or_else(|_| self.path().to_owned());
        let sum = sum(path.as_os_str().as_bytes());
        self.kept.join(format!("waiting/{sum:016x}.kdbx"))
    }

    /// Whether what lies there came from here or was taken in here.
    pub fn waits(&self) -> bool {
        self.mine().is_some()
    }

    fn mine(&self) -> MutexGuard<'_, Option<u64>> {
        self.waits.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Put what is open away at home, for `take_waiting`.
    pub fn wait(&self) -> Result<(), Error> {
        let _once = stick::Once;
        let mut db = self.db().clone();
        merge::order_histories(&mut db);
        let (bytes, _) = sealed(&db, &self.key)?;
        let mut mine = self.mine();
        let place = self.waiting_place();
        match fs::read(&place) {
            Ok(there) if *mine != Some(sum(&there)) => {
                self.set_aside()?;
            }
            _ => {}
        }
        write_atomic(&place, &bytes, MODE_PRIVATE)?;
        *mine = Some(sum(&bytes));
        Ok(())
    }

    /// It is in the file, or the user still has it in sight. What another
    /// one left there stays.
    pub fn forget_waiting(&self) {
        let Some(mine) = self.mine().take() else {
            return;
        };
        let place = self.waiting_place();
        if fs::read(&place).is_ok_and(|there| sum(&there) == mine) {
            let _ = fs::remove_file(place);
        }
    }

    /// What lies there cannot be taken in: give it a name that nothing
    /// writes to or removes. Gives the new place.
    fn set_aside(&self) -> io::Result<PathBuf> {
        let place = self.waiting_place();
        let now = SystemTime::now().duration_since(UNIX_EPOCH);
        let now = now.unwrap_or_default().as_millis();
        let aside = place.with_extension(format!("{now:013}.kdbx"));
        fs::rename(&place, &aside)?;
        Ok(aside)
    }

    /// Bring what waits together with the file and write it. Whether there
    /// was something. When only the writing fails, it is open here all the
    /// same and goes on waiting. When it does not fit, it is set aside.
    pub fn take_waiting(&mut self) -> Result<bool, NotTaken> {
        let bytes = match read(&self.waiting_place()) {
            Err(Error::Io(e)) if e.kind() == ErrorKind::NotFound => return Ok(false),
            bytes => bytes,
        };
        let taken = bytes.and_then(|bytes| {
            let waited = parse(&bytes, &self.key)?;
            let both = merge::brought_together(&waited, self.db()).ok_or(Error::Conflict)?;
            Ok((both, sum(&bytes)))
        });
        let (both, sum) = taken.map_err(|error| NotTaken {
            error,
            place: self.set_aside().unwrap_or_else(|_| self.waiting_place()),
        })?;
        *self.db_mut() = both;
        *self.mine() = Some(sum);
        self.save().map_err(|error| NotTaken {
            error,
            place: self.waiting_place(),
        })?;
        self.forget_waiting();
        Ok(true)
    }
}

/// FNV-1a: a name that stays the same with every version of Rust. Nothing
/// depends on it being hard to guess.
pub(crate) fn sum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
