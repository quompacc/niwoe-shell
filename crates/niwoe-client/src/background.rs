//! A program that stays when its window goes: one per user, a sign in the
//! bar with a small menu, messages that lead back to it.
//!
//! Everything speaks over the session bus on a thread of its own. Without
//! one the program is what it was before: it ends with its window.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use tokio::sync::mpsc;
use zbus::fdo::{RequestNameFlags, RequestNameReply};
use zbus::zvariant::{OwnedValue, Value};
use zbus::{interface, proxy, Connection};

use crate::dialog::next;

/// Where the window answers a second start of its program.
const WINDOW: &str = "/org/niwoe/Window";
const SIGN: &str = "/StatusNotifierItem";
const MENU: &str = "/Menu";
const WATCHER: &str = "org.kde.StatusNotifierWatcher";
/// The last messages that still lead somewhere.
const REMEMBERED: u32 = 200;
/// Starts the program without a window.
pub const QUIETLY: &str = "--background";

#[derive(Debug, Clone, Copy)]
pub struct About {
    /// Its name on the bus, of its desktop entry and of its icon.
    pub id: &'static str,
    pub title: &'static str,
}

/// An entry of the menu.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub key: &'static str,
    pub label: String,
}

impl Entry {
    pub fn new(key: &'static str, label: &str) -> Entry {
        let label = label.to_owned();
        Entry { key, label }
    }
}

/// What somebody outside the window wants.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Asked {
    /// The window; with the words of a second start and its leave to come
    /// to the front.
    Show(Vec<String>, Option<String>),
    /// An entry of the menu.
    Menu(&'static str),
    /// A message was clicked: what it was about.
    Message(String),
}

enum Order {
    Title(String),
    Entries(Vec<Entry>),
    Say {
        title: String,
        body: String,
        about: String,
    },
}

/// The way to the bus. When it is dropped the sign goes.
pub struct Background(mpsc::UnboundedSender<Order>);

pub enum Start {
    /// This is the one that runs. `None`: nothing can call it back.
    Here(Option<Background>),
    /// It runs already and shows its window.
    Elsewhere,
}

type Tell = Arc<dyn Fn(Asked) + Send + Sync>;

/// Be the one of this name, or hand `words` to the one that is.
pub fn start(
    about: About,
    words: Vec<String>,
    entries: Vec<Entry>,
    tell: impl Fn(Asked) + Send + Sync + 'static,
) -> Start {
    let (orders, inbox) = mpsc::unbounded_channel();
    let (say, said) = std::sync::mpsc::channel();
    crate::start::in_thread("background", move || {
        let served = crate::dialog::block_on(async {
            let shared = Shared {
                about,
                title: about.title.to_owned(),
                entries,
            };
            let shared = Arc::new(Mutex::new(shared));
            let tell: Tell = Arc::new(tell);
            let Some(bus) = claim(&shared, &tell, words).await? else {
                let _ = say.send(false);
                return Ok(());
            };
            let _ = say.send(true);
            serve(bus, shared, tell, inbox).await
        });
        if let Err(e) = served {
            tracing::warn!("background: {e}");
        }
    });
    match said.recv() {
        Ok(true) => Start::Here(Some(Background(orders))),
        Ok(false) => Start::Elsewhere,
        Err(_) => Start::Here(None),
    }
}

impl Background {
    /// What the sign says when it is pointed at.
    pub fn title(&self, title: String) {
        let _ = self.0.send(Order::Title(title));
    }

    pub fn entries(&self, entries: Vec<Entry>) {
        let _ = self.0.send(Order::Entries(entries));
    }

    /// A message; a click on it comes back with `about`.
    pub fn say(&self, title: String, body: String, about: String) {
        let _ = self.0.send(Order::Say { title, body, about });
    }
}

struct Shared {
    about: About,
    title: String,
    entries: Vec<Entry>,
}

type Known = Arc<Mutex<Shared>>;

fn lock(shared: &Mutex<Shared>) -> std::sync::MutexGuard<'_, Shared> {
    shared.lock().unwrap_or_else(PoisonError::into_inner)
}

