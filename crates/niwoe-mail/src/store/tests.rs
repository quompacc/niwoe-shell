//! The database: encrypted, in order, and what stays when.

use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::clean::Dmarc;
use crate::mime::BodyTexts;
use crate::net::{self, Role};
use niwoe_sys::scrap::Scrap;

const KEY: [u8; KEY_LEN] = [0x33; KEY_LEN];
const MARKER: &str = "klartext-marker-4711@example.org";

/// Every test has a folder of its own: they run at the same time.
pub(crate) fn store() -> (Scrap, Store) {
    static NEXT: AtomicU32 = AtomicU32::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    let dir = Scrap::new(&format!("mail-store-{n}"));
    std::fs::create_dir(&dir).unwrap();
    let store = Store::open(&dir.join("mail.db"), &KEY).unwrap();
    (dir, store)
}

/// The same database, opened once more.
pub(crate) fn again(dir: &Scrap) -> Store {
    Store::open(&dir.join("mail.db"), &KEY).unwrap()
}

fn texts(all: &str) -> BodyTexts {
    BodyTexts {
        snippet: all.into(),
        search: all.into(),
    }
}

fn folder(path: &str, role: Option<Role>) -> net::Folder {
    net::Folder {
        path: path.into(),
        name: path.into(),
        role,
    }
}

/// An account with an inbox and an archive: (account, inbox, archive).
pub(crate) fn account(store: &mut Store, id: u32) -> (u32, i64, i64) {
    let folders = [
        folder("INBOX", Some(Role::Inbox)),
        folder("Archive", Some(Role::Archive)),
    ];
    store.set_folders(id, &folders).unwrap();
    let there = store.folders(id).unwrap();
    (id, there[0].id, there[1].id)
}

#[test]
fn nothing_can_be_read_on_the_disk() {
    let (dir, mut store) = store();
    let (a, inbox, _) = account(&mut store, 1);
    let mut marked = message(1, 10);
    marked.subject = MARKER.into();
    store.save_messages(a, inbox, &[marked]).unwrap();
    let id = store.message_id_by_uid(inbox, 1).unwrap().unwrap();
    let raw = MARKER.repeat(500);
    store
        .save_body(id, raw.as_bytes(), &texts(MARKER), 1, 1 << 20)
        .unwrap();
    // While it is open, with the journal beside it, and afterwards.
    for open in [true, false] {
        let mut files = 0;
        for entry in std::fs::read_dir(&dir).unwrap() {
            let bytes = std::fs::read(entry.unwrap().path()).unwrap();
            for plain in [MARKER, "SQLite format 3", "CREATE TABLE"] {
                let plain = plain.as_bytes();
                assert!(!bytes.windows(plain.len()).any(|w| w == plain), "{open}");
            }
            files += 1;
        }
        assert!(files > 2 * usize::from(open), "{files}");
        if open {
            store = Store::open(&dir.join("mail.db"), &KEY).unwrap();
        }
    }
    assert_eq!(store.message(id).unwrap().unwrap().message.subject, MARKER);
}

#[test]
fn another_key_a_plain_file_and_a_newer_one_stay_shut() {
    let (dir, store) = store();
    drop(store);
    let path = dir.join("mail.db");
    let shut = |path: &Path, key| Store::open(path, key).err().unwrap();
    assert!(matches!(shut(&path, &[1; KEY_LEN]), Broken::WrongKey));

    let plain = dir.join("plain.db");
    let conn = Connection::open(&plain).unwrap();
    conn.execute_batch("CREATE TABLE t (x)").unwrap();
    drop(conn);
    assert!(matches!(shut(&plain, &KEY), Broken::WrongKey));

    let store = Store::open(&path, &KEY).unwrap();
    store.conn.pragma_update(None, "user_version", 99).unwrap();
    drop(store);
    assert!(matches!(shut(&path, &KEY), Broken::Newer));
}

#[test]
fn folders_keep_their_number_and_what_repeats_is_not_shown() {
    let (_dir, mut store) = store();
    let (a, inbox, _) = account(&mut store, 1);
    let folders = [
        folder("Neu", None),
        folder("INBOX", Some(Role::Inbox)),
        folder("Alle", Some(Role::All)),
    ];
    store.set_folders(a, &folders).unwrap();
    let there = store.folders(a).unwrap();
    let names: Vec<_> = there.iter().map(|f| f.name.as_str()).collect();
    assert_eq!(names, ["INBOX", "Neu"]);
    assert_eq!((there[0].id, there[0].role), (inbox, Some(Role::Inbox)));
    assert_eq!(store.folder(inbox).unwrap().as_ref(), Some(&there[0]));
}

