//! What was typed and could not be written when the window locked: a copy
//! at home, encrypted with the same key as the database, until the file can
//! be reached again. One for each database.

use std::fs;
use std::io::ErrorKind;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use niwoe_sys::atomic_file::{write_atomic, MODE_PRIVATE};

use crate::vault::{parse, read, sealed};
use crate::{merge, stick, Error, Vault};

impl Vault {
    /// Where its copy lies. The name is made from the whole path: databases
    /// of the same name in two folders are two databases.
    pub fn waiting_place(&self) -> PathBuf {
        let path = std::path::absolute(self.path()).unwrap_or_else(|_| self.path().to_owned());
        self.kept.join(format!("waiting/{:016x}.kdbx", sum(&path)))
    }

    /// Put what is open away at home, for `take_waiting`.
    pub fn wait(&self) -> Result<(), Error> {
        let _once = stick::Once;
        let mut db = self.db().clone();
        merge::order_histories(&mut db);
        let (bytes, _) = sealed(&db, &self.key)?;
        write_atomic(&self.waiting_place(), &bytes, MODE_PRIVATE)?;
        Ok(())
    }

    /// It is in the file, or the user still has it in sight.
    pub fn forget_waiting(&self) {
        let _ = fs::remove_file(self.waiting_place());
    }

    /// Bring what waits together with the file and write it. Whether there
    /// was something. When only the writing fails, it is open here all the
    /// same and goes on waiting.
    pub fn take_waiting(&mut self) -> Result<bool, Error> {
        let bytes = match read(&self.waiting_place()) {
            Err(Error::Io(e)) if e.kind() == ErrorKind::NotFound => return Ok(false),
            bytes => bytes?,
        };
        let waited = parse(&bytes, &self.key)?;
        *self.db_mut() = merge::brought_together(&waited, self.db()).ok_or(Error::Conflict)?;
        self.save()?;
        self.forget_waiting();
        Ok(true)
    }
}

/// FNV-1a: a name that stays the same with every version of Rust. Nothing
/// depends on it being hard to guess.
fn sum(path: &Path) -> u64 {
    let bytes = path.as_os_str().as_bytes().iter();
    bytes.fold(0xcbf2_9ce4_8422_2325, |sum, byte| {
        (sum ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}
