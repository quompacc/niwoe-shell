//! A database that needs a hardware key too. The key is a secret in its
//! place; `challenge_response` tests how a real one is spoken to.

use std::fs;
use std::path::PathBuf;

use keepass::config::{DatabaseConfig, KdfConfig};
use keepass::db::fields;

use crate::stick::Slot;
use crate::{cipher, Error, Stick, Unlock, Vault};

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let dir = std::env::temp_dir().join(format!("niwoe-stick-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Place(dir)
    }
    fn file(&self) -> PathBuf {
        self.0.join("test.kdbx")
    }
    fn make(&self, unlock: &Unlock) -> Vault {
        Vault::create(&self.file(), unlock, &self.0.join("kept"), quick()).unwrap()
    }
    fn open(&self, unlock: &Unlock) -> Result<Vault, Error> {
        Vault::open(&self.file(), unlock, &self.0.join("kept"))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn quick() -> DatabaseConfig {
    let mut config = cipher::recommended(4);
    if let KdfConfig::Argon2id { memory, .. } = &mut config.kdf_config {
        *memory = 1024 * 1024;
    }
    config
}

fn stick(secret: &str) -> Stick {
    let mut stick = Stick::new(1, Slot::Slot2);
    stick.secret = Some(secret.repeat(20));
    stick
}

fn with<'a>(password: &'a str, stick: Option<&'a Stick>) -> Unlock<'a> {
    Unlock {
        password,
        key_file: None,
        stick,
    }
}

fn add(vault: &mut Vault, title: &str) {
    let mut root = vault.db_mut().root_mut();
    root.add_entry().set_unprotected(fields::TITLE, title);
}

#[test]
fn it_opens_only_with_both() {
    let place = Place::new("both");
    let (right, wrong) = (stick("0a"), stick("0b"));
    let mut vault = place.make(&with("pass", Some(&right)));
    add(&mut vault, "Konto");
    vault.save().unwrap();
    add(&mut vault, "Post");
    vault.save().unwrap();
    let again = place.open(&with("pass", Some(&right))).unwrap();
    assert_eq!(again.db().num_entries(), 2);
    for (password, stick) in [
        ("pass", None),
        ("pass", Some(&wrong)),
        ("other", Some(&right)),
    ] {
        let said = place.open(&with(password, stick));
        assert!(matches!(said, Err(Error::WrongKey)));
    }
}

#[test]
fn two_devices_with_the_same_key_save_in_turns() {
    let place = Place::new("turns");
    let key = stick("0a");
    let mut a = place.make(&with("pass", Some(&key)));
    let mut b = place.open(&with("pass", Some(&key))).unwrap();
    add(&mut a, "Konto");
    add(&mut b, "Post");
    a.save().unwrap();
    assert!(b.save().unwrap(), "took over what the other wrote");
    assert_eq!(b.db().num_entries(), 2);
}

#[test]
fn a_key_is_added_changed_and_taken_away() {
    let place = Place::new("rekey");
    let (first, second) = (stick("0a"), stick("0b"));
    let mut vault = place.make(&with("pass", None));
    add(&mut vault, "Konto");
    vault.save().unwrap();
    let mut before: Option<&Stick> = None;
    for next in [Some(&first), Some(&second), None] {
        assert!(matches!(
            vault.rekey("wrong", &with("pass", next)),
            Err(Error::WrongKey)
        ));
        vault.rekey("pass", &with("pass", next)).unwrap();
        assert_eq!(
            place.open(&with("pass", next)).unwrap().db().num_entries(),
            1
        );
        let old = place.open(&with("pass", before));
        assert!(matches!(old, Err(Error::WrongKey)));
        before = next;
    }
}

#[test]
fn a_key_that_is_not_there_is_no_wrong_password() {
    let place = Place::new("gone");
    let mut vault = place.make(&with("pass", None));
    let bytes = fs::read(place.file()).unwrap();
    let none = Stick::new(1, Slot::Slot2);
    let said = place.open(&with("pass", Some(&none)));
    assert!(matches!(said, Err(Error::Stick(_))));
    let said = vault.rekey("pass", &with("pass", Some(&none)));
    assert!(matches!(said, Err(Error::Stick(_))));
    assert_eq!(fs::read(place.file()).unwrap(), bytes, "untouched");
    vault.save().unwrap();
}
