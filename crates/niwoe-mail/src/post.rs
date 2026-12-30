//! The mail service: one thread with the database, and one connection for
//! every account. The window tells it which accounts there are and hears
//! how they are doing.

mod letters;

use std::collections::HashMap;
use std::fs::{DirBuilder, File, OpenOptions};
use std::io;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::accounts::Account;
use crate::desk::{self, Lines, Reading, Shelf};
use crate::letter::{Attached, Flaw, Letter};
use crate::net::{smtp, Role, Trouble};
use crate::secret;
use crate::store::{
    self, Broken, Change, Key, KeyTrouble, LetterLine, ListScope, MessageRow, Store,
};
use crate::sync::{self, Changes, Command, Connection, Event, FetchError, Login, Problem};

pub use letters::{sender, NoFile};

use letters::About;

/// Why the stored mail stays shut.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shut {
    /// The keyring does not answer; later it may.
    Keyring,
    /// The key is gone or another one. The mail has to be fetched anew.
    Key,
    /// Another window is at it.
    Elsewhere,
    /// Made by a newer NIWOE.
    Newer,
    Disk,
}

/// How an account is doing.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct State {
    pub connection: Connection,
    /// Many messages come for the first time.
    pub first: bool,
    /// So many are on this computer.
    pub kept: u32,
    /// Why it is not connected.
    pub why: Option<Trouble>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum News {
    Shut(Shut),
    Open,
    Account(u32, State),
    /// The folders of an account.
    Shelves(u32, Vec<Shelf>),
    /// Lists that show one of these are out of date.
    Changed(Changes),
    Lines(Lines),
    /// Older mail was asked for; whether it came.
    Older(ListScope, bool),
    Read(i64, Result<Box<Reading>, FetchError>),
    /// The provider refused a change; it is as before.
    Undone(Change),
    /// These are being written, or did not go out yet.
    Letters(Vec<LetterLine>),
    /// One to go on with.
    Letter(Box<Letter>),
    /// The mail to answer could not be fetched.
    NoAnswer,
    /// The files of a letter now, and why one is not among them.
    Files(i64, Vec<Attached>, Option<NoFile>),
    /// It cannot go out like this; here it is again, for it may not even be
    /// kept.
    NotSent(Box<Letter>, Flaw),
    /// A letter could not be written down.
    NotKept(i64),
}

enum Order {
    /// Say so when it is this one's turn.
    Settle(std::sync::mpsc::Sender<()>),
    Letter(Box<About>),
    /// These accounts there are now.
    Accounts(Vec<Account>),
    /// Try again, whatever is stuck.
    Again,
    List(ListScope, u32),
    Older(ListScope),
    Read(i64),
    Change(i64, Change),
    /// Give up what cannot be opened and fetch it all once more.
    Anew,
}

/// The window's end. When it is dropped the service stops.
#[derive(Clone)]
pub struct Post(mpsc::UnboundedSender<Order>);

impl Post {
    pub fn start(tell: impl Fn(News) + Send + Sync + 'static) -> io::Result<Post> {
        let (orders, inbox) = mpsc::unbounded_channel();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        let office = Office {
            folder: folder(),
            keys: store::key,
            tell: Arc::new(tell),
            open: None,
            accounts: Vec::new(),
            lines: HashMap::new(),
        };
        std::thread::Builder::new()
            .name("post".into())
            .spawn(move || runtime.block_on(office.run(inbox)))?;
        Ok(Post(orders))
    }

    pub fn accounts(&self, all: &[Account]) {
        let _ = self.0.send(Order::Accounts(all.to_vec()));
    }

    pub fn again(&self) {
        let _ = self.0.send(Order::Again);
    }

    /// The first `count` mails of a list.
    pub fn list(&self, scope: ListScope, count: u32) {
        let _ = self.0.send(Order::List(scope, count));
    }

    /// Fetch what is older than what is here.
    pub fn older(&self, scope: ListScope) {
        let _ = self.0.send(Order::Older(scope));
    }

    pub fn read(&self, id: i64) {
        let _ = self.0.send(Order::Read(id));
    }

    /// It counts here at once, at the provider as soon as there is a
    /// connection.
    pub fn change(&self, id: i64, change: Change) {
        let _ = self.0.send(Order::Change(id, change));
    }

