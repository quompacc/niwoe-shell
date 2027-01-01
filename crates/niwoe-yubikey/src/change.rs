//! The files that change. Each is replaced as a whole, one helper at a time.

use std::fs::{self, File};
use std::io;
use std::os::fd::AsRawFd;
use std::os::unix::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::time::Duration;

use niwoe_sys::atomic_file::{write_atomic, MODE_SHARED};
use niwoe_sys::yubikey::{self, Place, Refusal, Stick, KEYS, MAX, NAMES};

/// Held while the files change.
const LOCK: &str = "/run/niwoe-yubikey.lock";
const MODULE: &str = "/usr/lib/security/pam_u2f.so";
/// Where a package keeps the file of PAM that /etc only overrides.
const VENDOR: &str = "usr/lib/pam.d";

pub fn module_is_there() -> bool {
    Path::new(MODULE).exists()
}

pub fn add(user: &str, stick: Stick) -> Result<(), Refusal> {
    Root::system().add(user, stick)
}

pub fn remove(user: &str, id: &str) -> Result<(), Refusal> {
    Root::system().remove(user, id)
}

pub fn switch(place: Place, on: bool) -> Result<(), Refusal> {
    let root = Root::system();
    let _alone = root.alone().map_err(failed)?;
    root.switch(place, on).map_err(failed)
}

pub fn off() -> Result<(), Refusal> {
    let root = Root::system();
    let _alone = root.alone().map_err(failed)?;
    root.off().map_err(failed)
}

fn failed(error: io::Error) -> Refusal {
    eprintln!("niwoe-yubikey: {error}");
    Refusal::Failed
}

/// The system, or a folder with the same files in a test.
struct Root(PathBuf);

impl Root {
    fn system() -> Root {
        Root("/".into())
    }

    fn at(&self, path: &str) -> PathBuf {
        self.0.join(path.trim_start_matches('/'))
    }

    /// Empty when it is not there. What cannot be read is never replaced.
    fn read(&self, path: &str) -> io::Result<String> {
        match fs::read_to_string(self.at(path)) {
            Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(String::new()),
            read => read,
        }
    }

    fn write(&self, path: &str, text: &str) -> io::Result<()> {
        write_atomic(&self.at(path), text.as_bytes(), MODE_SHARED)
    }

