//! What KeePassXC makes of our encryption, and we of its old one. Needs
//! `keepassxc-cli`: `cargo test -p niwoe-vault -- --ignored`.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

use niwoe_vault::cipher::Manual;
use niwoe_vault::{Unlock, Vault};

const PASSWORD: &str = "only a test";
const UNLOCK: Unlock<'static> = Unlock {
    password: PASSWORD,
    key_file: None,
    stick: None,
};

struct Place(PathBuf);

impl Place {
    fn new(name: &str) -> Place {
        let dir = std::env::temp_dir().join(format!("niwoe-xc-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Place(dir)
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn cli(args: &[&str], file: &Path, input: &str) -> String {
    let mut child = Command::new("keepassxc-cli")
        .args(args)
        .arg(file)
        .env("LC_ALL", "C")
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
}

#[test]
#[ignore = "needs keepassxc-cli"]
fn it_opens_what_was_chosen_by_hand() {
    let place = Place::new("manual");
    let file = place.0.join("a.kdbx");
    let all = [
        (false, false, 1),
        (true, false, 4),
        (false, true, 8),
        (true, true, 2),
    ];
    for (chacha20, argon2d, lanes) in all {
        let manual = Manual {
            chacha20,
            argon2d,
            lanes,
            memory: 128,
            seconds: 1,
        };
        let kept = place.0.join("kept");
        Vault::create(&file, &UNLOCK, &kept, manual.config()).unwrap();
        let told = cli(&["db-info", "-q"], &file, "only a test\n");
        assert_eq!(told.contains("ChaCha20"), chacha20, "{told}");
        assert_eq!(told.contains("Argon2d"), argon2d, "{told}");
        std::fs::remove_file(&file).unwrap();
    }
}

#[test]
#[ignore = "needs keepassxc-cli"]
fn an_old_file_of_it_is_renewed() {
    let place = Place::new("old");
    let file = place.0.join("a.kdbx");
    let twice = "only a test\nonly a test\n";
    cli(&["db-create", "-q", "-t", "100", "-p"], &file, twice);
    let version = std::fs::read(&file).unwrap()[10];
    assert_eq!(version, 3, "KDBX 3.1");
    let kept = place.0.join("kept");
    let mut vault = Vault::open(&file, &UNLOCK, &kept).unwrap();
    assert!(vault.is_weak());
    vault.strengthen(4);
    vault.save().unwrap();
    assert_eq!(std::fs::read(&file).unwrap()[10], 4);
    let told = cli(&["db-info", "-q"], &file, "only a test\n");
    assert!(told.contains("Argon2id"), "{told}");
    assert!(!Vault::open(&file, &UNLOCK, &kept).unwrap().is_weak());
}
