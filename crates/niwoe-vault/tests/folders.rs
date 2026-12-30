//! Folders and expiry dates, also from two devices.

use std::fs;
use std::path::PathBuf;
use std::time::Duration;

use keepass::db::{fields, EntryId, GroupId, Times};
use niwoe_vault::change::{self, expires, Change, Filled, Folder};
use niwoe_vault::due::{due, Due};
use niwoe_vault::folders::{for_ever, in_bin, is_fixed, is_taken};
use niwoe_vault::{cipher, Unlock, Vault};
use zeroize::Zeroizing;

const UNLOCK: Unlock = Unlock {
    password: "only a test",
    key_file: None,
    stick: None,
};
const BIN: &str = "Papierkorb";
const DAY: i64 = 86_400;

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> (Place, Vault) {
        let dir = std::env::temp_dir().join(format!("niwoe-folders-{name}-{}", std::process::id()));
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
    /// Saved as if a while ago, and opened on two devices: times are whole
    /// seconds.
    fn two(&self, vault: &mut Vault) -> (Vault, Vault) {
        let before = Some(Times::now() - Duration::from_secs(60));
        let db = vault.db_mut();
        let entries: Vec<EntryId> = db.iter_all_entries().map(|e| e.id()).collect();
        let groups: Vec<GroupId> = db.iter_all_groups().map(|g| g.id()).collect();
        for id in entries {
            let mut entry = db.entry_mut(id).unwrap();
            entry.times.last_modification = before;
            entry.times.location_changed = before;
        }
        for id in groups {
            let mut group = db.group_mut(id).unwrap();
            group.times.last_modification = before;
            group.times.location_changed = before;
        }
        vault.save().unwrap();
        (self.open(), self.open())
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn change(id: Option<EntryId>, folder: Folder, password: &str) -> Change {
    let filled = |name: &str, value: &str, secret| Filled {
        name: name.into(),
        value: Zeroizing::new(value.into()),
        secret,
    };
    Change {
        id,
        folder,
        fields: vec![
            filled(fields::TITLE, "Konto", false),
            filled(fields::PASSWORD, password, true),
        ],
        expires: None,
    }
}

/// An entry in a new folder.
fn filed(vault: &mut Vault, folder: &str) -> (EntryId, GroupId) {
    let new = change(None, Folder::New(folder.into()), "first");
    let id = vault.put(&new).unwrap();
    let folder = vault.db().entry(id).unwrap().parent().id();
    (id, folder)
}

#[test]
fn a_folder_gets_a_name_and_goes_and_comes_back() {
    let (place, mut vault) = Place::new("way");
    let (id, folder) = filed(&mut vault, "Reisen");
    let (_, other) = filed(&mut vault, "Haus");
    assert!(is_taken(vault.db(), folder, "haus"));
    assert!(!is_taken(vault.db(), folder, "reisen"), "its own");
    assert!(vault.rename(folder, "Urlaub"));
    // Within another folder: it finds back there.
    vault
        .db_mut()
        .group_mut(folder)
        .unwrap()
        .move_to(other)
        .unwrap();
    assert!(!for_ever(vault.db(), folder));
    assert!(vault.delete_folder(folder, BIN));
    vault.save().unwrap();

    let mut vault = place.open();
    assert_eq!(vault.db().group(folder).unwrap().name, "Urlaub");
    assert!(in_bin(vault.db(), folder) && change::in_bin(vault.db(), id));
    assert!(vault.restore_folder(folder));
    let parent = vault.db().group(folder).unwrap().parent().unwrap().id();
    assert_eq!(parent, other);
    // When that is in the bin too, to the top.
    vault.delete_folder(folder, BIN);
    vault.delete_folder(other, BIN);
    assert!(vault.restore_folder(folder));
    let parent = vault.db().group(folder).unwrap().parent().unwrap().id();
    assert_eq!(parent, vault.db().root().id());

    vault.delete_folder(folder, BIN);
    assert!(for_ever(vault.db(), folder));
    assert!(vault.delete_folder(folder, BIN));
    vault.save().unwrap();
    let vault = place.open();
    assert!(vault.db().group(folder).is_none() && vault.db().entry(id).is_none());
}

#[test]
fn the_outermost_folder_and_the_bin_stay() {
    let (_place, mut vault) = Place::new("fixed");
    let (id, folder) = filed(&mut vault, "Reisen");
    vault.delete(id, BIN);
    let bin = change::bin(vault.db()).unwrap();
    let root = vault.db().root().id();
    for fixed in [root, bin] {
        assert!(!vault.rename(fixed, "x") && !vault.delete_folder(fixed, BIN));
        assert!(!vault.restore_folder(fixed));
    }
    // Another program may have put the bin into a folder.
    vault
        .db_mut()
        .group_mut(bin)
        .unwrap()
        .move_to(folder)
        .unwrap();
    assert!(is_fixed(vault.db(), folder));
    assert!(!vault.delete_folder(folder, BIN));
    assert!(vault.db().entry(id).is_some());
}

#[test]
fn without_a_bin_a_folder_goes_for_ever() {
    let (_place, mut vault) = Place::new("nobin");
    let (id, folder) = filed(&mut vault, "Reisen");
    vault.db_mut().meta.recyclebin_enabled = Some(false);
    assert!(for_ever(vault.db(), folder));
    assert!(vault.delete_folder(folder, BIN));
    assert!(vault.db().entry(id).is_none() && change::bin(vault.db()).is_none());
}

#[test]
fn one_device_renames_and_the_other_changes_what_is_in_it() {
    let (place, mut vault) = Place::new("rename");
    let (id, folder) = filed(&mut vault, "Reisen");
    let (mut one, mut two) = place.two(&mut vault);
    one.rename(folder, "Urlaub");
    one.save().unwrap();
    two.put(&change(Some(id), Folder::There(folder), "second"));
    assert!(two.save().unwrap());
    let after = place.open();
    assert_eq!(after.db().group(folder).unwrap().name, "Urlaub");
    let entry = after.db().entry(id).unwrap();
    assert_eq!(entry.get(fields::PASSWORD), Some("second"));
}

#[test]
fn what_another_device_puts_into_a_deleted_folder_is_not_lost() {
    for ever in [false, true] {
        let (place, mut vault) = Place::new(&format!("gone-{ever}"));
        let (id, folder) = filed(&mut vault, "Reisen");
        let (mut one, mut two) = place.two(&mut vault);
        one.db_mut().meta.recyclebin_enabled = Some(!ever);
        one.delete_folder(folder, BIN);
        one.save().unwrap();
        std::thread::sleep(Duration::from_millis(1100));
        let new = two
            .put(&change(None, Folder::There(folder), "new"))
            .unwrap();
        two.save().unwrap();
        let after = place.open();
        let entry = after.db().entry(new).unwrap();
        assert_eq!(entry.get(fields::PASSWORD), Some("new"));
        assert_eq!(entry.parent().id(), folder);
        assert_eq!(in_bin(after.db(), folder), !ever);
        // Untouched since: that one is gone when it went for ever.
        assert_eq!(after.db().entry(id).is_some(), !ever);
    }
}

#[test]
fn a_folder_gone_for_ever_goes_on_the_other_device_too() {
    let (place, mut vault) = Place::new("both");
    let (id, folder) = filed(&mut vault, "Reisen");
    let (mut one, mut two) = place.two(&mut vault);
    one.delete_folder(folder, BIN);
    one.delete_folder(folder, BIN);
    one.save().unwrap();
    let (other, _) = filed(&mut two, "Haus");
    two.save().unwrap();
    let after = place.open();
    assert!(after.db().group(folder).is_none() && after.db().entry(id).is_none());
    assert!(after.db().entry(other).is_some());
}

#[test]
fn an_expiry_is_set_moved_and_taken_away() {
    let (place, mut vault) = Place::new("expiry");
    let (id, folder) = filed(&mut vault, "Reisen");
    let now = Times::now().and_utc().timestamp();
    let mut next = change(Some(id), Folder::There(folder), "first");
    next.expires = Some(now + 5 * DAY + 60);
    vault.put(&next).unwrap();
    vault.save().unwrap();
    let mut vault = place.open();
    let entry = vault.db().entry(id).unwrap();
    assert_eq!(expires(&entry), next.expires);
    assert_eq!(due(&entry), Some(Due::Expires(5)));
    // A new password with a new date keeps the date.
    next = change(Some(id), Folder::There(folder), "second");
    next.expires = Some(now - DAY);
    vault.put(&next).unwrap();
    let entry = vault.db().entry(id).unwrap();
    assert_eq!(due(&entry), Some(Due::Expired));
    next.expires = None;
    vault.put(&next).unwrap();
    vault.save().unwrap();
    let vault = place.open();
    let entry = vault.db().entry(id).unwrap();
    assert_eq!((expires(&entry), due(&entry)), (None, None));
}

#[test]
fn an_expiry_from_another_device_comes_along() {
    let (place, mut vault) = Place::new("expiry-two");
    let (id, folder) = filed(&mut vault, "Reisen");
    let (mut one, mut two) = place.two(&mut vault);
    let mut next = change(Some(id), Folder::There(folder), "first");
    next.expires = Some(Times::now().and_utc().timestamp() + 90 * DAY);
    one.put(&next).unwrap();
    one.save().unwrap();
    filed(&mut two, "Haus");
    two.save().unwrap();
    let after = place.open();
    assert_eq!(expires(&after.db().entry(id).unwrap()), next.expires);
}

#[test]
#[ignore = "needs keepassxc-cli"]
fn keepassxc_reads_folders_and_expiry() {
    let (place, mut vault) = Place::new("xc");
    let (_, folder) = filed(&mut vault, "Reisen");
    let (_, gone) = filed(&mut vault, "Haus");
    let mut dated = change(None, Folder::There(folder), "dated");
    dated.expires = Some(1_830_297_540); // 2027-12-31 23:59 UTC
    vault.put(&dated).unwrap();
    vault.rename(folder, "Urlaub");
    vault.delete_folder(gone, BIN);
    vault.save().unwrap();
    let ask = |args: &[&str]| {
        use std::io::Write;
        let mut child = std::process::Command::new("keepassxc-cli")
            .args(args)
            .arg(place.0.join("test.kdbx"))
            .env("LC_ALL", "C.UTF-8")
            .stdin(std::process::Stdio::piped())
            .stdout(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        let mut stdin = child.stdin.take().unwrap();
        stdin.write_all(b"only a test\n").unwrap();
        drop(stdin);
        String::from_utf8(child.wait_with_output().unwrap().stdout).unwrap()
    };
    let list = ask(&["ls", "-q", "-R", "-f"]);
    assert!(list.contains("Urlaub/Konto"), "{list}");
    assert!(list.contains("Papierkorb/Haus/Konto"), "{list}");
    let xml = ask(&["export", "-q", "-f", "xml"]);
    assert!(xml.contains("<Expires>True</Expires>"), "{xml}");
}
