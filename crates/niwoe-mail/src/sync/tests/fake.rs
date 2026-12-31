//! An IMAP server in memory that follows what the test does to it.

use std::sync::{Arc, Mutex};

use async_imap::Client;
use tokio::io::{AsyncBufReadExt, AsyncReadExt, AsyncWriteExt, BufReader, DuplexStream};
use tokio::sync::Notify;

use super::super::Connector;
use crate::net::imap;
use crate::net::test_server::PASSWORD;
use crate::net::tls::Capped;
use crate::net::Trouble;

pub(super) const USER: &str = "user@example.org";
pub(super) const MIXED: &str = r#"(("TEXT" "PLAIN" ("CHARSET" "UTF-8") NIL NIL "7BIT" 5 1 NIL NIL NIL NIL)("APPLICATION" "PDF" ("NAME" "a.pdf") NIL NIL "BASE64" 12 NIL ("ATTACHMENT" ("FILENAME" "a.pdf")) NIL NIL) "MIXED" ("BOUNDARY" "x") NIL NIL NIL)"#;
pub(super) const PLAIN: &str =
    r#"("TEXT" "PLAIN" ("CHARSET" "UTF-8") NIL NIL "7BIT" 20 1 NIL NIL NIL NIL)"#;

#[derive(Clone)]
pub(super) struct Msg {
    pub uid: u32,
    /// Within the initial window (answers SEARCH SINCE).
    pub recent: bool,
    pub flags: String,
    pub modseq: u64,
    pub structure: &'static str,
    /// As it was put there; else it is made up.
    pub raw: Option<String>,
}

impl Msg {
    pub(super) fn new(uid: u32, recent: bool) -> Self {
        Self {
            uid,
            recent,
            flags: String::new(),
            modseq: 1,
            structure: PLAIN,
            raw: None,
        }
    }

    pub(super) fn raw(&self) -> String {
        if let Some(raw) = &self.raw {
            return raw.clone();
        }
        format!(
            "From: Anna <anna@example.org>\r\nTo: lea@example.org\r\n\
             Subject: Nachricht {id}\r\nDate: Sat, 12 Dec 2026 12:00:00 +0100\r\n\
             Message-ID: <{id}@example.org>\r\n\
             Authentication-Results: mx.example.org; dmarc=pass header.from=example.org\r\n\
             Content-Type: text/plain; charset=utf-8\r\n\r\nHallo Nummer {id}.\r\n",
            id = self.uid,
        )
    }
}

pub(super) struct Folder {
    pub name: &'static str,
    pub attributes: &'static str,
    pub uidvalidity: u32,
    pub uidnext: u32,
    pub modseq: u64,
    pub messages: Vec<Msg>,
}

impl Folder {
    pub(super) fn new(
        name: &'static str,
        attributes: &'static str,
        uidvalidity: u32,
        messages: Vec<Msg>,
    ) -> Self {
        let uidnext = messages.iter().map(|m| m.uid).max().unwrap_or(0) + 1;
        Self {
            name,
            attributes,
            uidvalidity,
            uidnext,
            modseq: 10,
            messages,
        }
    }

    fn max_uid(&self) -> u32 {
        self.messages.iter().map(|m| m.uid).max().unwrap_or(0)
    }
}

/// As Gmail, Infomaniak and iCloud offer it.
pub(super) const FULL: &str = "IMAP4rev1 IDLE ENABLE CONDSTORE";

#[derive(Default)]
pub(super) struct State {
    pub folders: Vec<Folder>,
    pub capabilities: String,
    /// Every command, without its tag; of LOGIN only the word.
    pub log: Vec<String>,
    /// Hang up after this many more FETCH responses.
    pub drop_after_fetches: Option<usize>,
    /// Sent during the next IDLE.
    pub pushes: Vec<String>,
    pub idling: bool,
    pub connects: usize,
    pub writable: bool,
    pub reject_login: bool,
    /// Say no to every change.
    pub refuse_changes: bool,
    /// It does not look for words.
    pub refuse_words: bool,
    /// What was sent, and how that goes.
    pub sent: Vec<crate::letter::Built>,
    pub went: Option<crate::net::Went>,
    /// Hang up after this change instead of answering.
    pub drop_after: Option<&'static str>,
}

