use super::*;
use niwoe_sys::scrap::Scrap;
use std::os::unix::fs::PermissionsExt;
use zeroize::Zeroizing;

#[test]
fn it_is_private_opened_once_and_never_with_a_new_key() {
    let dir = Scrap::new("post");
    let mail = dir.join("niwoe/mail");
    let key: fn(bool) -> Result<Key, KeyTrouble> = |_| Ok(Zeroizing::new([7; 32]));
    let first = open(&mail, key).ok().unwrap();
    let mode = |path: &Path| std::fs::metadata(path).unwrap().permissions().mode() & 0o777;
    assert_eq!(mode(&mail), 0o700);
    for name in [FILE, "mail.db-wal", "mail.db-shm", "mail.lock"] {
        assert_eq!(mode(&mail.join(name)), 0o600, "{name}");
    }
    assert_eq!(open(&mail, key).err(), Some(Shut::Elsewhere));
    drop(first);
    // The keyring has no key: what is there may not be written over.
    let none: fn(bool) -> Result<Key, KeyTrouble> = |kept| {
        assert!(kept);
        Err(KeyTrouble::Missing)
    };
    assert_eq!(open(&mail, none).err(), Some(Shut::Key));
    assert!(open(&mail, |_| Ok(Zeroizing::new([8; 32]))).err() == Some(Shut::Key));
    assert!(open(&mail, key).is_ok());
}

#[test]
fn a_problem_is_over_once_it_is_connected() {
    let mut state = State {
        connection: Connection::Connecting,
        first: false,
        kept: 0,
        why: None,
    };
    heard(&mut state, &Event::Problem(Problem::Net(Trouble::Network)));
    let status = |connection| Event::Status {
        connection,
        first_sync: None,
    };
    heard(&mut state, &status(Connection::Offline));
    assert_eq!(state.why, Some(Trouble::Network));
    heard(&mut state, &status(Connection::Connecting));
    assert_eq!(state.why, Some(Trouble::Network));
    heard(&mut state, &status(Connection::Connected));
    assert_eq!(state.why, None);
}