    pub fn anew(&self) {
        let _ = self.0.send(Order::Anew);
    }
}

/// `~/.local/share/niwoe/mail`.
fn folder() -> PathBuf {
    niwoe_config::data_directory().join("mail")
}

type Tell = Arc<dyn Fn(News) + Send + Sync>;

struct Office {
    folder: PathBuf,
    keys: fn(bool) -> Result<Key, KeyTrouble>,
    tell: Tell,
    open: Option<Open>,
    accounts: Vec<Account>,
    lines: HashMap<u32, Line>,
}

struct Open {
    store: Arc<Mutex<Store>>,
    /// Held as long as the database is open.
    _alone: File,
}

/// The connection of one account.
struct Line {
    account: Account,
    commands: mpsc::Sender<Command>,
    task: JoinHandle<()>,
}

impl Office {
    async fn run(mut self, mut orders: mpsc::UnboundedReceiver<Order>) {
        while let Some(order) = orders.recv().await {
            match order {
                Order::List(scope, count) => {
                    self.list(scope, count);
                    continue;
                }
                Order::Older(scope) => {
                    self.older(scope);
                    continue;
                }
                Order::Read(id) => {
                    self.read(id);
                    continue;
                }
                Order::Change(id, change) => {
                    self.change(id, change);
                    continue;
                }
                Order::Settle(done) => {
                    let _ = done.send(());
                    continue;
                }
                Order::Letter(about) => {
                    self.letter(*about);
                    continue;
                }
                Order::Accounts(all) => self.accounts = all,
                Order::Again => {
                    for line in self.lines.values() {
                        let _ = line.commands.try_send(Command::Retry);
                    }
                }
                Order::Anew if self.open.is_none() => self.throw_away(),
                Order::Anew => {}
            }
            self.connect().await;
        }
    }

    /// Bring the connections in line with the accounts.
    async fn connect(&mut self) {
        let there = self.folder.join(FILE).exists();
        if self.open.is_none() && (there || !self.accounts.is_empty()) {
            match open(&self.folder, self.keys) {
                Ok(open) => {
                    self.open = Some(open);
                    (self.tell)(News::Open);
                }
                Err(why) => {
                    tracing::warn!("stored mail: {why:?}");
                    return (self.tell)(News::Shut(why));
                }
            }
        }
        let Some(open) = &self.open else { return };

        let stays = |line: &Line| self.accounts.contains(&line.account);
        let ended: Vec<u32> = self
            .lines
            .iter()
            .filter(|(_, l)| !stays(l))
            .map(|(id, _)| *id)
            .collect();
        for id in ended {
            if let Some(line) = self.lines.remove(&id) {
                line.task.abort();
                // Only when it is over nothing is written for it any more.
                let _ = line.task.await;
            }
        }
        let ids: Vec<u32> = self.accounts.iter().map(|a| a.id).collect();
        let kept = lock(&open.store).keep_only(&ids);
        if let Err(e) = kept {
            tracing::warn!("stored mail: {e}");
        }
        self.letters();
        for account in &self.accounts {
            if !self.lines.contains_key(&account.id) {
                // What is here shows before anything is connected.
                if let Ok(shelves) = desk::shelves(&lock(&open.store), account.id) {
                    (self.tell)(News::Shelves(account.id, shelves));
                }
                let line = line(account, &open.store, &self.tell);
                self.lines.insert(account.id, line);
            }
        }
    }

    fn list(&self, scope: ListScope, count: u32) {
        let Some(open) = &self.open else { return };
        match desk::lines(&lock(&open.store), scope, count) {
            Ok(lines) => (self.tell)(News::Lines(lines)),
            Err(e) => tracing::warn!("list: {e}"),
        }
    }

    fn older(&self, scope: ListScope) {
        let Some(open) = &self.open else { return };
        let folders = desk::with_older(&lock(&open.store), scope).unwrap_or_default();
        let mut answers = Vec::new();
        for folder in folders {
            let Some(line) = self.lines.get(&folder.account) else {
                continue;
            };
            let (reply, answer) = oneshot::channel();
            let folder_id = folder.id;
            let ask = Command::LoadOlder { folder_id, reply };
            if line.commands.try_send(ask).is_ok() {
                answers.push(answer);
            }
        }
        let tell = self.tell.clone();
        tokio::spawn(async move {
            let mut came = false;
            for answer in answers {
                came |= matches!(answer.await, Ok(Ok(_)));
            }
            tell(News::Older(scope, came));
        });
    }