/// `None`: another one has the name and took the words.
async fn claim(
    shared: &Known,
    tell: &Tell,
    words: Vec<String>,
) -> zbus::Result<Option<Connection>> {
    let id = lock(shared).about.id;
    let bus = zbus::connection::Builder::session()?
        .serve_at(WINDOW, Window(tell.clone()))?
        .serve_at(SIGN, Sign(shared.clone(), tell.clone()))?
        .serve_at(MENU, Menu(shared.clone(), tell.clone()))?
        .build()
        .await?;
    let flags = RequestNameFlags::DoNotQueue.into();
    match bus.request_name_with_flags(id, flags).await {
        Ok(RequestNameReply::PrimaryOwner | RequestNameReply::AlreadyOwner) => Ok(Some(bus)),
        Ok(_) | Err(zbus::Error::NameTaken) => {
            let token = std::env::var(niwoe_sys::activation::TOKEN).unwrap_or_default();
            let there = WindowProxy::builder(&bus).destination(id)?.build().await?;
            there.show(words, &token).await?;
            Ok(None)
        }
        Err(e) => Err(e),
    }
}

async fn serve(
    bus: Connection,
    shared: Known,
    tell: Tell,
    mut inbox: mpsc::UnboundedReceiver<Order>,
) -> zbus::Result<()> {
    let id = lock(&shared).about.id;
    tokio::spawn(keep_registered(bus.clone(), id));
    let said = Arc::new(Mutex::new(HashMap::new()));
    tokio::spawn(clicks(bus.clone(), said.clone(), tell));
    while let Some(order) = inbox.recv().await {
        match order {
            Order::Title(title) => {
                if std::mem::replace(&mut lock(&shared).title, title.clone()) != title {
                    // The bar reads it anew.
                    register(&bus, id).await;
                }
            }
            Order::Entries(entries) => lock(&shared).entries = entries,
            Order::Say { title, body, about } => match say(&bus, &shared, &title, &body).await {
                Ok(id) => {
                    let mut said = said.lock().unwrap_or_else(PoisonError::into_inner);
                    said.insert(id, about);
                    // Not when one is closed: a click closes it, too.
                    said.retain(|old, _| old + REMEMBERED > id);
                }
                Err(e) => tracing::warn!("message: {e}"),
            },
        }
    }
    Ok(())
}

async fn register(bus: &Connection, id: &str) {
    let done = match WatcherProxy::new(bus).await {
        Ok(watcher) => watcher.register_status_notifier_item(id).await,
        Err(e) => Err(e),
    };
    if let Err(e) = done {
        tracing::info!("no sign in the bar: {e}");
    }
}

/// The bar may start later, or anew.
async fn keep_registered(bus: Connection, id: &'static str) -> zbus::Result<()> {
    let names = zbus::fdo::DBusProxy::new(&bus).await?;
    let mut owners = names
        .receive_name_owner_changed_with_args(&[(0, WATCHER)])
        .await?;
    register(&bus, id).await;
    while let Some(change) = next(&mut owners).await {
        if change.args().is_ok_and(|a| a.new_owner().is_some()) {
            register(&bus, id).await;
        }
    }
    Ok(())
}

async fn say(bus: &Connection, shared: &Known, title: &str, body: &str) -> zbus::Result<u32> {
    let about = lock(shared).about;
    let messages = MessagesProxy::new(bus).await?;
    let hints = HashMap::from([("desktop-entry", Value::from(about.id))]);
    let actions = ["default", ""];
    messages
        .notify(about.title, 0, about.id, title, body, &actions, hints, -1)
        .await
}

/// What the messages were about, by their number.
type Said = Arc<Mutex<HashMap<u32, String>>>;

async fn clicks(bus: Connection, said: Said, tell: Tell) -> zbus::Result<()> {
    let messages = MessagesProxy::new(&bus).await?;
    let mut clicked = messages.receive_action_invoked().await?;
    while let Some(signal) = next(&mut clicked).await {
        let Ok(args) = signal.args() else { continue };
        let about = said.lock().unwrap_or_else(PoisonError::into_inner);
        let about = about.get(&args.id).cloned();
        if let Some(about) = about {
            tell(Asked::Message(about));
        }
    }
    Ok(())
}

