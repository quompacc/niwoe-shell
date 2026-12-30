//! Changing entries through `put` and `delete`, also from two devices.

use std::fs;
use std::path::PathBuf;

use keepass::db::{fields, EntryId, Times};
use niwoe_vault::change::{bin, expires, for_ever, in_bin, Change, Filled, Folder};
use niwoe_vault::{cipher, Unlock, Vault};
use zeroize::Zeroizing;

const UNLOCK: Unlock = Unlock {
    password: "only a test",
    key_file: None,
    stick: None,
};

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> (Place, Vault) {
        let dir = std::env::temp_dir().join(format!("niwoe-change-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let place = Place(dir);
        let (file, kept) = (place.0.join("test.kdbx"), place.0.join("kept"));
        let vault = Vault::create(&file, &UNLOCK, &kept, cipher::least()).unwrap();
        (place, vault)
    }
    fn open(&self) -> Vault {
        Vault::open(&self.0.join("test.kdbx"), &UNLOCK, &self.0.join("kept")).unwrap()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn filled(name: &str, value: &str, secret: bool) -> Filled {
    Filled {
        name: name.into(),
        value: Zeroizing::new(value.into()),
        secret,
    }
}

fn change(vault: &Vault, id: Option<EntryId>, password: &str) -> Change {
    let there = id.and_then(|id| vault.db().entry(id).map(|e| e.parent().id()));
    Change {
        id,
        folder: Folder::There(there.unwrap_or(vault.db().root().id())),
        fields: vec![
            filled(fields::TITLE, "Konto", false),
            filled(fields::PASSWORD, password, true),
            filled("Thunderbird", "abcd", true),
        ],
        expires: id.and_then(|id| vault.db().entry(id).and_then(|e| expires(&e))),
    }
}

fn past(vault: &Vault, id: EntryId) -> usize {
    let entry = vault.db().entry(id).unwrap();
    entry.history.iter().flat_map(|h| h.get_entries()).count()
}

#[test]
fn an_entry_is_made_changed_and_keeps_its_past() {
    let (place, mut vault) = Place::new("made");
    let new = change(&vault, None, "first");
    let id = vault.put(&new).unwrap();
    vault.save().unwrap();
    let mut vault = place.open();
    assert_eq!(past(&vault, id), 0);
    // Nothing changed: no state more, no other time.
    let same = change(&vault, Some(id), "first");
    let time = vault.db().entry(id).unwrap().times.last_modification;
    vault.put(&same).unwrap();
    assert_eq!(past(&vault, id), 0);
    assert_eq!(vault.db().entry(id).unwrap().times.last_modification, time);
    let mut next = change(&vault, Some(id), "second");
    next.fields.pop();
    vault.put(&next).unwrap();
    vault.save().unwrap();
    let vault = place.open();
    let entry = vault.db().entry(id).unwrap();
    assert_eq!(entry.get(fields::PASSWORD), Some("second"));
    assert!(entry.fields[fields::PASSWORD].is_protected());
    assert_eq!(entry.get("Thunderbird"), None);
    assert_eq!(entry.get(fields::URL), Some(""), "the usual ones stay");
    let before = entry.historical(0).unwrap();
    assert_eq!(before.get(fields::PASSWORD), Some("first"));
    assert_eq!(before.get("Thunderbird"), Some("abcd"));
}

#[test]
fn a_changed_password_ends_the_reminder_and_nothing_else_does() {
    let (_place, mut vault) = Place::new("expiry");
    let new = change(&vault, None, "first");
    let id = vault.put(&new).unwrap();
    {
        let mut entry = vault.db_mut().entry_mut(id).unwrap();
        entry.times.expires = Some(true);
        entry.times.expiry = Times::now() - std::time::Duration::from_secs(9);
    }
    let expires = |v: &Vault| v.db().entry(id).unwrap().times.expires;
    let mut title = change(&vault, Some(id), "first");
    title.fields[0].value = Zeroizing::new("Anders".into());
    vault.put(&title).unwrap();
    assert_eq!(expires(&vault), Some(true));
    let next = change(&vault, Some(id), "second");
    vault.put(&next).unwrap();
    assert_eq!(expires(&vault), Some(false));
}

#[test]
fn deleting_goes_to_the_bin_first_and_can_be_undone() {
    let (place, mut vault) = Place::new("bin");
    let new = change(&vault, None, "first");
    let id = vault.put(&new).unwrap();
    assert!(!for_ever(vault.db(), id));
    assert!(vault.delete(id, "Papierkorb"));
    vault.save().unwrap();
    let mut vault = place.open();
    assert!(in_bin(vault.db(), id) && for_ever(vault.db(), id));
    let mut back = change(&vault, Some(id), "first");
    back.folder = Folder::New("Privat".into());
    vault.put(&back).unwrap();
    assert!(!in_bin(vault.db(), id));
    assert_eq!(past(&vault, id), 0, "moving is no other state");
    vault.delete(id, "Papierkorb");
    vault.delete(id, "Papierkorb");
    vault.save().unwrap();
    let mut vault = place.open();
    assert!(vault.db().entry(id).is_none() && bin(vault.db()).is_some());
    assert!(!vault.delete(id, "Papierkorb"));
    assert!(vault.put(&change(&vault, Some(id), "x")).is_none());
}

#[test]
fn one_device_moves_and_the_other_changes() {
    let (place, mut vault) = Place::new("both");
    let new = change(&vault, None, "first");
    let id = vault.put(&new).unwrap();
    {
        // As if made a while ago: times are whole seconds.
        let mut entry = vault.db_mut().entry_mut(id).unwrap();
        let before = Times::now() - std::time::Duration::from_secs(60);
        entry.times.last_modification = Some(before);
        entry.times.location_changed = Some(before);
    }
    vault.save().unwrap();
    let (mut one, mut two) = (place.open(), place.open());
    one.delete(id, "Papierkorb");
    one.save().unwrap();
    let next = change(&two, Some(id), "second");
    two.put(&next).unwrap();
    let other = change(&two, None, "other");
    let new = two.put(&other).unwrap();
    assert!(two.save().unwrap(), "took over what the first wrote");
    let after = place.open();
    let entry = after.db().entry(id).unwrap();
    assert_eq!(entry.get(fields::PASSWORD), Some("second"));
    assert!(in_bin(after.db(), id));
    assert!(after.db().entry(new).is_some());
}

#[test]
#[ignore = "needs keepassxc-cli"]
fn keepassxc_reads_what_was_made_and_deleted() {
    let (place, mut vault) = Place::new("xc");
    let mut new = change(&vault, None, "Grün#1");
    new.folder = Folder::New("Privat".into());
    let otp = niwoe_vault::otp::address("GEZD GNBV GY3T QOJQ").unwrap();
    new.fields.push(filled(fields::OTP, &otp, true));
    vault.put(&new).unwrap();
    let mut old = change(&vault, None, "alt");
    old.fields[0].value = Zeroizing::new("Weg".into());
    let old = vault.put(&old).unwrap();
    vault.delete(old, "Papierkorb");
    vault.save().unwrap();
    let ask = |args: &[&str]| {
        use std::io::Write;
        let mut child = std::process::Command::new("keepassxc-cli")
            .args(args)
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut input = child.stdin.take().unwrap();
        input.write_all(b"only a test\n").unwrap();
        drop(input);
        let out = child.wait_with_output().unwrap();
        assert!(out.status.success(), "{args:?}");
        String::from_utf8(out.stdout).unwrap()
    };
    let file = place.0.join("test.kdbx");
    let file = file.to_str().unwrap();
    let list = ask(&["ls", "-q", "-R", "-f", file]);
    assert!(
        list.contains("Privat/Konto") && list.contains("Papierkorb/Weg"),
        "{list}"
    );
    let show = ask(&[
        "show",
        "-q",
        "-s",
        "-a",
        "Password",
        "-a",
        "Thunderbird",
        file,
        "Privat/Konto",
    ]);
    assert_eq!(show, "Grün#1\nabcd\n");
    let code = ask(&["show", "-q", "-t", file, "Privat/Konto"]);
    assert_eq!(code.trim().len(), 6);
}