    /// Nobody else changes the files while this is held.
    fn alone(&self) -> io::Result<File> {
        let keys = self.at(KEYS);
        fs::create_dir_all(keys.parent().unwrap_or(&self.0))?;
        // A file nobody else can open: whoever can may hold it for ever.
        let lock = self.at(LOCK);
        fs::create_dir_all(lock.parent().unwrap_or(&self.0))?;
        let mut options = File::options();
        options.write(true).create(true).truncate(false).mode(0o600);
        let file = options.custom_flags(libc::O_NOFOLLOW).open(lock)?;
        let mut tries = 0;
        loop {
            // SAFETY: flock takes an open descriptor.
            if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } == 0 {
                return Ok(file);
            }
            let error = io::Error::last_os_error();
            tries += 1;
            if error.kind() != io::ErrorKind::WouldBlock || tries > 50 {
                return Err(error);
            }
            std::thread::sleep(Duration::from_millis(100));
        }
    }

    fn add(&self, user: &str, stick: Stick) -> Result<(), Refusal> {
        let _alone = self.alone().map_err(failed)?;
        let keys = self.read(KEYS).map_err(failed)?;
        let names = self.read(NAMES).map_err(failed)?;
        let mut sticks = yubikey::parse(&keys, &names, user);
        // Read again: another helper may have been faster.
        if sticks.len() >= MAX {
            return Err(Refusal::TooMany);
        }
        sticks.push(stick);
        self.store(&keys, &names, user, &sticks).map_err(failed)?;
        // The first key of all turns both on; later ones leave them as set.
        if keys.trim().is_empty() {
            for place in Place::ALL {
                if let Err(error) = self.switch(place, true) {
                    let _ = self.off();
                    return Err(failed(error));
                }
            }
        }
        Ok(())
    }

    fn remove(&self, user: &str, id: &str) -> Result<(), Refusal> {
        let _alone = self.alone().map_err(failed)?;
        let keys = self.read(KEYS).map_err(failed)?;
        let names = self.read(NAMES).map_err(failed)?;
        let mut sticks = yubikey::parse(&keys, &names, user);
        let before = sticks.len();
        sticks.retain(|stick| stick.id() != id);
        if sticks.len() == before {
            return Err(Refusal::Failed);
        }
        let (left, _) = yubikey::with_keys(&keys, &names, user, &sticks);
        if left.is_empty() {
            return self.off().map_err(failed);
        }
        self.store(&keys, &names, user, &sticks).map_err(failed)
    }

    fn store(&self, keys: &str, names: &str, user: &str, sticks: &[Stick]) -> io::Result<()> {
        let (keys, names) = yubikey::with_keys(keys, names, user, sticks);
        self.write(NAMES, &names)?;
        self.write(KEYS, &keys)
    }

    fn switch(&self, place: Place, on: bool) -> io::Result<()> {
        let file = place.file();
        let name = Path::new(file).file_name().unwrap_or_default();
        let vendor = self.0.join(VENDOR).join(name);
        let own = self.at(file);
        if !on {
            if !own.exists() {
                return Ok(());
            }
            let text = yubikey::without_line(&self.read(file)?);
            // It was only a copy.
            if fs::read_to_string(&vendor).is_ok_and(|vendor| vendor == text) {
                return fs::remove_file(own);
            }
            return self.write(file, &text);
        }
        let text = match own.exists() {
            true => self.read(file)?,
            false => fs::read_to_string(vendor)?,
        };
        let text = yubikey::with_line(&text)
            .ok_or_else(|| io::Error::other(format!("{file} has no rule to put ours before")))?;
        self.write(file, &text)
    }

    /// The password again, as before.
    fn off(&self) -> io::Result<()> {
        for place in Place::ALL {
            self.switch(place, false)?;
        }
        for path in [KEYS, NAMES] {
            match fs::remove_file(self.at(path)) {
                Err(error) if error.kind() != io::ErrorKind::NotFound => return Err(error),
                _ => {}
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    const PAM: &str = "#%PAM-1.0\nauth include system-auth\naccount include system-auth\n";

    fn root(tag: &str) -> Root {
        let dir = std::env::temp_dir().join(format!("niwoe-yubikey-{tag}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        for folder in ["etc/pam.d", VENDOR] {
            fs::create_dir_all(dir.join(folder)).unwrap();
        }
        fs::write(dir.join("etc/pam.d/sudo"), PAM).unwrap();
        fs::write(dir.join(VENDOR).join("polkit-1"), PAM).unwrap();
        Root(dir)
    }

    fn stick(id: &str) -> Stick {
        Stick::new(&format!(":{id},pk,es256,+presence"), id).unwrap()
    }

    fn on(root: &Root, place: Place) -> bool {
        yubikey::is_on(&root.read(place.file()).unwrap())
    }

    #[test]
    fn from_the_first_key_to_the_last() {
        let root = root("all");
        root.add("ida", stick("one")).unwrap();
        assert!(Place::ALL.into_iter().all(|place| on(&root, place)));
        // Turned off it stays off when another key comes.
        root.switch(Place::Sudo, false).unwrap();
        root.add("ida", stick("two")).unwrap();
        root.add("bo", stick("three")).unwrap();
        assert!(!on(&root, Place::Sudo) && on(&root, Place::Rights));

        // Another person's key is not taken away.
        assert_eq!(root.remove("ida", "three"), Err(Refusal::Failed));
        root.remove("ida", "one").unwrap();
        root.remove("ida", "two").unwrap();
        assert!(on(&root, Place::Rights));
        assert_eq!(root.read(KEYS).unwrap(), "bo:three,pk,es256,+presence\n");
        root.remove("bo", "three").unwrap();
        // All as it was, down to the files.
        assert_eq!(root.read("etc/pam.d/sudo").unwrap(), PAM);
        for gone in [KEYS, NAMES, Place::Rights.file()] {
            assert!(!root.at(gone).exists(), "{gone}");
        }
        fs::remove_dir_all(&root.0).unwrap();
    }

    #[test]
    fn everybody_may_read_and_only_root_write() {
        let root = root("mode");
        root.add("ida", stick("one")).unwrap();
        for path in [KEYS, NAMES, Place::Rights.file(), Place::Sudo.file()] {
            let mode = fs::metadata(root.at(path)).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o644, "{path}");
        }
        fs::remove_dir_all(&root.0).unwrap();
    }

    #[test]
    fn a_file_without_rules_leaves_everything_as_it_was() {
        let root = root("odd");
        fs::write(root.at(Place::Rights.file()), "account include x\n").unwrap();
        assert_eq!(root.add("ida", stick("one")), Err(Refusal::Failed));
        assert_eq!(root.read("etc/pam.d/sudo").unwrap(), PAM);
        assert!(!root.at(KEYS).exists());
        fs::remove_dir_all(&root.0).unwrap();
    }

    #[test]
    fn what_cannot_be_read_is_not_replaced() {
        let root = root("bad");
        fs::create_dir_all(root.at(KEYS).parent().unwrap()).unwrap();
        fs::write(root.at(KEYS), [0xff, b'\n']).unwrap();
        assert_eq!(root.add("ida", stick("one")), Err(Refusal::Failed));
        assert_eq!(fs::read(root.at(KEYS)).unwrap(), [0xff, b'\n']);
        fs::remove_dir_all(&root.0).unwrap();
    }
}
