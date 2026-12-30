//! Fetching from a server in memory: no network, no encryption.

mod changes;
mod fake;
mod find;
mod letters;

use std::sync::atomic::{AtomicU32, Ordering};

use tokio::task::JoinHandle;

use super::entry::{address_lines, warning_bits};
use super::time::{imap_date, parse_internal_date, uid_set};
use super::*;
use crate::clean::Dmarc;
use crate::net::test_server::PASSWORD;
use crate::server::Security;
use crate::store::{ListScope, MessageRow, KEY_LEN};
use fake::{Fake, FakeConnector, Folder, Msg, State, FULL, MIXED, USER};
use niwoe_sys::scrap::Scrap;

const ACCOUNT: u32 = 3;

struct Harness {
    _dir: Scrap,
    store: Arc<Mutex<Store>>,
    fake: Arc<Fake>,
    commands: mpsc::Sender<Command>,
    events: mpsc::UnboundedReceiver<Event>,
    task: JoinHandle<()>,
    account: u32,
}

impl Harness {
    fn start(folders: Vec<Folder>, configure: impl FnOnce(&mut State)) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let dir = Scrap::new(&format!("mail-sync-{n}"));
        std::fs::create_dir(&dir).unwrap();
        let store = Store::open(&dir.join("mail.db"), &[0x42; KEY_LEN]).unwrap();
        let store = Arc::new(Mutex::new(store));
        let fake = Arc::new(Fake::default());
        fake.with(|s| {
            s.folders = folders;
            s.capabilities = FULL.to_owned();
            configure(s);
        });
        let (commands, events, task) = Self::spawn(&store, &fake, ACCOUNT);
        Self {
            _dir: dir,
            store,
            fake,
            commands,
            events,
            task,
            account: ACCOUNT,
        }
    }

    /// Starts an engine for the account.
    fn spawn(
        store: &Arc<Mutex<Store>>,
        fake: &Arc<Fake>,
        account: u32,
    ) -> (
        mpsc::Sender<Command>,
        mpsc::UnboundedReceiver<Event>,
        JoinHandle<()>,
    ) {
        let (event_tx, events) = mpsc::unbounded_channel();
        let sink: EventSink = Arc::new(move |event| {
            let _ = event_tx.send(event);
        });
        let (commands, receiver) = mpsc::channel(8);
        let mut engine = Engine::new(
            account,
            Login {
                server: Server {
                    host: "127.0.0.1".into(),
                    port: 1,
                    security: Security::Tls,
                    user: USER.into(),
                },
                password: Arc::new(|| Some(Zeroizing::new(PASSWORD.into()))),
                outgoing: "smtp.example.org".into(),
                send: letters::way(fake),
            },
            store.clone(),
            sink,
            receiver,
        );
        engine.backoff_base = Duration::from_millis(10);
        engine.verdicts = &["mx.example.org"];
        let connector = FakeConnector(fake.clone());
        let task = tokio::spawn(async move { engine.run(&connector).await });
        (commands, events, task)
    }

    fn db<T>(&self, f: impl FnOnce(&mut Store) -> T) -> T {
        f(&mut self.store.lock().unwrap())
    }

    fn folder(&self, path: &str) -> i64 {
        self.db(|s| s.folders(self.account))
            .unwrap()
            .into_iter()
            .find(|f| f.path == path)
            .unwrap()
            .id
    }

    fn cached(&self, path: &str) -> Vec<u32> {
        let folder = self.folder(path);
        self.db(|s| s.cached_uids(folder, 0)).unwrap()
    }

    fn message(&self, path: &str, uid: u32) -> MessageRow {
        let folder = self.folder(path);
        let id = self
            .db(|s| s.message_id_by_uid(folder, uid))
            .unwrap()
            .unwrap();
        self.db(|s| s.message(id)).unwrap().unwrap()
    }

    async fn until(&self, what: &str, check: impl Fn(&Self) -> bool) {
        for _ in 0..500 {
            if self
                .db(|s| s.folders(self.account))
                .is_ok_and(|f| !f.is_empty())
                && check(self)
            {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("timed out waiting for: {what}");
    }

    async fn idling(&self) {
        self.until("IDLE", |h| h.fake.get(|s| s.idling)).await;
    }

    async fn stop(self) -> Vec<String> {
        drop(self.commands);
        tokio::time::timeout(Duration::from_secs(5), self.task)
            .await
            .unwrap()
            .unwrap();
        self.fake.get(|s| s.log.clone())
    }
}

/// Nothing in the log could have changed a mailbox, and every body fetch
/// was a PEEK.
fn assert_read_only(log: &[String]) {
    for command in log {
        let upper = command.to_ascii_uppercase();
        for forbidden in [
            "SELECT", "STORE", "COPY", "MOVE", "EXPUNGE", "APPEND", "DELETE", "CREATE", "RENAME",
        ] {
            assert!(
                !upper.starts_with(forbidden) && !upper.starts_with(&format!("UID {forbidden}")),
                "{command}"
            );
        }
        assert!(!upper.contains("BODY["), "{command}");
        assert!(
            !upper.contains("RFC822)") && !upper.contains("RFC822 "),
            "{command}"
        );
    }
}

fn mailbox() -> Vec<Folder> {
    let mut with_attachment = Msg::new(5, true);
    with_attachment.structure = MIXED;
    vec![
        Folder::new(
            "INBOX",
            "",
            7,
            vec![
                Msg::new(1, false),
                Msg::new(2, false),
                Msg::new(3, true),
                Msg::new(4, true),
                with_attachment,
            ],
        ),
        Folder::new(
            "Archive",
            " \\Archive",
            9,
            vec![Msg::new(1, true), Msg::new(2, true)],
        ),
    ]
}

#[tokio::test]
async fn sync_follows_the_server_and_changes_nothing() {
    let h = Harness::start(mailbox(), |_| {});

    // Initial window: only the recent inbox messages, all of the archive,
    // and the bodies of the inbox prefetched.
    h.until("initial sync", |h| {
        h.cached("INBOX") == [3, 4, 5]
            && h.cached("Archive") == [1, 2]
            && (3..=5).all(|uid| h.message("INBOX", uid).has_body)
    })
    .await;
    h.idling().await;
    let inbox = h.folder("INBOX");
    let state = h.db(|s| s.folder_sync(inbox)).unwrap().unwrap();
    assert_eq!(
        (state.lowest_uid, state.highest_uid, state.complete),
        (Some(3), 5, false)
    );
    assert_eq!(state.highest_modseq, Some(10));
    let archive = h.folder("Archive");
    assert!(h.db(|s| s.folder_sync(archive)).unwrap().unwrap().complete);
    let five = h.message("INBOX", 5);
    assert!(five.message.has_attachment);
    assert!(!h.message("INBOX", 4).message.has_attachment);
    assert_eq!(five.message.subject, "Nachricht 5");
    assert_eq!(five.message.from_address, "anna@example.org");
    assert_eq!(five.message.dmarc, Dmarc::Pass);
    assert_eq!(five.snippet, "Hallo Nummer 5.");
    assert!(!h.message("Archive", 1).has_body);
    let list = h
        .db(|s| s.list_messages(ListScope::Unified, None, 10))
        .unwrap();
    assert_eq!(
        list.iter().map(|r| r.message.uid).collect::<Vec<_>>(),
        [5, 4, 3]
    );

    // New mail announced in the IDLE.
    h.fake.with(|s| {
        let f = &mut s.folders[0];
        let mut m = Msg::new(6, true);
        m.modseq = 11;
        f.messages.push(m);
        f.uidnext = 7;
        f.modseq = 11;
    });
    h.fake.push(&["* 6 EXISTS"]);
    h.until("new mail", |h| h.cached("INBOX") == [3, 4, 5, 6])
        .await;
    h.idling().await;

    // A flag change.
    h.fake.with(|s| {
        let f = &mut s.folders[0];
        f.messages[2].flags = "\\Seen".to_owned();
        f.messages[2].modseq = 12;
        f.modseq = 12;
    });
    h.fake.push(&["* 3 FETCH (FLAGS (\\Seen))"]);
    h.until("flag change", |h| h.message("INBOX", 3).message.flags.seen)
        .await;
    h.idling().await;

    // An expunge.
    h.fake.with(|s| {
        let f = &mut s.folders[0];
        f.messages.retain(|m| m.uid != 4);
        f.modseq = 13;
    });
    h.fake.push(&["* 4 EXPUNGE"]);
    h.until("expunge", |h| h.cached("INBOX") == [3, 5, 6]).await;
    h.idling().await;

    // A command interrupts the IDLE: older messages.
    let (reply, answer) = oneshot::channel();
    h.commands
        .send(Command::LoadOlder {
            folder_id: inbox,
            reply,
        })
        .await
        .unwrap();
    assert_eq!(answer.await.unwrap(), Ok(2));
    assert_eq!(h.cached("INBOX"), [1, 2, 3, 5, 6]);
    assert!(h.db(|s| s.folder_sync(inbox)).unwrap().unwrap().complete);
    let log = h.fake.get(|s| s.log.clone());
    let done = log.iter().position(|c| c == "DONE").unwrap();
    assert!(
        log[done..].iter().any(|c| c == "UID SEARCH UID 1:2"),
        "{log:?}"
    );

    // A body from another folder, then the same again from the cache.
    h.idling().await;
    let id = h.message("Archive", 2).id;
    for _ in 0..2 {
        let (reply, answer) = oneshot::channel();
        h.commands
            .send(Command::FetchBody {
                message_id: id,
                reply,
            })
            .await
            .unwrap();
        assert_eq!(answer.await.unwrap(), Ok(()));
    }
    assert!(h.message("Archive", 2).has_body);
    let raw = h.db(|s| s.body(id, 0)).unwrap().unwrap();
    assert!(raw.ends_with(b"Hallo Nummer 2.\r\n"));
    let examines = h.fake.get(|s| {
        s.log
            .iter()
            .filter(|c| c.as_str() == "EXAMINE \"Archive\"")
            .count()
    });
    // A message nobody has.
    let (reply, answer) = oneshot::channel();
    h.commands
        .send(Command::FetchBody {
            message_id: 9999,
            reply,
        })
        .await
        .unwrap();
    assert_eq!(answer.await.unwrap(), Err(FetchError::NotFound));
    // The cached body needed no second EXAMINE.
    assert_eq!(
        h.fake.get(|s| s
            .log
            .iter()
            .filter(|c| c.as_str() == "EXAMINE \"Archive\"")
            .count()),
        examines
    );

    // The server renumbers the inbox.
    h.idling().await;
    h.fake.with(|s| {
        let f = &mut s.folders[0];
        f.uidvalidity = 8;
        f.messages = vec![Msg::new(10, true), Msg::new(11, true)];
        f.uidnext = 12;
        f.modseq = 20;
    });
    h.fake.push(&["* 2 EXISTS"]);
    h.until("UIDVALIDITY change", |h| h.cached("INBOX") == [10, 11])
        .await;
    let state = h.db(|s| s.folder_sync(inbox)).unwrap().unwrap();
    assert_eq!(state.uidvalidity, Some(8));

    let log = h.stop().await;
    assert_read_only(&log);
    assert!(log.iter().all(|c| !c.contains(PASSWORD)));
    assert_eq!(log.last().map(String::as_str), Some("LOGOUT"));
}

#[tokio::test]
async fn a_dropped_connection_resumes_where_it_stopped() {
    let messages: Vec<Msg> = (1..=250).map(|uid| Msg::new(uid, true)).collect();
    // The connection breaks in the middle of the second batch.
    let h = Harness::start(vec![Folder::new("INBOX", "", 1, messages)], |s| {
        s.drop_after_fetches = Some(150);
    });
    h.until("all headers", |h| h.cached("INBOX").len() == 250)
        .await;
    h.idling().await;
    assert_eq!(h.fake.get(|s| s.connects), 2);
    let mut problems = Vec::new();
    let mut events = h.events;
    while let Ok(event) = events.try_recv() {
        if let Event::Problem(p) = event {
            problems.push(p);
        }
    }
    assert_eq!(problems, [Problem::Net(Trouble::Network)]);
    let log = h.fake.get(|s| s.log.clone());
    let header_fetches = log.iter().filter(|c| c.contains("HEADER.FIELDS")).count();
    // 100 + (broken) on the first connection, 100 + 50 on the second: the
    // first batch was not fetched again.
    assert_eq!(header_fetches, 4, "{log:?}");
    drop(h.commands);
    tokio::time::timeout(Duration::from_secs(5), h.task)
        .await
        .unwrap()
        .unwrap();
}

#[tokio::test]
async fn a_rejected_login_waits_for_the_user() {
    let mut h = Harness::start(mailbox(), |s| s.reject_login = true);
    loop {
        let event = tokio::time::timeout(Duration::from_secs(5), h.events.recv())
            .await
            .unwrap()
            .unwrap();
        if event
            == (Event::Status {
                connection: Connection::Rejected,
                first_sync: None,
            })
        {
            break;
        }
    }
    // No retries on its own; requests are answered right away.
    let (reply, answer) = oneshot::channel();
    h.commands
        .send(Command::FetchBody {
            message_id: 1,
            reply,
        })
        .await
        .unwrap();
    assert_eq!(answer.await.unwrap(), Err(FetchError::Offline));
    tokio::time::sleep(Duration::from_millis(100)).await;
    assert_eq!(h.fake.get(|s| s.connects), 1);

    h.fake.with(|s| s.reject_login = false);
    h.commands.send(Command::Retry).await.unwrap();
    h.idling().await;
    assert_eq!(h.fake.get(|s| s.connects), 2);
    let log = h.stop().await;
    assert_read_only(&log);
}

/// Only the allowed write commands, each inside a folder opened with
/// SELECT for it, and that folder left (UNSELECT, EXAMINE, SELECT or a
/// new connection) before the sync goes on.

#[test]
fn uid_sets_are_compact() {
    assert_eq!(uid_set(&[9, 3, 4, 5, 7, 12, 13, 4]), "3:5,7,9,12:13");
    assert_eq!(uid_set(&[1]), "1");
    assert_eq!(uid_set(&[]), "");
}

#[test]
fn search_dates_are_imap_dates() {
    assert_eq!(imap_date(0), "1-Jan-1970");
    // 2026-12-12 11:00 UTC.
    assert_eq!(imap_date(1_797_073_200), "12-Dec-2026");
    assert_eq!(imap_date(951_782_400), "29-Feb-2000");
}

#[test]
fn backoff_grows_to_five_minutes() {
    let first = backoff(BACKOFF_BASE, 1);
    assert!(first >= Duration::from_millis(3750) && first <= Duration::from_millis(6250));
    let late = backoff(BACKOFF_BASE, 30);
    assert!(late >= Duration::from_secs(225) && late <= Duration::from_secs(375));
}

#[test]
fn warnings_and_addresses_round_trip() {
    use crate::clean::SenderWarning::*;
    let warnings = [Ambiguous, LookalikeDomain];
    assert_eq!(warnings_from_bits(warning_bits(&warnings)), warnings);
    assert_eq!(warning_bits(&[]), 0);
    let lines = address_lines(&[
        (Some("Lea\tL.".to_owned()), "lea@example.org".to_owned()),
        (None, "max@example.org".to_owned()),
    ]);
    let parsed = parse_address_lines(&lines);
    assert_eq!(parsed.len(), 2);
    assert_eq!(parsed[1], (String::new(), "max@example.org".to_owned()));
    assert!(!parsed[0].0.contains('\t'));
}

#[test]
fn internal_dates_are_parsed() {
    assert_eq!(
        parse_internal_date("12-Dec-2026 11:00:00 +0000"),
        Some(1_797_073_200)
    );
    assert_eq!(
        parse_internal_date(" 2-Dec-2026 09:41:07 +0100"),
        Some(1_796_200_867)
    );
    assert_eq!(
        parse_internal_date("12-Dec-2026 12:00:00 +0100"),
        Some(1_797_073_200)
    );
    assert_eq!(parse_internal_date("12-Foo-2026 12:00:00 +0100"), None);
    assert_eq!(parse_internal_date("garbage"), None);
}
