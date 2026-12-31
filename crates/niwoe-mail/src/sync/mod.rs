//! Fetching the mail of one account over one connection.
//!
//! [`run`] connects, logs in, brings the folders and the head of every
//! message up to date (inbox first), fetches the newest messages of the
//! inbox whole, then waits in IDLE on the inbox. Every few minutes the other
//! folders are asked for news. What the window wants comes on a channel and
//! interrupts the waiting.
//!
//! A mailbox is only changed in [`outbox`], for what the user did: everywhere
//! else folders are opened with EXAMINE and messages read with `BODY.PEEK`.
//! Apart from logging in, EXAMINE, SELECT, IDLE and ENABLE every line passes the
//! list in [`wire`]. APPEND puts a copy of a sent letter into the sent mail
//! ([`letters`]).
//!
//! Errors only carry a kind. What the server said about them is dropped,
//! never logged: it may hold parts of a mail.

mod entry;
mod find;
mod folder;
mod idle;
mod letters;
mod outbox;
mod serve;
mod session;
#[cfg(test)]
mod tests;
mod time;
mod wire;

use std::collections::VecDeque;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_imap::{Client, Session};
use tokio::sync::{mpsc, oneshot};
use zeroize::Zeroizing;

pub use entry::{address_lines, parse_address_lines, warnings_from_bits};

use crate::letter::Built;
use crate::net::imap::{self, Io};
use crate::net::tls::{self, Capped};
use crate::net::{Trouble, Went};
use crate::server::Server;
use crate::store::{Change, Folder, Store};
use time::backoff;

/// The first visit covers this many days; older mail comes when asked for.
const INITIAL_DAYS: i64 = 90;
/// Heads of messages per command.
const BATCH: usize = 100;
/// Older messages that come at once.
const OLDER_BATCH: usize = 200;
/// Larger messages are not fetched; the window says so.
pub const MAX_BODY: u32 = 25 * 1024 * 1024;
/// So many of the newest messages in the inbox are fetched whole …
const PREFETCH_COUNT: u32 = 30;
/// … if they are no larger than this.
const PREFETCH_MAX: u32 = 1024 * 1024;
/// What all whole messages may take together; the longest unread go first.
pub const BODY_BUDGET: u64 = 500 * 1024 * 1024;
/// How often the other folders are asked. IDLE is renewed with it, far
/// below the 29 minutes after which a server may end it.
const FOLDER_CHECK: Duration = Duration::from_secs(5 * 60);
/// How often the inbox is asked at a server without IDLE.
const POLL: Duration = Duration::from_secs(2 * 60);
const BACKOFF_BASE: Duration = Duration::from_secs(5);
const MAX_BACKOFF: Duration = Duration::from_secs(5 * 60);

/// What the server may send: for a small answer, for the list of folders,
/// for a batch of heads, a search or a list of flags.
const CAP_SMALL: usize = 1024 * 1024;
const CAP_LIST: usize = 8 * 1024 * 1024;
const CAP_BATCH: usize = 16 * 1024 * 1024;
const BATCH_TIMEOUT: Duration = Duration::from_secs(120);

/// The lines of the head the list needs. ENVELOPE would show only one From:
/// several are a trick the check of the sender looks for.
const HEADER_FIELDS: &str = "BODY.PEEK[HEADER.FIELDS (FROM TO CC REPLY-TO SUBJECT DATE \
    MESSAGE-ID REFERENCES IN-REPLY-TO AUTHENTICATION-RESULTS CONTENT-TYPE)]";

/// Reads the password anew for every connection, so a changed one counts at
/// the next try.
pub type Password = Arc<dyn Fn() -> Option<Zeroizing<String>> + Send + Sync>;

pub struct Login {
    pub server: Server,
    pub password: Password,
    /// The name of the server mail goes out over, and the way to it.
    pub outgoing: String,
    pub send: Way,
}

/// Sends one message, once.
pub type Way = Arc<dyn Fn(Zeroizing<String>, Built) -> Sending + Send + Sync>;
pub type Sending = std::pin::Pin<Box<dyn Future<Output = Went> + Send>>;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    Connecting,
    Connected,
    /// It is tried again after a while.
    Offline,
    /// The server does not let us in; only the user can change that.
    Rejected,
}

