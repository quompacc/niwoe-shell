//! Another master password or key file, also with a second device. Only
//! made-up databases, in a folder of their own.

use std::fs;
use std::io::Write;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use keepass::config::{DatabaseConfig, KdfConfig};
use niwoe_vault::{cipher, fields, key_file, Error, Unlock, Vault};

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let dir = std::env::temp_dir().join(format!("niwoe-rekey-{name}-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let place = Place(dir);
        let kept = place.0.join("kept");
        let mut vault = Vault::create(&place.file(), &with("old", None), &kept, quick()).unwrap();
        add(&mut vault, "Konto");
        vault.save().unwrap();
        place
    }
    fn file(&self) -> PathBuf {
        self.0.join("test.kdbx")
    }
    fn open(&self, password: &str, key: Option<&Path>) -> Result<Vault, Error> {
        Vault::open(&self.file(), &with(password, key), &self.0.join("kept"))
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn with<'a>(password: &'a str, key_file: Option<&'a Path>) -> Unlock<'a> {
    Unlock {
        password,
        key_file,
        stick: None,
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

fn add(vault: &mut Vault, title: &str) {
    let mut root = vault.db_mut().root_mut();
    root.add_entry().set_unprotected(fields::TITLE, title);
}

#[test]
fn only_who_knows_the_password_changes_it() {
    let place = Place::new("password");
    let before = fs::read(place.file()).unwrap();
    let mut vault = place.open("old", None).unwrap();
    for wrong in ["", "Old", "new"] {
        let refused = vault.rekey(wrong, &with("new", None));
        assert!(matches!(refused, Err(Error::WrongKey)), "{wrong:?}");
    }
    assert_eq!(fs::read(place.file()).unwrap(), before);
    assert!(!vault.rekey("old", &with("new", None)).unwrap());
    assert!(matches!(place.open("old", None), Err(Error::WrongKey)));
    let again = place.open("new", None).unwrap();
    assert_eq!(again.db().num_entries(), 1);
    assert!(again.db().meta.master_key_changed.is_some());
    // What is open goes on with the new one.
    add(&mut vault, "Danach");
    assert!(!vault.save().unwrap());
    assert!(!vault.rekey("new", &with("third", None)).unwrap());
    assert_eq!(place.open("third", None).unwrap().db().num_entries(), 2);
}

#[test]
fn a_key_file_comes_and_goes() {
    let place = Place::new("key");
    let key = place.0.join("a.keyx");
    key_file::make(&key).unwrap();
    let mode = fs::metadata(&key).unwrap().permissions().mode();
    assert_eq!(mode & 0o777, 0o600);
    let made = fs::read(&key).unwrap();
    assert!(key_file::make(&key).is_err(), "never replaced");
    assert_eq!(fs::read(&key).unwrap(), made);
    let other = place.0.join("b.keyx");
    key_file::make(&other).unwrap();
    assert_ne!(fs::read(&other).unwrap(), made);

    let mut vault = place.open("old", None).unwrap();
    let gone = place.0.join("c.keyx");
    let refused = vault.rekey("old", &with("old", Some(&gone)));
    assert!(matches!(refused, Err(Error::NoKeyFile(_))));
    vault.rekey("old", &with("old", Some(&key))).unwrap();
    assert!(matches!(place.open("old", None), Err(Error::WrongKey)));
    let wrong = place.open("old", Some(&other));
    assert!(matches!(wrong, Err(Error::WrongKey)));
    // The stick it was on is lost, but the database is still open.
    let mut vault = place.open("old", Some(&key)).unwrap();
    fs::remove_file(&key).unwrap();
    vault.rekey("old", &with("old", None)).unwrap();
    assert!(place.open("old", None).is_ok());
    // A key file alone, as others may have made it.
    vault.rekey("old", &with("", Some(&other))).unwrap();
    let mut vault = place.open("", Some(&other)).unwrap();
    let refused = vault.rekey("old", &with("new", None));
    assert!(matches!(refused, Err(Error::WrongKey)));
    vault.rekey("", &with("new", None)).unwrap();
    assert!(place.open("new", None).is_ok());
}

#[test]
fn what_another_device_wrote_comes_along_and_that_device_is_told() {
    let place = Place::new("two");
    let (mut here, mut there) = (
        place.open("old", None).unwrap(),
        place.open("old", None).unwrap(),
    );
    add(&mut there, "Vom Handy");
    there.save().unwrap();
    assert!(here.rekey("old", &with("new", None)).unwrap());
    assert_eq!(place.open("new", None).unwrap().db().num_entries(), 2);
    let now = fs::read(place.file()).unwrap();
    add(&mut there, "Zu spät");
    assert!(matches!(there.save(), Err(Error::KeyChanged)));
    assert_eq!(fs::read(place.file()).unwrap(), now);
}

#[test]
fn nothing_changes_when_it_cannot_be_written() {
    let place = Place::new("fails");
    let mut vault = place.open("old", None).unwrap();
    let away = place.0.join("away");
    fs::rename(place.file(), &away).unwrap();
    let failed = vault.rekey("old", &with("new", None));
    assert!(matches!(failed, Err(Error::Io(_))));
    fs::rename(&away, place.file()).unwrap();
    add(&mut vault, "Weiter");
    vault.save().unwrap();
    assert_eq!(place.open("old", None).unwrap().db().num_entries(), 2);
}

#[test]
#[ignore = "needs keepassxc-cli"]
fn keepassxc_opens_it_with_our_key_file() {
    let place = Place::new("xc");
    let key = place.0.join("a.keyx");
    key_file::make(&key).unwrap();
    let mut vault = place.open("old", None).unwrap();
    vault.rekey("old", &with("new", Some(&key))).unwrap();
    let ls = |key: Option<&Path>, password: &str| {
        let mut command = Command::new("keepassxc-cli");
        command.args(["ls", "-q"]).env("LC_ALL", "C.UTF-8");
        if let Some(key) = key {
            command.arg("-k").arg(key);
        }
        let mut child = command
            .arg(place.file())
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        writeln!(child.stdin.take().unwrap(), "{password}").unwrap();
        let out = child.wait_with_output().unwrap();
        let said = String::from_utf8(out.stdout).unwrap();
        (said, String::from_utf8(out.stderr).unwrap())
    };
    let (listed, warned) = ls(Some(&key), "new");
    assert!(listed.contains("Konto"), "{warned}");
    assert!(warned.is_empty(), "{warned}");
    assert!(!ls(None, "new").0.contains("Konto"));
    // With a changed letter the sum does not fit: it says so.
    let text = fs::read_to_string(&key).unwrap();
    let at = text.find("\">\n\t\t\t").unwrap() + 6;
    let letter = if &text[at..=at] == "1" { "2" } else { "1" };
    let broken = place.0.join("broken.keyx");
    fs::write(
        &broken,
        format!("{}{letter}{}", &text[..at], &text[at + 1..]),
    )
    .unwrap();
    assert!(!ls(Some(&broken), "new").0.contains("Konto"));
}