    fn read(&self, id: i64) {
        let Some(open) = &self.open else { return };
        let (store, tell) = (open.store.clone(), self.tell.clone());
        let commands = self.commands(&store, id);
        tokio::spawn(async move {
            let read = read(&store, id, commands).await;
            tell(News::Read(id, read.map(Box::new)));
        });
    }

    /// The way to the connection of the account a mail is in.
    fn commands(&self, store: &Mutex<Store>, id: i64) -> Option<mpsc::Sender<Command>> {
        let row = lock(store).message(id).ok().flatten()?;
        Some(self.lines.get(&row.account)?.commands.clone())
    }

    fn change(&self, id: i64, change: Change) {
        let Some(open) = &self.open else { return };
        let mut store = lock(&open.store);
        let row = match store.message(id) {
            Ok(Some(row)) => row,
            Ok(None) => return,
            Err(e) => return tracing::warn!("change: {e}"),
        };
        match store.change(id, change) {
            Ok(true) => {}
            Ok(false) => return,
            Err(e) => {
                tracing::warn!("change: {e}");
                return (self.tell)(News::Undone(change));
            }
        }
        let shelves = desk::shelves(&store, row.account);
        let folder = store.folder(row.folder_id).ok().flatten();
        drop(store);
        if let Ok(shelves) = shelves {
            (self.tell)(News::Shelves(row.account, shelves));
        }
        (self.tell)(News::Changed(Changes {
            folders: vec![row.folder_id],
            inbox: folder.is_some_and(|f| f.role == Some(Role::Inbox)),
            bodies: Vec::new(),
        }));
        // With a full channel the connection is awake anyway.
        if let Some(line) = self.lines.get(&row.account) {
            let _ = line.commands.try_send(Command::Push);
        }
    }

    fn throw_away(&self) {
        // Not while another window has it.
        let Ok(Some(_alone)) = alone(&self.folder) else {
            return;
        };
        // What the keyring holds may be no key at all.
        if let Err(e) = secret::forget(store::KEY_NAME) {
            tracing::warn!("keyring: {e}");
        }
        for name in [FILE, "mail.db-wal", "mail.db-shm"] {
            match std::fs::remove_file(self.folder.join(name)) {
                Err(e) if e.kind() != io::ErrorKind::NotFound => {
                    tracing::warn!("{name}: {e}");
                }
                _ => {}
            }
        }
    }
}

async fn read(
    store: &Arc<Mutex<Store>>,
    id: i64,
    commands: Option<mpsc::Sender<Command>>,
) -> Result<Reading, FetchError> {
    let (row, body) = whole(store, id, commands).await?;
    // A large one takes a while; the connections go on meanwhile.
    let made = tokio::task::spawn_blocking(move || desk::reading(&row, &body)).await;
    made.map_err(|_| FetchError::Failed)
}

/// The mail `id`, fetched if it is not here yet.
async fn whole(
    store: &Arc<Mutex<Store>>,
    id: i64,
    commands: Option<mpsc::Sender<Command>>,
) -> Result<(MessageRow, Vec<u8>), FetchError> {
    let here = || {
        let mut store = lock(store);
        let row = store.message(id).ok()?;
        let body = store.body(id, niwoe_sys::local_time::unix_now()).ok()?;
        Some((row, body))
    };
    let (row, mut body) = here().ok_or(FetchError::Failed)?;
    let row = row.ok_or(FetchError::NotFound)?;
    if body.is_none() {
        let (reply, answer) = oneshot::channel();
        let ask = Command::FetchBody {
            message_id: id,
            reply,
        };
        let commands = commands.ok_or(FetchError::Offline)?;
        commands.send(ask).await.map_err(|_| FetchError::Offline)?;
        answer.await.map_err(|_| FetchError::Failed)??;
        body = here().and_then(|(_, body)| body);
    }
    Ok((row, body.ok_or(FetchError::NotFound)?))
}