pub(crate) fn message(uid: u32, date: i64) -> NewMessage {
    NewMessage {
        uid,
        message_id: Some(format!("<{uid}@example.org>")),
        in_reply_to: None,
        references: None,
        from_name: "Anna".to_owned(),
        from_address: "anna@example.org".to_owned(),
        reply_to: String::new(),
        recipients: "\tlea@example.org".to_owned(),
        subject: format!("Nachricht {uid}"),
        date,
        size: 1000,
        flags: MessageFlags::default(),
        has_attachment: false,
        has_invitation: false,
        sender_warnings: 0,
        dmarc: Dmarc::Pass,
    }
}

fn uids(rows: &[MessageRow]) -> Vec<u32> {
    rows.iter().map(|r| r.message.uid).collect()
}

#[test]
fn pages_follow_date_then_id() {
    let (_dir, mut store) = store();
    let (account_id, inbox, _) = account(&mut store, 1);
    // Two messages share a date; the order must still be total.
    let batch: Vec<NewMessage> = [(1, 100), (2, 300), (3, 200), (4, 200), (5, 50)]
        .into_iter()
        .map(|(uid, date)| message(uid, date))
        .collect();
    assert_eq!(store.save_messages(account_id, inbox, &batch).unwrap(), 5);
    // Saving again only updates.
    assert_eq!(store.save_messages(account_id, inbox, &batch).unwrap(), 0);

    let first = store
        .list_messages(ListScope::Folder(inbox), None, 2)
        .unwrap();
    assert_eq!(uids(&first), [2, 4]);
    let last = first.last().unwrap();
    let cursor = (last.message.date, last.id);
    let second = store
        .list_messages(ListScope::Folder(inbox), Some(cursor), 2)
        .unwrap();
    assert_eq!(uids(&second), [3, 1]);
    let last = second.last().unwrap();
    let third = store
        .list_messages(
            ListScope::Folder(inbox),
            Some((last.message.date, last.id)),
            2,
        )
        .unwrap();
    assert_eq!(uids(&third), [5]);
    assert_eq!(third[0].message, batch[4]);
}

#[test]
fn unified_lists_only_inboxes_of_all_accounts() {
    let (_dir, mut store) = store();
    let (a, a_inbox, a_archive) = account(&mut store, 1);
    let (b, b_inbox, _) = account(&mut store, 2);
    store
        .save_messages(a, a_inbox, &[message(1, 10), message(2, 30)])
        .unwrap();
    store
        .save_messages(a, a_archive, &[message(1, 40)])
        .unwrap();
    store.save_messages(b, b_inbox, &[message(7, 20)]).unwrap();
    let rows = store.list_messages(ListScope::Unified, None, 10).unwrap();
    assert_eq!(
        rows.iter()
            .map(|r| (r.account, r.message.uid))
            .collect::<Vec<_>>(),
        [(a, 2), (b, 7), (a, 1)]
    );
    // The planner uses the partial index for the unified list.
    let plan: String = store
        .conn
        .query_row(
            "EXPLAIN QUERY PLAN SELECT id FROM message m
             WHERE m.inbox = 1 AND (m.date, m.id) < (1, 1) ORDER BY m.date DESC, m.id DESC",
            [],
            |row| row.get(3),
        )
        .unwrap();
    assert!(plan.contains("message_unified_date"), "{plan}");

    // Losing the inbox role takes the folder out of the unified list.
    let archive = folder("Archive", Some(Role::Archive));
    store
        .set_folders(a, &[folder("INBOX", None), archive])
        .unwrap();
    let rows = store.list_messages(ListScope::Unified, None, 10).unwrap();
    assert_eq!(uids(&rows), [7]);
}

#[test]
fn flags_deletes_and_reset() {
    let (_dir, mut store) = store();
    let (a, inbox, _) = account(&mut store, 1);
    store
        .save_messages(a, inbox, &[message(1, 10), message(2, 20), message(3, 30)])
        .unwrap();
    let seen = MessageFlags {
        seen: true,
        ..MessageFlags::default()
    };
    assert_eq!(
        store
            .set_flags(inbox, &[(1, seen), (2, MessageFlags::default())])
            .unwrap(),
        1
    );
    assert_eq!(store.unread_counts(a).unwrap()[0], (inbox, 2));
    assert_eq!(store.delete_messages(inbox, &[2, 99]).unwrap(), 1);
    assert_eq!(store.cached_uids(inbox, 0).unwrap(), [1, 3]);
    assert_eq!(store.cached_uids(inbox, 2).unwrap(), [3]);

    let state = FolderSync {
        uidvalidity: Some(7),
        highest_uid: 3,
        lowest_uid: Some(1),
        highest_modseq: Some(1 << 40),
        uidnext: Some(4),
        exists: Some(2),
        unseen: Some(1),
        complete: true,
        unread_older: 4,
    };
    store.set_folder_sync(inbox, &state).unwrap();
    assert_eq!(store.folder_sync(inbox).unwrap(), Some(state));
    store.reset_folder(inbox, 8).unwrap();
    assert!(store.cached_uids(inbox, 0).unwrap().is_empty());
    assert_eq!(
        store.folder_sync(inbox).unwrap(),
        Some(FolderSync {
            uidvalidity: Some(8),
            ..FolderSync::default()
        })
    );
    assert_eq!(store.folder_sync(9999).unwrap(), None);
}

