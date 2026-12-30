//! Letters go out once, and their copy is there once.

use super::*;
use crate::letter::{Built, Letter};
use crate::net::{Refusal, Went};
use crate::store::Stage;
use crate::sync::Way;

/// Sending in the tests: what comes is noted, the answer is set.
pub(super) fn way(fake: &Arc<Fake>) -> Way {
    let fake = fake.clone();
    Arc::new(move |password, mail| {
        assert_eq!(*password, PASSWORD);
        let mut went = Went::Out;
        fake.with(|s| {
            s.sent.push(mail);
            went = s.went.unwrap_or(Went::Out);
        });
        Box::pin(async move { went })
    })
}

fn built(id: i64) -> Built {
    Built {
        raw: format!("Message-ID: <{id}@example.org>\r\nSubject: Brief\r\n\r\nHallo\r\n").into(),
        message_id: format!("<{id}@example.org>"),
        from: USER.into(),
        to: vec!["max@example.net".into(), "blind@example.net".into()],
    }
}

fn folders() -> Vec<Folder> {
    vec![
        Folder::new("INBOX", "", 7, vec![Msg::new(1, true)]),
        Folder::new("Gesendet", " \\Sent", 9, vec![Msg::new(4, true)]),
    ]
}

impl Harness {
    fn letter(&self, id: i64, account: u32) {
        let letter = Letter {
            id,
            account,
            to: "max@example.net".into(),
            ..Letter::default()
        };
        self.db(|s| {
            assert!(s.save_letter(&letter).unwrap());
            assert!(s.hand_over(id, &built(id)).unwrap());
        });
        let _ = self.commands.try_send(Command::Push);
    }

    fn stages(&self) -> Vec<(i64, Stage, String)> {
        let all = self.db(|s| s.letters()).unwrap();
        all.into_iter().map(|l| (l.id, l.stage, l.why)).collect()
    }

    fn sent(&self) -> usize {
        self.fake.get(|s| s.sent.len())
    }

    fn copies(&self) -> usize {
        self.fake.get(|s| s.folders[1].messages.len()) - 1
    }

    async fn nothing_left(&self) {
        self.until("no letter is left", |h| {
            h.stages().is_empty() && h.db(|s| s.next_copy(ACCOUNT)).unwrap().is_none()
        })
        .await;
    }
}

#[tokio::test]
async fn a_letter_goes_out_and_its_copy_to_the_sent_mail() {
    let h = Harness::start(folders(), |_| {});
    h.idling().await;
    h.letter(1001, ACCOUNT);
    h.letter(1002, ACCOUNT);
    // One of another account is not its business.
    h.letter(1003, ACCOUNT + 1);
    h.until("both copies are listed", |h| {
        h.cached("Gesendet").len() == 3
    })
    .await;
    h.until("only the other is left", |h| h.stages().len() == 1)
        .await;
    assert_eq!(h.fake.get(|s| s.sent.clone()), [built(1001), built(1002)]);
    let there = h.fake.get(|s| s.folders[1].messages[1].raw());
    assert_eq!(there.as_bytes(), built(1001).raw);
    let log = h.stop().await;
    let copies: Vec<_> = log.iter().filter(|c| c.starts_with("APPEND")).collect();
    assert_eq!(copies.len(), 2);
    assert!(copies[0].starts_with("APPEND \"Gesendet\" (\\Seen) {"));
    assert!(!log.iter().any(|c| c.starts_with("SELECT")));
}

#[tokio::test]
async fn a_break_makes_no_second_copy_and_no_second_letter() {
    let h = Harness::start(folders(), |s| s.drop_after = Some("APPEND"));
    h.idling().await;
    h.letter(1001, ACCOUNT);
    h.nothing_left().await;
    assert_eq!((h.sent(), h.copies()), (1, 1));
    h.stop().await;
}

#[tokio::test]
async fn one_the_provider_keeps_itself_is_not_put_there_again() {
    let h = Harness::start(folders(), |s| {
        let mut kept = Msg::new(5, true);
        kept.raw = Some(String::from_utf8(built(1001).raw).unwrap());
        s.folders[1].messages.push(kept);
    });
    h.idling().await;
    h.letter(1001, ACCOUNT);
    h.nothing_left().await;
    assert_eq!((h.sent(), h.copies()), (1, 1));
    let log = h.stop().await;
    assert!(!log.iter().any(|c| c.starts_with("APPEND")));
}

#[tokio::test]
async fn what_did_not_go_out_or_nobody_knows_waits_for_the_user() {
    let not = Refusal::Receiver;
    for (went, stage, why) in [
        (Went::Not(not), Stage::Failed, "receiver"),
        (Went::Unsure, Stage::Unsure, ""),
    ] {
        let h = Harness::start(folders(), |s| s.went = Some(went));
        h.idling().await;
        h.letter(1001, ACCOUNT);
        h.until("it is told", |h| h.stages() == [(1001, stage, why.into())])
            .await;
        // Whatever else happens, it is not sent by itself.
        let _ = h.commands.try_send(Command::Push);
        tokio::time::sleep(Duration::from_millis(100)).await;
        assert_eq!((h.sent(), h.copies()), (1, 0));
        // The user wants it once more.
        h.fake.with(|s| s.went = None);
        assert!(h.db(|s| s.letter(1001)).unwrap().is_some());
        h.letter(1001, ACCOUNT);
        h.nothing_left().await;
        assert_eq!((h.sent(), h.copies()), (2, 1));
        h.stop().await;
    }
}

#[tokio::test]
async fn a_copy_the_server_refuses_is_given_up() {
    let h = Harness::start(folders(), |s| s.refuse_changes = true);
    h.idling().await;
    h.letter(1001, ACCOUNT);
    h.nothing_left().await;
    assert_eq!((h.sent(), h.copies()), (1, 0));
    h.stop().await;
}