const FILE: &str = "mail.db";

fn alone(folder: &Path) -> io::Result<Option<File>> {
    DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(folder)?;
    niwoe_sys::single_instance::try_lock(&folder.join("mail.lock"))
}

fn open(folder: &Path, keys: fn(bool) -> Result<Key, KeyTrouble>) -> Result<Open, Shut> {
    let disk = |e: io::Error| {
        tracing::warn!("{}: {e}", folder.display());
        Shut::Disk
    };
    let alone = alone(folder).map_err(disk)?.ok_or(Shut::Elsewhere)?;
    let path = folder.join(FILE);
    // One that was never written to holds nothing a key could be missing for.
    let kept = std::fs::metadata(&path).is_ok_and(|m| m.len() > 0);
    let key = keys(kept).map_err(|why| match why {
        KeyTrouble::Keyring(_) => Shut::Keyring,
        KeyTrouble::Missing | KeyTrouble::Damaged => Shut::Key,
    })?;
    // SQLite gives its journal the mode of the database.
    let mut private = OpenOptions::new();
    private.write(true).create(true).truncate(false).mode(0o600);
    private.open(&path).map_err(disk)?;
    let store = Store::open(&path, &key).map_err(|why| match why {
        Broken::WrongKey => Shut::Key,
        Broken::Newer => Shut::Newer,
        other => {
            tracing::warn!("stored mail: {other}");
            Shut::Disk
        }
    })?;
    Ok(Open {
        store: Arc::new(Mutex::new(store)),
        _alone: alone,
    })
}

fn lock(store: &Mutex<Store>) -> std::sync::MutexGuard<'_, Store> {
    store.lock().unwrap_or_else(PoisonError::into_inner)
}

fn line(account: &Account, store: &Arc<Mutex<Store>>, tell: &Tell) -> Line {
    let id = account.id;
    let over = account.smtp.clone();
    let login = Login {
        server: account.imap.clone(),
        outgoing: over.host.clone(),
        send: Arc::new(move |password, mail| {
            let over = over.clone();
            Box::pin(async move { smtp::send(&over, &password, &mail).await })
        }),
        password: Arc::new(move || match secret::of(&id.to_string()) {
            Ok(password) => password,
            Err(e) => {
                tracing::warn!("keyring: {e}");
                None
            }
        }),
    };
    let (commands, receiver) = mpsc::channel(16);
    let state = Mutex::new(State {
        connection: Connection::Connecting,
        first: false,
        kept: 0,
        why: None,
    });
    let (tell, counted) = (tell.clone(), store.clone());
    let hear = move |event| {
        if matches!(event, Event::Folders | Event::Changed(_)) {
            if let Ok(shelves) = desk::shelves(&lock(&counted), id) {
                tell(News::Shelves(id, shelves));
            }
        }
        if let Event::Changed(changes) = &event {
            tell(News::Changed(changes.clone()));
        }
        if event == Event::Letters {
            letters::tell_letters(&counted, tell.as_ref());
        }
        if let Event::Undone(change) = &event {
            tell(News::Undone(*change));
        }
        let mut state = state.lock().unwrap_or_else(PoisonError::into_inner);
        let before = *state;
        heard(&mut state, &event);
        state.kept = lock(&counted).kept(id).unwrap_or(before.kept);
        if *state != before {
            tell(News::Account(id, *state));
        }
    };
    let task = sync::run(id, login, store.clone(), Arc::new(hear), receiver);
    Line {
        account: account.clone(),
        commands,
        task: tokio::spawn(task),
    }
}

fn heard(state: &mut State, event: &Event) {
    match event {
        Event::Status {
            connection,
            first_sync,
        } => {
            state.connection = *connection;
            state.first = first_sync.is_some();
            if *connection == Connection::Connected {
                state.why = None;
            }
        }
        Event::Problem(problem) => {
            tracing::info!("fetching: {problem:?}");
            state.why = match problem {
                Problem::Net(why) => Some(*why),
                Problem::Malformed | Problem::Refused | Problem::Store => Some(Trouble::Answer),
            };
        }
        Event::Changed(_) | Event::Folders | Event::Letters | Event::Undone(_) => {}
    }
}

#[cfg(test)]
mod tests {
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
}
