use super::tests::{account, store};
use super::*;
use crate::letter::{Built, File, Letter};

fn letter(id: i64, account: u32) -> Letter {
    Letter {
        id,
        account,
        to: "max@example.org".into(),
        text: "Hallo".into(),
        answers: vec!["1@a.example".into(), "2@a.example".into()],
        ..Letter::default()
    }
}

fn built() -> Built {
    Built {
        raw: b"Subject: x\r\n\r\n".to_vec(),
        message_id: "<a@example.org>".into(),
        from: "erika@example.org".into(),
        to: vec!["max@example.org".into(), "b@example.org".into()],
    }
}

#[test]
fn what_was_written_is_there_again_with_its_files() {
    let (_dir, mut store) = store();
    let mut l = letter(5, 1);
    assert!(store.save_letter(&l).unwrap());
    let file = File {
        name: "a.pdf".into(),
        kind: "application/pdf".into(),
        data: vec![7; 300],
    };
    store.attach(5, &file).unwrap();
    store.attach(5, &file).unwrap();
    l.subject = "Neu".into();
    assert!(store.save_letter(&l).unwrap());
    let got = store.letter(5).unwrap().unwrap();
    assert_eq!((got.files.len(), got.files[0].size), (2, 300));
    store.detach(got.files[0].id).unwrap();
    assert_eq!(store.letter_files(5).unwrap()[0].data, file.data);
    l.files = store.attached(5).unwrap();
    assert_eq!(store.letter(5).unwrap(), Some(l));
    assert!(store.drop_letter(5).unwrap());
    assert!(store.letter_files(5).unwrap().is_empty());
}

#[test]
fn one_on_its_way_is_left_alone_and_never_goes_twice() {
    let (dir, mut store) = store();
    store.save_letter(&letter(5, 1)).unwrap();
    assert!(store.hand_over(5, &built()).unwrap());
    // Opened once more: it waits for the user again.
    store.hold_letter(5).unwrap();
    assert_eq!(store.next_letter(1).unwrap(), None);
    assert!(store.hand_over(5, &built()).unwrap());
    let next = store.next_letter(1).unwrap().unwrap();
    assert_eq!(next.mail, built());
    assert_eq!(store.next_letter(1).unwrap(), None);
    assert!(!store.save_letter(&letter(5, 1)).unwrap());
    assert!(!store.hand_over(5, &built()).unwrap());
    assert!(!store.drop_letter(5).unwrap());
    assert_eq!(store.letter(5).unwrap(), None);
    // Everything ends here: nobody knows whether it went out.
    drop(store);
    let mut store = Store::open(&dir.join("mail.db"), &[0x33; KEY_LEN]).unwrap();
    assert_eq!(store.letters().unwrap()[0].stage, Stage::Unsure);
    assert_eq!(store.next_letter(1).unwrap(), None);
    // The user goes on with it.
    assert!(store.letter(5).unwrap().is_some());
    assert!(store.save_letter(&letter(5, 1)).unwrap());
    assert_eq!(store.letters().unwrap()[0].stage, Stage::Written);
}

#[test]
fn what_was_not_sent_outlives_its_account() {
    let (_dir, mut store) = store();
    account(&mut store, 1);
    store.save_letter(&letter(5, 1)).unwrap();
    store.save_letter(&letter(6, 2)).unwrap();
    store.hand_over(6, &built()).unwrap();
    // No account at all: the file with them may be gone.
    store.keep_only(&[]).unwrap();
    assert_eq!(store.letters().unwrap().len(), 2);
    store.keep_only(&[1]).unwrap();
    let left = store.letters().unwrap();
    let is = |l: &LetterLine| (l.id, l.account, l.stage);
    assert_eq!(
        left.iter().map(is).collect::<Vec<_>>(),
        [(5, 1, Stage::Written), (6, 1, Stage::Written)]
    );
    // It does not go out from another address by itself.
    assert_eq!(store.next_letter(1).unwrap(), None);
}
