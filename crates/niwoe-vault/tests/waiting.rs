//! What was typed when the file could not be written.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::PathBuf;

use niwoe_vault::change::{Change, Filled, Folder};
use niwoe_vault::{cipher, fields, Error, NotTaken, Unlock, Vault};
use zeroize::Zeroizing;

const UNLOCK: Unlock = Unlock {
    password: "only a test",
    key_file: None,
    stick: None,
};

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let dir = std::env::temp_dir().join(format!("niwoe-waiting-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("nas")).unwrap();
        fs::create_dir_all(dir.join("other")).unwrap();
        Place(dir)
    }
    fn file(&self) -> PathBuf {
        self.0.join("nas/test.kdbx")
    }
    fn make(&self) -> Vault {
        Vault::create(&self.file(), &UNLOCK, &self.0.join("kept"), cipher::least()).unwrap()
    }
    fn open(&self) -> Vault {
        Vault::open(&self.file(), &UNLOCK, &self.0.join("kept")).unwrap()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn add(vault: &mut Vault, title: &str, password: &str) {
    let filled = |name: &str, value: &str, secret| Filled {
        name: name.into(),
        value: Zeroizing::new(value.into()),
        secret,
    };
    let change = Change {
        id: None,
        folder: Folder::There(vault.db().root().id()),
        fields: vec![
            filled(fields::TITLE, title, false),
            filled(fields::PASSWORD, password, true),
        ],
        expires: None,
    };
    vault.put(&change).unwrap();
}

fn passwords(vault: &Vault) -> Vec<String> {
    let all = vault.db().iter_all_entries();
    let mut all: Vec<_> = all
        .map(|e| e.get(fields::PASSWORD).unwrap_or_default().to_owned())
        .collect();
    all.sort();
    all
}

#[test]
fn what_was_typed_comes_back_when_the_server_does() {
    let place = Place::new("server");
    let mut vault = place.make();
    let away = place.0.join("away");
    fs::rename(place.0.join("nas"), &away).unwrap();
    add(&mut vault, "Bank", "typed");
    assert!(matches!(vault.save(), Err(Error::Io(_))));
    vault.wait().unwrap();
    let copy = vault.waiting_place();
    let bytes = fs::read(&copy).unwrap();
    assert!(!bytes.windows(5).any(|w| w == b"typed"), "encrypted");
    assert_eq!(
        fs::metadata(&copy).unwrap().permissions().mode() & 0o777,
        0o600
    );
    drop(vault);

    // Meanwhile another device wrote something else.
    fs::rename(&away, place.0.join("nas")).unwrap();
    let mut other = place.open();
    add(&mut other, "Post", "elsewhere");
    other.save().unwrap();

    let mut vault = place.open();
    assert_eq!(passwords(&vault), ["elsewhere"]);
    assert!(vault.take_waiting().unwrap());
    assert!(!copy.exists());
    let mut vault = place.open();
    assert_eq!(passwords(&vault), ["elsewhere", "typed"]);
    assert!(!vault.take_waiting().unwrap(), "only once");
}

#[test]
fn it_is_there_to_read_also_while_the_file_cannot_be_written() {
    let place = Place::new("read-only");
    let mut vault = place.make();
    add(&mut vault, "Bank", "typed");
    vault.wait().unwrap();
    let mut vault = place.open();
    fs::remove_file(place.file()).unwrap();
    assert!(vault.take_waiting().is_err());
    assert_eq!(passwords(&vault), ["typed"]);
    assert!(vault.waiting_place().exists(), "goes on waiting");
}

#[test]
fn a_copy_that_is_there_already_is_not_doubled() {
    let place = Place::new("twice");
    let mut vault = place.make();
    add(&mut vault, "Bank", "typed");
    vault.wait().unwrap();
    // The file was written after all, but the program ended before it tidied.
    vault.save().unwrap();
    let mut vault = place.open();
    assert!(vault.take_waiting().unwrap());
    assert_eq!(passwords(&place.open()), ["typed"]);
}

#[test]
fn another_database_or_another_password_leaves_it_alone() {
    let place = Place::new("other");
    let mut vault = place.make();
    add(&mut vault, "Bank", "typed");
    vault.wait().unwrap();
    let kept = place.0.join("kept");
    let path = place.0.join("other/test.kdbx");
    let mut same_name = Vault::create(&path, &UNLOCK, &kept, cipher::least()).unwrap();
    assert!(!same_name.take_waiting().unwrap());

    let new = Unlock {
        password: "a new one",
        ..UNLOCK
    };
    let mut there = place.open();
    there.rekey("only a test", &new).unwrap();
    assert!(matches!(
        there.take_waiting(),
        Err(NotTaken {
            error: Error::WrongKey,
            ..
        })
    ));
    assert!(!vault.waiting_place().exists(), "set aside");
}

/// Another device gave the database a new password while something waited
/// here. Nothing that follows may take the only copy away.
#[test]
fn what_cannot_be_taken_in_outlives_every_later_save() {
    let place = Place::new("aside");
    let mut vault = place.make();
    add(&mut vault, "Bank", "typed");
    vault.wait().unwrap();
    let new = Unlock {
        password: "a new one",
        ..UNLOCK
    };
    place.open().rekey("only a test", &new).unwrap();

    let kept = place.0.join("kept");
    let mut vault = Vault::open(&place.file(), &new, &kept).unwrap();
    let aside = vault.take_waiting().unwrap_err().place;
    add(&mut vault, "Post", "later");
    vault.wait().unwrap();
    vault.wait().unwrap();
    vault.save().unwrap();
    vault.forget_waiting();
    assert!(!vault.waiting_place().exists());
    assert_eq!(
        passwords(&Vault::open(&aside, &UNLOCK, &kept).unwrap()),
        ["typed"]
    );
}

/// Two windows of time: what one put there, the other neither removes nor
/// writes over.
#[test]
fn only_its_own_copy_is_removed() {
    let place = Place::new("own");
    let mut first = place.make();
    let mut second = place.open();
    add(&mut first, "Bank", "first");
    add(&mut second, "Post", "second");
    first.wait().unwrap();
    second.wait().unwrap();
    first.forget_waiting();
    assert!(second.waiting_place().exists());
    let folder = second.waiting_place().parent().unwrap().to_owned();
    assert_eq!(fs::read_dir(folder).unwrap().count(), 2);
}

/// A save that hung for minutes puts its copy where a newer one lies. Both
/// come back, and nothing stays behind.
#[test]
fn what_was_set_aside_comes_back_too() {
    let place = Place::new("both");
    let mut first = place.make();
    let mut second = place.open();
    add(&mut second, "Post", "second");
    second.wait().unwrap();
    add(&mut first, "Bank", "first");
    first.wait().unwrap();
    let folder = first.waiting_place().parent().unwrap().to_owned();
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 2);
    assert!(place.open().take_waiting().unwrap());
    assert_eq!(passwords(&place.open()), ["first", "second"]);
    assert_eq!(fs::read_dir(&folder).unwrap().count(), 0);
}

#[test]
fn what_does_not_fit_is_told_every_time() {
    let place = Place::new("again");
    let mut vault = place.make();
    add(&mut vault, "Bank", "typed");
    vault.wait().unwrap();
    let new = Unlock {
        password: "a new one",
        ..UNLOCK
    };
    place.open().rekey("only a test", &new).unwrap();
    let mut vault = Vault::open(&place.file(), &new, &place.0.join("kept")).unwrap();
    let aside = vault.take_waiting().unwrap_err().place;
    assert_eq!(vault.take_waiting().unwrap_err().place, aside);
    assert!(aside.exists());
}