#[test]
fn bodies_are_evicted_least_recently_used_first() {
    let (_dir, mut store) = store();
    let (a, inbox, _) = account(&mut store, 1);
    store
        .save_messages(a, inbox, &[message(1, 10), message(2, 20), message(3, 30)])
        .unwrap();
    let id = |store: &Store, uid| store.message_id_by_uid(inbox, uid).unwrap().unwrap();
    let (m1, m2, m3) = (id(&store, 1), id(&store, 2), id(&store, 3));
    let budget = 250;
    assert!(store
        .save_body(m1, &[1; 100], &texts("eins"), 1, budget)
        .unwrap());
    assert!(store
        .save_body(m2, &[2; 100], &texts("zwei"), 2, budget)
        .unwrap());
    // Opening the first makes it the most recently used.
    assert_eq!(store.body(m1, 3).unwrap(), Some(vec![1; 100]));
    assert!(store
        .save_body(m3, &[3; 100], &texts("drei"), 4, budget)
        .unwrap());
    assert!(store.body(m2, 5).unwrap().is_none());
    assert!(store.body(m1, 5).unwrap().is_some());
    assert!(store.body(m3, 5).unwrap().is_some());
    assert_eq!(store.body_bytes().unwrap(), 200);
    // The headers and the snippet stay.
    let row = store.message(m2).unwrap().unwrap();
    assert_eq!(row.snippet, "zwei");
    assert!(!row.has_body);
    assert!(store.message(m1).unwrap().unwrap().has_body);
    assert!(!store
        .save_body(9999, &[0; 10], &texts(""), 6, budget)
        .unwrap());
}

#[test]
fn prefetch_takes_small_recent_messages_without_body() {
    let (_dir, mut store) = store();
    let (a, inbox, _) = account(&mut store, 1);
    let mut big = message(3, 30);
    big.size = 5_000_000;
    store
        .save_messages(
            a,
            inbox,
            &[message(1, 10), message(2, 20), big, message(4, 40)],
        )
        .unwrap();
    let m4 = store.message_id_by_uid(inbox, 4).unwrap().unwrap();
    store.save_body(m4, b"x", &texts(""), 1, 1 << 20).unwrap();
    let picked: Vec<u32> = store
        .prefetch_candidates(inbox, 3, 1 << 20)
        .unwrap()
        .iter()
        .map(|c| c.uid)
        .collect();
    // Newest three are 4, 3, 2: 4 is cached, 3 is too big.
    assert_eq!(picked, [2]);
}

#[test]
fn removing_an_account_removes_messages_and_bodies() {
    let (_dir, mut store) = store();
    let (a, a_inbox, _) = account(&mut store, 1);
    let (b, b_inbox, _) = account(&mut store, 2);
    store.save_messages(a, a_inbox, &[message(1, 10)]).unwrap();
    store.save_messages(b, b_inbox, &[message(1, 10)]).unwrap();
    let ma = store.message_id_by_uid(a_inbox, 1).unwrap().unwrap();
    let mb = store.message_id_by_uid(b_inbox, 1).unwrap().unwrap();
    store.save_body(ma, b"a", &texts(""), 1, 1000).unwrap();
    store.save_body(mb, b"b", &texts(""), 1, 1000).unwrap();
    store.keep_only(&[b]).unwrap();
    assert!(store.message(ma).unwrap().is_none());
    assert_eq!(store.body_bytes().unwrap(), 1);
    assert!(store.message(mb).unwrap().is_some());
    // A folder that disappears from the server takes its messages along.
    store.set_folders(b, &[]).unwrap();
    assert!(store.message(mb).unwrap().is_none());
    assert_eq!(store.body_bytes().unwrap(), 0);
}

#[test]
fn folders_come_in_a_good_order_and_know_their_place() {
    use crate::desk::shelves;
    let (_dir, mut store) = store();
    let named = |path: &str, role| net::Folder {
        name: path.replace('.', "\u{1f}"),
        ..folder(path, role)
    };
    let folders = [
        named("INBOX.Verein.2026", None),
        named("INBOX.Papierkorb", Some(Role::Trash)),
        named("INBOX.Verein", None),
        named("INBOX", Some(Role::Inbox)),
        named("INBOX.Belege", None),
    ];
    store.set_folders(1, &folders).unwrap();
    let inbox = store.folders(1).unwrap()[0].id;
    store.save_messages(1, inbox, &[message(1, 10)]).unwrap();
    let got = shelves(&store, 1).unwrap();
    let got: Vec<_> = got.iter().map(|s| (&*s.name, s.depth)).collect();
    let expected = [
        ("INBOX", 0),
        ("Papierkorb", 0),
        ("Belege", 0),
        ("Verein", 0),
        ("2026", 1),
    ];
    assert_eq!(got, expected);
}
