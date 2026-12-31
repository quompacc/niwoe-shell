//! What the user changes, told to a server in memory.

use super::*;
use crate::store::Change;

const ALL: &str = "IMAP4rev1 IDLE ENABLE CONDSTORE MOVE UIDPLUS";

fn folders() -> Vec<Folder> {
    let msgs = |uids: &[u32]| uids.iter().map(|&uid| Msg::new(uid, true)).collect();
    vec![
        Folder::new("INBOX", "", 7, msgs(&[1, 2, 3])),
        Folder::new("Trash", " \\Trash", 9, msgs(&[4])),
        Folder::new("Belege", "", 11, Vec::new()),
    ]
}

impl Harness {
    fn change(&self, uid: u32, change: Change) {
        let id = self.message("INBOX", uid).id;
        assert!(self.db(|s| s.change(id, change)).unwrap());
        let _ = self.commands.try_send(Command::Push);
    }

    fn at_server(&self, folder: usize) -> Vec<(u32, String)> {
        let list = |s: &State| {
            let all = s.folders[folder].messages.iter();
            all.map(|m| (m.uid, m.flags.clone())).collect()
        };
        self.fake.get(list)
    }

    fn listed(&self, path: &str) -> usize {
        let scope = ListScope::Folder(self.folder(path));
        let rows = self.db(|s| s.list_messages(scope, None, 100)).unwrap();
        rows.len()
    }

    async fn settled(&self) {
        self.until("nothing waits", |h| {
            h.db(|s| s.next_task(h.account)).unwrap().is_none()
        })
        .await;
        self.idling().await;
    }
}

fn changing(log: &[String]) -> Vec<&str> {
    let verbs = [
        "UID STORE",
        "UID MOVE",
        "UID COPY",
        "UID EXPUNGE",
        "EXPUNGE",
    ];
    let is = |c: &&String| verbs.iter().any(|v| c.starts_with(v));
    log.iter().filter(is).map(String::as_str).collect()
}

#[tokio::test]
async fn flags_and_moves_reach_the_server_and_nothing_else_does() {
    let h = Harness::start(folders(), |s| s.capabilities = ALL.into());
    h.idling().await;
    h.change(1, Change::Seen(true));
    h.change(2, Change::Flagged(true));
    h.settled().await;
    let trash = h.folder("Trash");
    h.change(3, Change::Move(trash));
    // Gone from the list at once, whatever the server does.
    assert_eq!(h.listed("INBOX"), 2);
    h.settled().await;
    h.until("it is in the trash", |h| h.listed("Trash") == 2)
        .await;
    let inbox = [(1, "\\Seen".to_owned()), (2, "\\Flagged".to_owned())];
    assert_eq!(h.at_server(0), inbox);
    assert_eq!(h.at_server(1).len(), 2);
    assert_eq!(h.cached("INBOX"), [1, 2]);
    let log = h.stop().await;
    assert_eq!(
        changing(&log),
        [
            "UID STORE 1 +FLAGS.SILENT (\\Seen)",
            "UID STORE 2 +FLAGS.SILENT (\\Flagged)",
            "UID MOVE 3 \"Trash\"",
        ]
    );
    // Open for changes only for them: what follows reads again.
    let last = log
        .iter()
        .rfind(|c| c.contains("SELECT") || c.contains("EXAMINE"));
    assert!(last.unwrap().starts_with("EXAMINE"), "{last:?}");
}

#[tokio::test]
async fn without_move_a_mail_is_copied_first_and_only_it_is_removed() {
    // UIDPLUS removes it alone; without, EXPUNGE only when no other is
    // marked, else it stays marked and out of sight.
    for (can, other, ends, left) in [
        ("IMAP4rev1 IDLE UIDPLUS", true, "UID EXPUNGE 3", vec![1, 2]),
        ("IMAP4rev1 IDLE", false, "EXPUNGE", vec![1, 2]),
        (
            "IMAP4rev1 IDLE",
            true,
            "UID STORE 3 +FLAGS.SILENT (\\Deleted)",
            vec![1, 2, 3],
        ),
    ] {
        let h = Harness::start(folders(), |s| {
            s.capabilities = can.into();
            if other {
                s.folders[0].messages[0].flags = "\\Deleted".into();
            }
        });
        h.idling().await;
        let trash = h.folder("Trash");
        h.change(3, Change::Move(trash));
        h.settled().await;
        h.until("it is in the trash", |h| h.listed("Trash") == 2)
            .await;
        let there: Vec<u32> = h.at_server(0).iter().map(|m| m.0).collect();
        assert_eq!((there, h.listed("INBOX")), (left, 2), "{can}");
        let log = h.stop().await;
        let changing = changing(&log);
        assert_eq!(changing[0], "UID COPY 3 \"Trash\"");
        assert_eq!(*changing.last().unwrap(), ends);
    }
}