struct Window(Tell);

#[interface(
    name = "org.niwoe.Window1",
    proxy(gen_blocking = false, default_path = "/org/niwoe/Window")
)]
impl Window {
    fn show(&self, words: Vec<String>, token: &str) {
        let token = Some(token.to_owned()).filter(|t| !t.is_empty());
        (self.0)(Asked::Show(words, token));
    }
}

struct Sign(Known, Tell);

#[interface(name = "org.kde.StatusNotifierItem")]
impl Sign {
    fn activate(&self, _x: i32, _y: i32) {
        (self.1)(Asked::Show(Vec::new(), None));
    }

    fn secondary_activate(&self, _x: i32, _y: i32) {
        (self.1)(Asked::Show(Vec::new(), None));
    }

    /// The bar draws the menu itself.
    fn context_menu(&self, _x: i32, _y: i32) {}

    #[zbus(property)]
    fn category(&self) -> &str {
        "ApplicationStatus"
    }

    #[zbus(property)]
    fn id(&self) -> &str {
        lock(&self.0).about.id
    }

    #[zbus(property)]
    fn title(&self) -> String {
        lock(&self.0).title.clone()
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "Active"
    }

    #[zbus(property)]
    fn icon_name(&self) -> String {
        // The bar draws in one colour.
        format!("{}-symbolic", lock(&self.0).about.id)
    }

    #[zbus(property)]
    fn item_is_menu(&self) -> bool {
        false
    }

    #[zbus(property)]
    fn menu(&self) -> zbus::zvariant::ObjectPath<'static> {
        zbus::zvariant::ObjectPath::from_static_str_unchecked(MENU)
    }
}

type Node = (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>);

struct Menu(Known, Tell);

impl Menu {
    fn node(&self, id: i32) -> Option<Node> {
        let shared = lock(&self.0);
        let entry = shared.entries.get(usize::try_from(id - 1).ok()?)?;
        let label = Value::from(entry.label.as_str()).try_to_owned().ok()?;
        Some((id, HashMap::from([("label".to_owned(), label)]), Vec::new()))
    }

    fn whole(&self) -> Node {
        let count = lock(&self.0).entries.len() as i32;
        let nodes = (1..=count).filter_map(|id| self.node(id));
        let nodes = nodes.filter_map(|node| Value::from(node).try_to_owned().ok());
        let submenu = Value::from("submenu").try_to_owned();
        let shows = submenu.map(|v| ("children-display".to_owned(), v));
        (0, shows.into_iter().collect(), nodes.collect())
    }
}

#[interface(name = "com.canonical.dbusmenu")]
impl Menu {
    fn get_layout(&self, parent: i32, _depth: i32, _names: Vec<String>) -> (u32, Node) {
        let node = match parent {
            0 => Some(self.whole()),
            id => self.node(id),
        };
        (1, node.unwrap_or_default())
    }

    fn get_group_properties(
        &self,
        ids: Vec<i32>,
        _names: Vec<String>,
    ) -> Vec<(i32, HashMap<String, OwnedValue>)> {
        let nodes = ids.into_iter().filter_map(|id| self.node(id));
        nodes.map(|(id, properties, _)| (id, properties)).collect()
    }

    fn event(&self, id: i32, what: &str, _data: Value<'_>, _time: u32) {
        let key = {
            let shared = lock(&self.0);
            let at = usize::try_from(id - 1).ok();
            at.and_then(|at| shared.entries.get(at)).map(|e| e.key)
        };
        if let Some(key) = key.filter(|_| what == "clicked") {
            (self.1)(Asked::Menu(key));
        }
    }

    fn about_to_show(&self, _id: i32) -> bool {
        false
    }

    #[zbus(property)]
    fn version(&self) -> u32 {
        3
    }

    #[zbus(property)]
    fn status(&self) -> &str {
        "normal"
    }
}

#[proxy(
    interface = "org.kde.StatusNotifierWatcher",
    default_service = "org.kde.StatusNotifierWatcher",
    default_path = "/StatusNotifierWatcher",
    gen_blocking = false
)]
trait Watcher {
    fn register_status_notifier_item(&self, service: &str) -> zbus::Result<()>;
}

