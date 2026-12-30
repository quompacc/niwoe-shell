//! Looking for mail at the server.

use super::*;

impl Harness {
    async fn look(&self, folders: &[&str], words: &[&str]) -> Result<Found, FetchError> {
        let (reply, answer) = oneshot::channel();
        let ask = Command::Search {
            folders: folders.iter().map(|f| self.folder(f)).collect(),
            words: words.iter().map(|w| (*w).to_owned()).collect(),
            reply,
        };
        self.commands.send(ask).await.unwrap();
        answer.await.unwrap()
    }
}

fn said(uid: u32, recent: bool, text: &str) -> Msg {
    let mut msg = Msg::new(uid, recent);
    msg.raw = Some(format!("{}{text}\r\n", msg.raw()));
    msg
}

#[tokio::test]
async fn old_mail_is_found_and_the_lists_stay_as_they_are() {
    let mut all = mailbox();
    all[0].messages[0] = said(1, false, "Die Fähre geht um acht");
    all[0].messages[1] = said(2, false, "Die Fähre geht um \"neun\" {3}");
    all[1].messages[0] = said(1, true, "Keine Fähre");
    let h = Harness::start(all, |_| ());
    h.idling().await;
    assert_eq!(h.cached("INBOX"), [3, 4, 5]);

    let both = ["INBOX", "Archive"];
    let found = h.look(&both, &["Fähre", "geht"]).await.unwrap();
    let subjects: Vec<_> = found
        .ids
        .iter()
        .map(|id| h.db(|s| s.message(*id)).unwrap().unwrap().message.subject)
        .collect();
    assert_eq!(subjects, ["Nachricht 2", "Nachricht 1"]);
    assert!(!found.partly);
    // What a word holds is no command.
    let odd = h.look(&both, &["\"neun\"", "{3}"]).await.unwrap();
    assert_eq!(odd.ids, found.ids[..1]);
    assert_eq!(h.look(&["Archive"], &["fähre"]).await.unwrap().ids.len(), 1);
    assert_eq!(h.look(&both, &["nirgends"]).await, Ok(Found::default()));

    // No list has them, and going on gets them there as ever.
    assert_eq!(h.cached("INBOX"), [3, 4, 5]);
    let (reply, answer) = oneshot::channel();
    let folder_id = h.folder("INBOX");
    let older = Command::LoadOlder { folder_id, reply };
    h.commands.send(older).await.unwrap();
    assert_eq!(answer.await.unwrap(), Ok(2));
    assert_eq!(h.cached("INBOX"), [1, 2, 3, 4, 5]);

    let log = h.stop().await;
    assert_read_only(&log);
    let words = |c: &&String| c.contains(" TEXT ");
    let first = log.iter().find(words).unwrap();
    assert_eq!(first, "UID SEARCH CHARSET UTF-8 TEXT {6}");
    assert!(log.iter().any(|c| c == "UID SEARCH TEXT {6}"), "{log:?}");
}

#[tokio::test]
async fn a_no_is_said_and_what_nobody_waits_for_is_not_looked_for() {
    let h = Harness::start(mailbox(), |s| s.refuse_words = true);
    h.idling().await;
    let refused = h.look(&["INBOX"], &["hallo"]).await.unwrap();
    assert_eq!((refused.ids.len(), refused.partly), (0, true));
    let (reply, answer) = oneshot::channel();
    drop(answer);
    let ask = Command::Search {
        folders: vec![h.folder("INBOX")],
        words: vec!["egal".into()],
        reply,
    };
    h.commands.send(ask).await.unwrap();
    let log = h.stop().await;
    let looked = log.iter().filter(|c| c.contains(" TEXT ")).count();
    assert_eq!(looked, 1, "{log:?}");
}