/// What the window hears.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    Status {
        connection: Connection,
        /// During the first visit of a folder: messages kept so far.
        first_sync: Option<u32>,
    },
    /// These are its folders now.
    Folders,
    Changed(Changes),
    /// Mail above this UID came to an inbox.
    Arrived {
        folder: i64,
        above: u32,
    },
    /// Letters are another way now.
    Letters,
    /// The server refused what the user changed; it is as before.
    Undone(Change),
    /// A connection ended or a step was refused.
    Problem(Problem),
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Changes {
    /// Folders whose list is another one now.
    pub folders: Vec<i64>,
    /// An inbox is among them.
    pub inbox: bool,
    /// Messages that are here whole now.
    pub bodies: Vec<i64>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Problem {
    Net(Trouble),
    /// The answer makes no sense.
    Malformed,
    /// The server said no to a step, which was left out.
    Refused,
    /// The database on this computer.
    Store,
}

pub type EventSink = Arc<dyn Fn(Event) + Send + Sync>;

/// What the window asks for.
#[derive(Debug)]
pub enum Command {
    /// Fetch a message whole, if it is not here yet.
    FetchBody {
        message_id: i64,
        reply: oneshot::Sender<Result<(), FetchError>>,
    },
    /// Fetch the heads of older messages; answers how many.
    LoadOlder {
        folder_id: i64,
        reply: oneshot::Sender<Result<u32, FetchError>>,
    },
    /// Look for mails with all these words at the server, in these folders;
    /// answers which ones they are here.
    Search {
        folders: Vec<i64>,
        words: Vec<String>,
        reply: oneshot::Sender<Result<Found, FetchError>>,
    },
    /// The user changed something ([`Store::change`]).
    Push,
    /// Try now.
    Retry,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Found {
    pub ids: Vec<i64>,
    /// The server said no in one of the folders.
    pub partly: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FetchError {
    Offline,
    /// No such message or folder.
    NotFound,
    TooLarge,
    /// The server refused or the connection broke.
    Failed,
}

/// Fetch the mail of `account` until the channel is closed.
pub async fn run(
    account: u32,
    login: Login,
    store: Arc<Mutex<Store>>,
    events: EventSink,
    commands: mpsc::Receiver<Command>,
) {
    let connector = OverTls(login.server.clone());
    let engine = Engine::new(account, login, store, events, commands);
    engine.run(&connector).await;
}

/// Opens a connection up to the greeting.
trait Connector: Send + Sync {
    type Io: Io + 'static;
    fn connect(&self) -> impl Future<Output = Result<Client<Capped<Self::Io>>, Trouble>> + Send;
}

struct OverTls(Server);

impl Connector for OverTls {
    type Io = imap::Tls;

    async fn connect(&self) -> Result<Client<Capped<Self::Io>>, Trouble> {
        imap::connect(&self.0, tls::connector()?).await
    }
}

/// Why a session ended.
#[derive(Debug)]
enum Stop {
    /// The channel is closed.
    Shutdown,
    /// Connect again after a while.
    Failed(Problem),
}

/// One logged-in connection.
struct Conn<S: Io> {
    session: Session<Capped<S>>,
    idle: bool,
    can_move: bool,
    /// It can remove a single message.
    uidplus: bool,
    /// The folder that is open.
    selected: Option<i64>,
    /// It is open for changes.
    changing: bool,
    /// The server told of a change while answering something else.
    news: bool,
}

impl<S: Io> Conn<S> {
    fn allow(&mut self, limit: usize) {
        self.session.get_mut().allow(limit);
    }
}

struct Engine {
    account: u32,
    login: Login,
    /// Names under which the provider writes its verdict on the sender.
    verdicts: &'static [&'static str],
    store: Arc<Mutex<Store>>,
    events: EventSink,
    commands: mpsc::Receiver<Command>,
    /// What came during a step and waits for its end.
    pending: VecDeque<Command>,
    /// The server sent a BODYSTRUCTURE nobody can read: go by the content
    /// type from now on.
    no_bodystructure: bool,
    backoff_base: Duration,
    /// Messages kept during the first visit, while it lasts.
    first_sync: Option<u32>,
}

impl Engine {
    fn new(
        account: u32,
        login: Login,
        store: Arc<Mutex<Store>>,
        events: EventSink,
        commands: mpsc::Receiver<Command>,
    ) -> Self {
        Self {
            account,
            verdicts: verdicts(&login.server.host),
            login,
            store,
            events,
            commands,
            pending: VecDeque::new(),
            no_bodystructure: false,
            backoff_base: BACKOFF_BASE,
            first_sync: None,
        }
    }

    async fn run<C: Connector>(mut self, connector: &C) {
        let mut failures = 0u32;
        loop {
            self.status(Connection::Connecting);
            match self.connect(connector).await {
                Err(why @ (Trouble::Rejected | Trouble::AppPassword | Trouble::Off)) => {
                    self.problem(Problem::Net(why));
                    self.status(Connection::Rejected);
                    // Not again before the user asks: providers lock an
                    // account after a few wrong passwords.
                    if !self.wait(None).await {
                        return;
                    }
                    failures = 0;
                    continue;
                }
                Err(why) => self.problem(Problem::Net(why)),
                Ok(conn) => {
                    failures = 0;
                    match self.session(conn).await {
                        Stop::Shutdown => return,
                        Stop::Failed(problem) => self.problem(problem),
                    }
                }
            }
            self.first_sync = None;
            self.status(Connection::Offline);
            failures = failures.saturating_add(1);
            let pause = backoff(self.backoff_base, failures);
            if !self.wait(Some(pause)).await {
                return;
            }
        }
    }
}

/// The names under which a provider writes its verdict. Only from providers
/// known to write one: where none does, a sender could write it himself.
fn verdicts(host: &str) -> &'static [&'static str] {
    match host {
        "imap.gmail.com" => &["mx.google.com"],
        "mail.infomaniak.com" => &["mx.infomaniak.com"],
        "imap.mail.me.com" => &["bimi.icloud.com", "arc.icloud.com", "dmarc.icloud.com"],
        _ => &[],
    }
}

fn is_inbox(folder: &Folder) -> bool {
    folder.role == Some(crate::net::Role::Inbox)
}