#[proxy(
    interface = "org.freedesktop.Notifications",
    default_service = "org.freedesktop.Notifications",
    default_path = "/org/freedesktop/Notifications",
    gen_blocking = false
)]
trait Messages {
    #[allow(clippy::too_many_arguments)]
    fn notify(
        &self,
        program: &str,
        replaces: u32,
        icon: &str,
        title: &str,
        body: &str,
        actions: &[&str],
        hints: HashMap<&str, Value<'_>>,
        expires: i32,
    ) -> zbus::Result<u32>;

    #[zbus(signal)]
    fn action_invoked(&self, id: u32, key: String) -> zbus::Result<()>;
}

/// `~/.config/autostart/ID.desktop`: starts it with the login, quietly.
fn entry_file(id: &str) -> PathBuf {
    let config = std::env::var_os("XDG_CONFIG_HOME").map(PathBuf::from);
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let config = config
        .filter(|p| p.is_absolute())
        .or(home.map(|h| h.join(".config")))
        .unwrap_or_else(|| "/".into());
    config.join("autostart").join(format!("{id}.desktop"))
}

pub fn starts_with_login(about: About) -> bool {
    entry_file(about.id).exists()
}

pub fn start_with_login(about: About, program: &str, on: bool) -> std::io::Result<()> {
    let file = entry_file(about.id);
    if !on {
        return std::fs::remove_file(file);
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let (id, title) = (about.id, about.title);
    let text = format!(
        "[Desktop Entry]\nType=Application\nName={title}\nIcon={id}\nExec={program} {QUIETLY}\n"
    );
    let mode = niwoe_sys::atomic_file::MODE_PRIVATE;
    niwoe_sys::atomic_file::write_atomic(&file, text.as_bytes(), mode)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_menu_says_what_was_chosen() {
        let shared = Arc::new(Mutex::new(Shared {
            about: About {
                id: "org.niwoe.Test",
                title: "Test",
            },
            title: "Test".into(),
            entries: vec![Entry::new("open", "Open"), Entry::new("quit", "Quit")],
        }));
        let heard = Arc::new(Mutex::new(Vec::new()));
        let hear = heard.clone();
        let tell: Tell = Arc::new(move |asked| hear.lock().unwrap().push(asked));
        let menu = Menu(shared, tell);
        let (_, (root, _, children)) = menu.get_layout(0, -1, Vec::new());
        assert_eq!((root, children.len()), (0, 2));
        menu.event(2, "hovered", Value::from(0), 0);
        menu.event(9, "clicked", Value::from(0), 0);
        menu.event(0, "clicked", Value::from(0), 0);
        menu.event(2, "clicked", Value::from(0), 0);
        assert_eq!(*heard.lock().unwrap(), [Asked::Menu("quit")]);
    }

    /// With a bar to click in, on a session bus of its own.
    #[test]
    #[ignore = "needs a session of its own"]
    fn a_click_on_a_message_comes_back() {
        let (send, heard) = std::sync::mpsc::channel();
        let about = About {
            id: "org.niwoe.Mail",
            title: "Mail",
        };
        let tell = move |asked| drop(send.send(asked));
        let first = start(about, Vec::new(), vec![Entry::new("quit", "Quit")], tell);
        let Start::Here(Some(first)) = first else {
            panic!("no bus");
        };
        // A second start hands its words over.
        let words = vec!["mailto:a@example.org".to_owned()];
        let second = start(about, words.clone(), Vec::new(), |_| {});
        assert!(matches!(second, Start::Elsewhere));
        assert_eq!(heard.recv().unwrap(), Asked::Show(words, None));
        first.title("Mail · 3".into());
        first.say(
            "Anna Berger".into(),
            "Treffen am Samstag".into(),
            "1 7".into(),
        );
        let wait = std::time::Duration::from_secs(30);
        while let Ok(asked) = heard.recv_timeout(wait) {
            eprintln!("heard {asked:?}");
            if asked == Asked::Message("1 7".into()) {
                return;
            }
        }
        panic!("no click came");
    }
}