#[derive(Default)]
pub(super) struct Fake {
    state: Mutex<State>,
    wake: Notify,
}

impl Fake {
    pub(super) fn with(&self, f: impl FnOnce(&mut State)) {
        f(&mut self.state.lock().unwrap());
    }

    pub(super) fn get<T>(&self, f: impl FnOnce(&State) -> T) -> T {
        f(&self.state.lock().unwrap())
    }

    /// Sends `pushes` to the client in its IDLE.
    pub(super) fn push(&self, pushes: &[&str]) {
        self.with(|s| s.pushes.extend(pushes.iter().map(|p| format!("{p}\r\n"))));
        self.wake.notify_one();
    }

    pub(super) async fn serve(self: Arc<Self>, stream: DuplexStream) {
        let (read, mut write) = tokio::io::split(stream);
        let mut lines = BufReader::new(read);
        let _ = write.write_all(b"* OK fake server ready\r\n").await;
        let mut selected: Option<usize> = None;
        loop {
            let mut line = String::new();
            if lines.read_line(&mut line).await.unwrap_or(0) == 0 {
                return;
            }
            let line = line.trim_end().to_owned();
            let Some((tag, rest)) = line.split_once(' ') else {
                return;
            };
            let upper = rest.to_ascii_uppercase();
            let logged = if upper.starts_with("LOGIN") {
                "LOGIN".to_owned()
            } else {
                rest.to_owned()
            };
            self.with(|s| s.log.push(logged));

            if upper == "IDLE" {
                let _ = write.write_all(b"+ idling\r\n").await;
                self.with(|s| s.idling = true);
                loop {
                    let mut next = String::new();
                    let read = tokio::select! {
                        n = lines.read_line(&mut next) => Some(n.unwrap_or(0)),
                        () = self.wake.notified() => None,
                    };
                    match read {
                        Some(0) => return,
                        Some(_) => {
                            self.with(|s| {
                                s.idling = false;
                                s.log.push(next.trim_end().to_owned());
                            });
                            let _ = write
                                .write_all(format!("{tag} OK IDLE done\r\n").as_bytes())
                                .await;
                            break;
                        }
                        None => {
                            let pushes: String = self.get(|s| s.pushes.concat());
                            self.with(|s| s.pushes.clear());
                            let _ = write.write_all(pushes.as_bytes()).await;
                        }
                    }
                }
                continue;
            }

            if upper.starts_with("APPEND ") {
                let name = rest.split('"').nth(1).unwrap_or_default();
                let size = rest.rsplit('{').next().unwrap_or_default();
                let size: usize = size.trim_end_matches('}').parse().unwrap();
                if self.get(|s| s.refuse_changes) {
                    let _ = write.write_all(format!("{tag} NO no\r\n").as_bytes()).await;
                    continue;
                }
                let _ = write.write_all(b"* 1 RECENT\r\n+ go on\r\n").await;
                let mut raw = vec![0; size + 2];
                if lines.read_exact(&mut raw).await.is_err() {
                    return;
                }
                raw.truncate(size);
                let raw = String::from_utf8(raw).unwrap();
                let mut breaks = false;
                self.with(|s| {
                    let f = s.folders.iter_mut().find(|f| f.name == name).unwrap();
                    let mut m = Msg::new(f.uidnext, true);
                    (m.raw, m.flags) = (Some(raw), "\\Seen".into());
                    (f.uidnext, f.modseq) = (f.uidnext + 1, f.modseq + 1);
                    m.modseq = f.modseq;
                    f.messages.push(m);
                    breaks = s.drop_after.take_if(|c| *c == "APPEND").is_some();
                });
                if breaks {
                    return;
                }
                let _ = write
                    .write_all(format!("{tag} OK done\r\n").as_bytes())
                    .await;
                continue;
            }

            if upper.starts_with("UID SEARCH ") && upper.ends_with('}') {
                let mut words = Vec::new();
                let mut left = rest.to_owned();
                if self.get(|s| s.refuse_words) {
                    let _ = write.write_all(format!("{tag} NO no\r\n").as_bytes()).await;
                    continue;
                }
                while let Some(size) = left.strip_suffix('}').and_then(|l| l.rsplit('{').next()) {
                    let _ = write.write_all(b"+ go on\r\n").await;
                    let mut word = vec![0; size.parse().unwrap()];
                    lines.read_exact(&mut word).await.unwrap();
                    words.push(String::from_utf8(word).unwrap().to_lowercase());
                    left.clear();
                    lines.read_line(&mut left).await.unwrap();
                    left = left.trim_end().to_owned();
                }
                assert_eq!(left, "");
                let all = |m: &&Msg| {
                    let raw = m.raw().to_lowercase();
                    words.iter().all(|w| raw.contains(w))
                };
                let folder = selected.unwrap();
                let uids: Vec<_> = self.get(|s| {
                    let found = s.folders[folder].messages.iter().filter(all);
                    found.map(|m| m.uid.to_string()).collect()
                });
                let out = format!("* SEARCH {}\r\n{tag} OK done\r\n", uids.join(" "));
                let _ = write.write_all(out.as_bytes()).await;
                continue;
            }

            let (out, close) = self.answer(tag, rest, &upper, &mut selected);
            let _ = write.write_all(out.as_bytes()).await;
            if close {
                return;
            }
        }
    }

