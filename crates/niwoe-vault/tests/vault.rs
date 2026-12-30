//! Opening, changing and saving, also from two devices at once. Only made-up
//! databases, in a folder of their own.

use std::fs;
use std::path::PathBuf;

use keepass::config::{DatabaseConfig, KdfConfig};
use keepass::db::{fields, EntryId, Times, Value};
use niwoe_vault::{cipher, Error, Unlock, Vault};

const PASSWORD: &str = "only a test";

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let dir = std::env::temp_dir().join(format!("niwoe-vault-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Place(dir)
    }
    fn file(&self) -> PathBuf {
        self.0.join("test.kdbx")
    }
    fn open(&self) -> Vault {
        self.with(PASSWORD).unwrap()
    }
    fn with(&self, password: &str) -> Result<Vault, Error> {
        let unlock = Unlock {
            password,
            key_file: None,
            stick: None,
        };
        Vault::open(&self.file(), &unlock, &self.0.join("kept"))
    }
    /// A database with one entry.
    fn filled(&self) -> EntryId {
        let unlock = Unlock {
            password: PASSWORD,
            key_file: None,
            stick: None,
        };
        let mut vault =
            Vault::create(&self.file(), &unlock, &self.0.join("kept"), quick()).unwrap();
        let id = add(&mut vault, "Konto", "first");
        assert!(!vault.save().unwrap());
        id
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// Little work for the key: these tests are not about that.
fn quick() -> DatabaseConfig {
    let mut config = cipher::recommended(4);
    if let KdfConfig::Argon2id { memory, .. } = &mut config.kdf_config {
        *memory = 1024 * 1024;
    }
    config
}

fn add(vault: &mut Vault, title: &str, password: &str) -> EntryId {
    let mut root = vault.db_mut().root_mut();
    let mut entry = root.add_entry();
    entry.set_unprotected(fields::TITLE, title);
    entry.set_protected(fields::PASSWORD, password);
    entry.id()
}

/// Set a password, as if `later` seconds from now: times in the file are
/// whole seconds.
fn set(vault: &mut Vault, id: EntryId, password: &str, later: u64) {
    assert!(vault.edit(id, |e| e.set_protected(fields::PASSWORD, password)));
    let mut entry = vault.db_mut().entry_mut(id).unwrap();
    let time = Times::now() + std::time::Duration::from_secs(later);
    entry.times.last_modification = Some(time);
}

fn password(vault: &Vault, id: EntryId) -> String {
    let entry = vault.db().entry(id).unwrap();
    entry.get(fields::PASSWORD).unwrap().to_owned()
}

fn past(vault: &Vault, id: EntryId) -> Vec<String> {
    let entry = vault.db().entry(id).unwrap();
    let states = entry.history.iter().flat_map(|h| h.get_entries());
    states
        .map(|e| e.get(fields::PASSWORD).unwrap().to_owned())
        .collect()
}

#[test]
fn what_was_saved_is_there_again_with_its_past_in_order() {
    let place = Place::new("again");
    let id = place.filled();
    for (n, new) in ["second", "third"].into_iter().enumerate() {
        let mut vault = place.open();
        set(&mut vault, id, new, 10 * (n as u64 + 1));
        vault.save().unwrap();
    }
    let vault = place.open();
    assert_eq!(password(&vault, id), "third");
    assert_eq!(past(&vault, id), ["first", "second"]);
}

#[test]
fn two_devices_change_different_entries() {
    let place = Place::new("different");
    let id = place.filled();
    let (mut here, mut phone) = (place.open(), place.open());
    let other = add(&mut phone, "Vom Handy", "phone");
    phone.save().unwrap();
    set(&mut here, id, "here", 10);
    assert!(here.save().unwrap(), "takes over what the phone wrote");
    let after = place.open();
    assert_eq!(password(&after, id), "here");
    assert_eq!(past(&after, id), ["first"]);
    assert_eq!(password(&after, other), "phone");
}

#[test]
fn two_devices_change_the_same_entry_and_no_password_is_lost() {
    for (here_later, phone_later, wins, loses) in [
        (20, 10, "here", "phone"),
        (10, 20, "phone", "here"),
        (10, 10, "", ""),
    ] {
        let place = Place::new(&format!("same-{here_later}-{phone_later}"));
        let id = place.filled();
        let (mut here, mut phone) = (place.open(), place.open());
        set(&mut phone, id, "phone", phone_later);
        phone.save().unwrap();
        set(&mut here, id, "here", here_later);
        here.save().unwrap();
        let after = place.open();
        let mut all = past(&after, id);
        all.push(password(&after, id));
        for lost in ["first", "here", "phone"] {
            assert!(all.iter().any(|p| p == lost), "{lost} is gone: {all:?}");
        }
        if !wins.is_empty() {
            assert_eq!(password(&after, id), wins);
            assert!(past(&after, id).iter().any(|p| p == loses));
        }
    }
}

#[test]
fn what_one_device_deletes_stays_deleted() {
    let place = Place::new("deleted");
    let id = place.filled();
    let (mut here, mut phone) = (place.open(), place.open());
    let mut entry = phone.db_mut().entry_mut(id).unwrap();
    let at = Times::now() + std::time::Duration::from_secs(5);
    entry.track_changes().remove();
    phone.db_mut().deleted_objects.insert(id.uuid(), Some(at));
    phone.save().unwrap();
    add(&mut here, "Neu", "new");
    here.save().unwrap();
    assert!(place.open().db().entry(id).is_none());
    assert_eq!(place.open().db().num_entries(), 1);
}

#[test]
fn attachments_survive_both_devices() {
    let place = Place::new("files");
    let id = place.filled();
    let mut vault = place.open();
    vault.edit(id, |e| {
        e.add_attachment("codes.txt", Value::protected(b"1234".to_vec()));
    });
    vault.save().unwrap();
    let (mut here, mut phone) = (place.open(), place.open());
    set(&mut phone, id, "phone", 10);
    phone.save().unwrap();
    set(&mut here, id, "here", 20);
    here.save().unwrap();
    let after = place.open();
    assert_eq!(past(&after, id), ["first", "first", "phone"]);
    let entry = after.db().entry(id).unwrap();
    assert_eq!(
        **entry.attachment_by_name("codes.txt").unwrap().data,
        *b"1234"
    );
}

#[test]
fn a_file_replaced_by_another_database_is_left_alone() {
    let place = Place::new("foreign");
    let id = place.filled();
    let mut here = place.open();
    fs::remove_file(place.file()).unwrap();
    place.filled();
    let foreign = fs::read(place.file()).unwrap();
    set(&mut here, id, "here", 10);
    assert!(matches!(here.save(), Err(Error::Conflict)));
    assert_eq!(fs::read(place.file()).unwrap(), foreign);
    // Nor is one with another password, or a broken one.
    fs::write(place.file(), b"half a file").unwrap();
    assert!(matches!(here.save(), Err(Error::Conflict)));
    assert_eq!(fs::read(place.file()).unwrap(), b"half a file");
}

#[test]
fn the_wrong_password_is_told_from_a_broken_file() {
    let place = Place::new("wrong");
    place.filled();
    assert!(matches!(place.with("another"), Err(Error::WrongKey)));
    let mut bytes = fs::read(place.file()).unwrap();
    let end = bytes.len() - 40;
    bytes[end] ^= 1;
    fs::write(place.file(), &bytes).unwrap();
    assert!(matches!(place.with(PASSWORD), Err(Error::Damaged)));
    fs::write(place.file(), b"").unwrap();
    assert!(matches!(place.with(PASSWORD), Err(Error::Damaged)));
}

#[test]
fn a_key_file_is_needed_when_there_is_one() {
    let place = Place::new("keyfile");
    let key = place.0.join("key");
    fs::write(&key, [7u8; 100]).unwrap();
    let both = Unlock {
        password: PASSWORD,
        key_file: Some(&key),
        stick: None,
    };
    let kept = place.0.join("kept");
    Vault::create(&place.file(), &both, &kept, quick()).unwrap();
    assert!(Vault::open(&place.file(), &both, &kept).is_ok());
    assert!(matches!(place.with(PASSWORD), Err(Error::WrongKey)));
}

#[test]
fn old_versions_are_kept_at_home_and_nothing_else_is_removed() {
    let place = Place::new("kept");
    let id = place.filled();
    let kept = place.0.join("kept");
    let mine = kept.join("test.meine Kopie.kdbx");
    fs::write(&mine, b"x").unwrap();
    for n in 0..24 {
        fs::write(kept.join(format!("test.{n:013}.kdbx")), b"old").unwrap();
    }
    let before = fs::read(place.file()).unwrap();
    let mut vault = place.open();
    set(&mut vault, id, "second", 10);
    vault.save().unwrap();
    let mut names: Vec<_> = fs::read_dir(&kept)
        .unwrap()
        .map(|e| e.unwrap().path())
        .collect();
    names.sort();
    assert!(mine.exists());
    assert_eq!(names.len(), 21);
    let mut versions = names.iter().filter(|p| **p != mine);
    assert_eq!(fs::read(versions.next_back().unwrap()).unwrap(), before);
}

#[test]
fn creating_never_replaces_a_file() {
    let place = Place::new("create");
    fs::write(place.file(), b"mine").unwrap();
    let unlock = Unlock {
        password: PASSWORD,
        key_file: None,
        stick: None,
    };
    let made = Vault::create(&place.file(), &unlock, &place.0.join("kept"), quick());
    assert!(matches!(made, Err(Error::Io(_))));
    assert_eq!(fs::read(place.file()).unwrap(), b"mine");
}

#[test]
fn a_weak_database_gets_the_recommended_encryption() {
    let place = Place::new("weak");
    let id = place.filled();
    let mut vault = place.open();
    assert!(vault.is_weak());
    vault.strengthen(4);
    vault.save().unwrap();
    let after = place.open();
    assert!(!after.is_weak());
    assert_eq!(password(&after, id), "first");
}

/// KeePassXC as the other device. Needs `keepassxc-cli`, which the CI does
/// not have: `cargo test -p niwoe-vault -- --ignored`.
#[test]
#[ignore = "needs keepassxc-cli"]
fn keepassxc_and_we_take_turns() {
    use std::io::Write;
    use std::process::{Command, Stdio};
    let cli = |args: &[&str], input: &str| {
        let mut child = Command::new("keepassxc-cli")
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(input.as_bytes()).unwrap();
        drop(stdin);
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "{args:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let place = Place::new("keepassxc");
    let id = place.filled();
    let file = place.file();
    let file = file.to_str().unwrap();
    let mut here = place.open();
    let unlock = format!("{PASSWORD}\n");
    let both = format!("{PASSWORD}\nfrom xc\n");
    cli(&["add", "-q", "-u", "mara", "-p", file, "Aus XC"], &both);
    set(&mut here, id, "here ä&<", 10);
    assert!(here.save().unwrap());
    let show = |title| {
        cli(
            &["show", "-q", "-s", "-a", "Password", file, title],
            &unlock,
        )
    };
    assert_eq!(show("Konto").trim_end(), "here ä&<");
    assert_eq!(show("Aus XC").trim_end(), "from xc");
    // And back: XC writes the file we wrote.
    cli(&["edit", "-q", "-u", "neu", file, "Konto"], &unlock);
    let after = place.open();
    let entry = after.db().entry(id).unwrap();
    assert_eq!(entry.get(fields::USERNAME), Some("neu"));
    assert_eq!(past(&after, id), ["first", "here ä&<"]);
}