#[tokio::test]
async fn what_the_server_refuses_is_as_before() {
    let mut h = Harness::start(folders(), |s| {
        s.capabilities = ALL.into();
        s.refuse_changes = true;
    });
    h.idling().await;
    let trash = h.folder("Trash");
    h.change(1, Change::Seen(true));
    h.change(2, Change::Move(trash));
    h.settled().await;
    assert!(!h.message("INBOX", 1).message.flags.seen);
    assert_eq!(h.listed("INBOX"), 3);
    let mut undone = Vec::new();
    while let Ok(event) = h.events.try_recv() {
        if let Event::Undone(change) = event {
            undone.push(change);
        }
    }
    assert_eq!(undone, [Change::Seen(true), Change::Move(trash)]);
    h.stop().await;
}

#[tokio::test]
async fn a_break_in_the_middle_makes_no_second_copy() {
    let h = Harness::start(folders(), |s| {
        s.capabilities = "IMAP4rev1 IDLE UIDPLUS".into();
        s.drop_after = Some("UID STORE");
    });
    h.idling().await;
    let trash = h.folder("Trash");
    h.change(3, Change::Move(trash));
    h.settled().await;
    h.until("it is in the trash", |h| h.listed("Trash") == 2)
        .await;
    assert_eq!(h.at_server(1).len(), 2);
    assert_eq!(h.at_server(0).len(), 2);
    let log = h.stop().await;
    let copies = log.iter().filter(|c| c.starts_with("UID COPY")).count();
    assert_eq!(copies, 1);
}

#[tokio::test]
async fn a_folder_with_new_numbers_is_not_touched() {
    let h = Harness::start(folders(), |s| s.capabilities = ALL.into());
    h.idling().await;
    // The same number is another mail now.
    h.fake.with(|s| s.folders[0].uidvalidity = 8);
    h.change(2, Change::Erase);
    h.settled().await;
    h.until("it is read anew", |h| h.cached("INBOX") == [1, 2, 3])
        .await;
    assert_eq!(h.at_server(0).len(), 3);
    let log = h.stop().await;
    assert!(changing(&log).is_empty(), "{log:?}");
}

#[tokio::test]
async fn unread_ones_that_are_not_here_are_counted() {
    let mut all = folders();
    all[0].messages[0].recent = false;
    all[0].messages[1].recent = false;
    all[0].messages[1].flags = "\\Seen".into();
    let h = Harness::start(all, |s| s.capabilities = ALL.into());
    h.idling().await;
    let inbox = h.folder("INBOX");
    let unread = |h: &Harness| {
        let counts = h.db(|s| s.unread_counts(h.account)).unwrap();
        counts.iter().find(|c| c.0 == inbox).unwrap().1
    };
    assert_eq!((h.cached("INBOX"), unread(&h)), (vec![3], 2));
    h.change(3, Change::Seen(true));
    assert_eq!(unread(&h), 1);
    h.settled().await;
    let (reply, answer) = oneshot::channel();
    let older = Command::LoadOlder {
        folder_id: inbox,
        reply,
    };
    h.commands.send(older).await.unwrap();
    assert_eq!(answer.await.unwrap(), Ok(2));
    assert_eq!((h.cached("INBOX").len(), unread(&h)), (3, 1));
    h.stop().await;
}

#[tokio::test]
async fn only_mail_that_comes_later_is_told_as_new() {
    let mut h = Harness::start(folders(), |s| s.capabilities = ALL.into());
    h.idling().await;
    let inbox = h.folder("INBOX");
    let arrived = |h: &mut Harness| {
        let mut all = Vec::new();
        while let Ok(event) = h.events.try_recv() {
            if let Event::Arrived { folder, above } = event {
                all.push((folder, above));
            }
        }
        all
    };
    assert_eq!(arrived(&mut h), []);
    h.fake.with(|s| {
        let f = &mut s.folders[0];
        for uid in [4, 5] {
            let mut m = Msg::new(uid, true);
            m.modseq = 90;
            f.messages.push(m);
        }
        f.messages[4].flags = "\\Seen".into();
        (f.uidnext, f.modseq) = (6, 90);
    });
    h.fake.push(&["* 5 EXISTS"]);
    h.until("new mail", |h| h.cached("INBOX").len() == 5).await;
    h.idling().await;
    assert_eq!(arrived(&mut h), [(inbox, 3)]);
    // What was read elsewhere is none.
    let new = h.db(|s| s.arrived(inbox, 3)).unwrap();
    let new: Vec<u32> = new.iter().map(|m| m.message.uid).collect();
    assert_eq!(new, [4]);
    h.stop().await;
}