    /// The answer to one command, and whether to close the connection.
    fn answer(
        &self,
        tag: &str,
        rest: &str,
        upper: &str,
        selected: &mut Option<usize>,
    ) -> (String, bool) {
        let mut s = self.state.lock().unwrap();
        let ok = format!("{tag} OK done\r\n");
        if upper.starts_with("LOGIN") {
            let expected = format!("\"{USER}\" \"{PASSWORD}\"");
            if s.reject_login || !rest.ends_with(&expected) {
                return (
                    format!("{tag} NO [AUTHENTICATIONFAILED] Invalid credentials\r\n"),
                    false,
                );
            }
            return (ok, false);
        }
        if upper == "CAPABILITY" {
            return (format!("* CAPABILITY {}\r\n{ok}", s.capabilities), false);
        }
        if upper == "ENABLE CONDSTORE" {
            return (format!("* ENABLED CONDSTORE\r\n{ok}"), false);
        }
        if upper.starts_with("LIST") {
            let mut out = String::new();
            for f in &s.folders {
                out.push_str(&format!(
                    "* LIST (\\HasNoChildren{}) \"/\" \"{}\"\r\n",
                    f.attributes, f.name
                ));
            }
            return (out + &ok, false);
        }
        if upper == "LOGOUT" {
            return (format!("* BYE bye\r\n{ok}"), true);
        }
        if upper == "NOOP" {
            return (ok, false);
        }
        let writes = upper.starts_with("SELECT ");
        let opens = upper
            .strip_prefix("EXAMINE ")
            .or(upper.strip_prefix("SELECT "));
        if let Some(name) = opens {
            s.writable = writes;
            // The folder that was open is closed, also when this fails.
            let name = name.trim_matches('"');
            let known = |f: &Folder| f.name.eq_ignore_ascii_case(name);
            *selected = s.folders.iter().position(known);
            let Some(f) = selected.map(|i| &s.folders[i]) else {
                return (format!("{tag} NO no such folder\r\n"), false);
            };
            return (
                format!(
                    "* FLAGS (\\Seen \\Flagged \\Answered \\Deleted)\r\n* {} EXISTS\r\n\
                     * 0 RECENT\r\n* OK [UIDVALIDITY {}] ok\r\n* OK [UIDNEXT {}] ok\r\n\
                     * OK [HIGHESTMODSEQ {}] ok\r\n{tag} OK [READ-ONLY] done\r\n",
                    f.messages.len(),
                    f.uidvalidity,
                    f.uidnext,
                    f.modseq
                ),
                false,
            );
        }
        if let Some(args) = upper.strip_prefix("STATUS ") {
            let name = args
                .split(" (")
                .next()
                .unwrap_or_default()
                .trim_matches('"');
            let Some(f) = s.folders.iter().find(|f| f.name.eq_ignore_ascii_case(name)) else {
                return (format!("{tag} NO no such folder\r\n"), false);
            };
            let unseen = f
                .messages
                .iter()
                .filter(|m| !m.flags.contains("Seen"))
                .count();
            return (
                format!(
                    "* STATUS \"{}\" (MESSAGES {} UIDNEXT {} UIDVALIDITY {} UNSEEN {unseen} HIGHESTMODSEQ {})\r\n{ok}",
                    f.name,
                    f.messages.len(),
                    f.uidnext,
                    f.uidvalidity,
                    f.modseq
                ),
                false,
            );
        }
        let Some(index) = *selected else {
            return (format!("{tag} BAD no folder open\r\n"), false);
        };
        if let Some(query) = upper.strip_prefix("UID SEARCH ") {
            let f = &s.folders[index];
            let max = f.max_uid();
            let uids: Vec<String> = f
                .messages
                .iter()
                .filter(|m| {
                    if query.starts_with("SINCE ") {
                        m.recent
                    } else if let Some(id) = query.strip_prefix("HEADER MESSAGE-ID ") {
                        m.raw().to_ascii_uppercase().contains(id)
                    } else if query == "DELETED" {
                        m.flags.contains("Deleted")
                    } else if let Some(set) = query.strip_suffix(" UNSEEN") {
                        let set = set.strip_prefix("UID ").unwrap();
                        in_set(set, m.uid, max) && !m.flags.contains("Seen")
                    } else if let Some(set) = query.strip_prefix("UID ") {
                        in_set(set, m.uid, max)
                    } else {
                        query == "ALL"
                    }
                })
                .map(|m| m.uid.to_string())
                .collect();
            return (format!("* SEARCH {}\r\n{ok}", uids.join(" ")), false);
        }
        if let Some(args) = rest.strip_prefix("UID FETCH ") {
            let (set, query) = args.split_once(' ').unwrap();
            let since = query
                .split("(CHANGEDSINCE ")
                .nth(1)
                .and_then(|v| v.trim_end_matches(')').parse::<u64>().ok());
            let mut out = String::new();
            let f = &s.folders[index];
            let max = f.max_uid();
            let mut sent = 0;
            let mut close = false;
            for (i, m) in f.messages.iter().enumerate() {
                if !in_set(set, m.uid, max) || since.is_some_and(|since| m.modseq <= since) {
                    continue;
                }
                let raw = m.raw();
                let mut items = vec![format!("UID {}", m.uid), format!("FLAGS ({})", m.flags)];
                if since.is_some() {
                    items.push(format!("MODSEQ ({})", m.modseq));
                }
                if query.contains("INTERNALDATE") {
                    items.push(format!(
                        "INTERNALDATE \"12-Dec-2026 12:{:02}:00 +0000\"",
                        m.uid % 60
                    ));
                }
                if query.contains("RFC822.SIZE") {
                    items.push(format!("RFC822.SIZE {}", raw.len()));
                }
                if query.contains("BODYSTRUCTURE") {
                    items.push(format!("BODYSTRUCTURE {}", m.structure));
                }
                if let Some(start) = query.find("BODY.PEEK[HEADER.FIELDS") {
                    let section = &query[start + 10..];
                    let section = &section[..=section.find(']').unwrap()];
                    let header = &raw[..raw.find("\r\n\r\n").unwrap() + 4];
                    items.push(format!("BODY[{section} {{{}}}\r\n{header}", header.len()));
                }
                if query.contains("BODY.PEEK[]") {
                    items.push(format!("BODY[] {{{}}}\r\n{raw}", raw.len()));
                }
                out.push_str(&format!("* {} FETCH ({})\r\n", i + 1, items.join(" ")));
                sent += 1;
                if s.drop_after_fetches.is_some_and(|n| n == sent) {
                    close = true;
                    break;
                }
            }
            if close {
                s.drop_after_fetches = None;
                return (out, true);
            }
            if let Some(n) = s.drop_after_fetches.as_mut() {
                *n -= sent;
            }
            return (out + &ok, false);
        }
        if s.writable && !s.refuse_changes {
            if let Some(out) = change(&mut s, index, rest) {
                if s.drop_after.is_some_and(|c| rest.starts_with(c)) {
                    s.drop_after = None;
                    return (String::new(), true);
                }
                return (out + &ok, false);
            }
        }
        // Whatever else could change the mailbox is refused (and shows up in
        // the log, which the tests check).
        (format!("{tag} BAD not supported here\r\n"), false)
    }
}

