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

    /// What was set aside here before, the oldest first.
    fn set_aside_before(&self) -> Vec<PathBuf> {
        let place = self.waiting_place();
        let (Some(dir), Some(name)) = (place.parent(), place.file_stem()) else {
            return Vec::new();
        };
        let start = format!("{}.", name.to_string_lossy());
        let ours = |path: &PathBuf| {
            let name = path.file_name().unwrap_or_default().to_string_lossy();
            *path != place && name.starts_with(&start) && name.ends_with(".kdbx")
        };
        let all = fs::read_dir(dir).into_iter().flatten().flatten();
        let mut all: Vec<_> = all.map(|entry| entry.path()).filter(ours).collect();
        all.sort();
        all
    }

    /// Bring what waits together with the file and write it, also what was
    /// set aside. Whether there was something. When only the writing fails,
    /// it is open here all the same and goes on waiting. What does not fit
    /// is set aside, and told every time for as long as it lies there.
    pub fn take_waiting(&mut self) -> Result<bool, NotTaken> {
        let main = self.waiting_place();
        let (mut taken, mut left) = (Vec::new(), None);
        for place in self.set_aside_before().into_iter().chain([main.clone()]) {
            let bytes = match read(&place) {
                Err(Error::Io(e)) if e.kind() == ErrorKind::NotFound => continue,
                bytes => bytes,
            };
            let both = bytes.and_then(|bytes| {
                let waited = parse(&bytes, &self.key)?;
                let both = merge::brought_together(&waited, self.db()).ok_or(Error::Conflict)?;
                Ok((both, sum(&bytes)))
            });
            match both {
                Ok((both, sum)) => {
                    *self.db_mut() = both;
                    taken.push((place, sum));
                }
                Err(error) => {
                    let place = match place == main {
                        true => self.set_aside().unwrap_or(place),
                        false => place,
                    };
                    left = Some(NotTaken { error, place });
                }
            }
        }
        if let Some((place, sum)) = taken.last() {
            if *place == main {
                *self.mine() = Some(*sum);
            }
            self.save().map_err(|error| NotTaken {
                error,
                place: place.clone(),
            })?;
            for (place, was) in &taken {
                if fs::read(place).is_ok_and(|there| self::sum(&there) == *was) {
                    let _ = fs::remove_file(place);
                }
            }
            *self.mine() = None;
        }
        left.map_or(Ok(!taken.is_empty()), Err)
    }
}

/// FNV-1a: a name that stays the same with every version of Rust. Nothing
/// depends on it being hard to guess.
pub(crate) fn sum(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