/// Carry out a change in the open folder; `None` for what it does not know.
fn change(s: &mut State, index: usize, command: &str) -> Option<String> {
    let has = |what: &str| s.capabilities.split(' ').any(|c| c == what);
    let (can_move, uidplus) = (has("MOVE"), has("UIDPLUS"));
    let mut words = command.splitn(4, ' ');
    let (first, verb) = (words.next()?, words.next().unwrap_or_default());
    let uid: u32 = words.next().unwrap_or("0").parse().ok()?;
    let rest = words.next().unwrap_or_default();
    let at = s.folders[index].messages.iter().position(|m| m.uid == uid);
    let mut copy_to = |name: &str| {
        let Some(at) = at else { return Some(()) };
        let mut m = s.folders[index].messages[at].clone();
        let name = name.trim_matches('"');
        let to = s.folders.iter_mut().find(|f| f.name == name)?;
        (m.uid, to.uidnext) = (to.uidnext, to.uidnext + 1);
        to.modseq += 1;
        m.modseq = to.modseq;
        to.messages.push(m);
        Some(())
    };
    match (first, verb) {
        ("EXPUNGE", _) => {
            let f = &mut s.folders[index];
            f.messages.retain(|m| !m.flags.contains("Deleted"));
            f.modseq += 1;
        }
        ("UID", "EXPUNGE") if uidplus => {
            let f = &mut s.folders[index];
            f.messages
                .retain(|m| m.uid != uid || !m.flags.contains("Deleted"));
            f.modseq += 1;
        }
        ("UID", "STORE") => {
            let f = &mut s.folders[index];
            f.modseq += 1;
            let modseq = f.modseq;
            let flag = rest.split_once('(')?.1.trim_end_matches(')');
            if let Some(m) = at.map(|at| &mut f.messages[at]) {
                let mut flags: Vec<&str> = m.flags.split_whitespace().collect();
                flags.retain(|f| *f != flag);
                if rest.starts_with('+') {
                    flags.push(flag);
                }
                m.flags = flags.join(" ");
                m.modseq = modseq;
            }
        }
        ("UID", "COPY") => copy_to(rest)?,
        ("UID", "MOVE") if can_move => {
            copy_to(rest)?;
            if let Some(at) = at {
                let f = &mut s.folders[index];
                f.messages.remove(at);
                f.modseq += 1;
                return Some(format!(
                    "* OK [COPYUID 1 {uid} 9] moved\r\n* {} EXPUNGE\r\n",
                    at + 1
                ));
            }
        }
        _ => return None,
    }
    Some(String::new())
}

/// Whether `uid` is in an IMAP UID set like `1:5,7,9:*`.
fn in_set(set: &str, uid: u32, max: u32) -> bool {
    let value = |v: &str| if v == "*" { max } else { v.parse().unwrap() };
    set.split(',').any(|part| match part.split_once(':') {
        Some((a, b)) => {
            let (a, b) = (value(a), value(b));
            (a.min(b)..=a.max(b)).contains(&uid)
        }
        None => value(part) == uid,
    })
}

pub(super) struct FakeConnector(pub Arc<Fake>);

impl Connector for FakeConnector {
    type Io = DuplexStream;

    fn connect(
        &self,
    ) -> impl std::future::Future<Output = Result<Client<Capped<DuplexStream>>, Trouble>> + Send
    {
        let fake = self.0.clone();
        async move {
            let (client, server) = tokio::io::duplex(1 << 20);
            fake.with(|s| s.connects += 1);
            tokio::spawn(fake.serve(server));
            let mut client = Client::new(Capped::new(client, 1 << 20));
            imap::greeting(&mut client).await?;
            Ok(client)
        }
    }
}
