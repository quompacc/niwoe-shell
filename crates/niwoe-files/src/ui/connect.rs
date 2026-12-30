//! Places that are connected first: servers, shares, phones, drives. What
//! the user sees of it here; the talking is in `net`.

use niwoe_client::program::Program;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use niwoe_client::dialog::block_on;
use niwoe_folder::crumbs::{crumbs_called, Crumb};
use niwoe_folder::places::{Kind, Place};
use niwoe_folder::worker::Done;
use niwoe_folder::{Entry, Failure};
use niwoe_i18n::t;
use niwoe_scene::kit::Rect;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use tokio::sync::oneshot;

use super::app::{Action, App};
use super::ask::Asking;
use super::card::{Button, Card, Input};
use super::context::{self, Lies};
use super::errand::{in_thread, Got};
use super::layout::Target;
use super::work::Errand;
use super::Ui;
use crate::net::devices::{self, Device};
use crate::net::gvfs::{self, Ask, Asker, Login};
use crate::net::known::{self, Known};
use crate::net::{self, disks, find, Address, Server};
use crate::ops::Secret;

/// The types of what a list of the network holds.
pub use niwoe_folder::icons::{SERVER, SHARE};
/// So often a connection under way looks whether it is still wanted.
const STEP: Duration = Duration::from_millis(200);

/// What is known of places beside the mounted ones.
#[derive(Default)]
pub struct Near {
    /// What the worker found.
    pub mounted: Vec<Place>,
    pub known: Vec<Known>,
    pub devices: Vec<Device>,
    /// Names of the servers found, for their addresses.
    pub names: Vec<(PathBuf, String)>,
}

/// The answer a card of a connection gives.
pub enum Answer {
    Login(oneshot::Sender<Option<Login>>),
    Go(oneshot::Sender<bool>),
    Unlock(oneshot::Sender<Option<Secret>>),
}

impl Answer {
    pub fn give(self, button: Button, card: &Card) {
        let go = button == Button::Go;
        match self {
            Answer::Go(reply) => drop(reply.send(go)),
            Answer::Unlock(reply) => {
                let word = go.then(|| Secret(card.typed(0).to_owned()));
                let _ = reply.send(word);
            }
            Answer::Login(reply) => {
                let login = go.then(|| Login {
                    user: card.typed(0).to_owned(),
                    password: Secret(card.typed(1).to_owned()),
                    keep: card.switched(0),
                    guest: card.switched(1),
                });
                let _ = reply.send(login);
            }
        }
    }
}

impl App {
    /// The places at the left: the mounted ones, the known shares and what
    /// is plugged in.
    pub fn join_places(&mut self) {
        let mut places = self.near.mounted.clone();
        for place in places.iter_mut().filter(|p| p.kind == Kind::Share) {
            if let Some(address) = net::of_open(&place.path) {
                place.label = self.label(&address);
            }
        }
        known::join(&mut places, &self.near.known);
        devices::join(&mut places, &self.near.devices);
        if self.places != places && matches!(self.hover, Target::Place(_)) {
            // Another row lies under the pointer now.
            self.hover = Target::None;
        }
        self.places = places;
        self.rows = super::layout::rows(&self.places);
        self.arrange();
    }

    /// What `address` is called, with the name its server was found by.
    pub fn label(&self, address: &Address) -> String {
        let Address::Server(server) = address else {
            return address.label();
        };
        let mut shown = server.clone();
        let names = self.near.names.iter();
        let found = names.into_iter().find(|(path, _)| {
            let found = net::of_path(path);
            matches!(found, Some(Address::Server(s)) if s.host == server.host)
        });
        if let Some((_, name)) = found {
            shown.host.clone_from(name);
        }
        Address::Server(shown).label()
    }

    /// Where the steps are laid out: the text of the first one begins at
    /// the edge the files share.
    fn step_bar(&self) -> niwoe_scene::kit::Rect {
        let d = niwoe_tokens::FileDialog::DEFAULT;
        let lead = (d.switch_pad + d.crumb_pad) as f32;
        let bar = self.layout.path;
        niwoe_scene::kit::Rect::new(bar.x - lead, bar.y, bar.w + lead, bar.h)
    }

    /// The path of a folder; an open share is called as at the left.
    pub fn path_crumbs(&self) -> Vec<Crumb> {
        let dir = &self.browser.dir;
        let share = dir.ancestors().find_map(net::of_open);
        let share = share.map(|address| self.label(&address));
        crumbs_called(dir, &self.home, self.step_bar(), share)
    }

    pub fn browse(&mut self) -> Action {
        self.go(net::AROUND.into())
    }

    /// Whether the open folder is a list of the network.
    pub fn in_net(&self) -> bool {
        net::is_list(&self.browser.dir)
    }

    /// What a list of the network is called.
    pub fn net_name(&self, dir: &Path) -> Option<String> {
        if dir.to_str() == Some(net::AROUND) {
            return Some(t!("Network").into());
        }
        let server = net::server_of(dir)?;
        let named = self.near.names.iter().find(|(path, _)| path == dir);
        Some(named.map_or(server.host, |(_, name)| name.clone()))
    }

    pub fn net_crumbs(&self) -> Vec<Crumb> {
        let mut steps = vec![(t!("Network").into(), PathBuf::from(net::AROUND))];
        let dir = &self.browser.dir;
        if let (Some(name), Some(_)) = (self.net_name(dir), net::server_of(dir)) {
            steps.push((name.into(), dir.clone()));
        }
        niwoe_folder::crumbs::lay(steps, self.step_bar())
    }

    pub fn place_menu(&mut self, i: usize, at: (f32, f32)) -> Action {
        let Some(place) = self.places.get(i) else {
            return Action::Redraw;
        };
        let own = || {
            let known = self.near.known.iter();
            known
                .into_iter()
                .any(|k| k.own && k.address.path() == place.path)
        };
        let lies = match (place.kind, net::of_path(&place.path)) {
            (Kind::Share, Some(_)) => Lies::Known(own()),
            (_, Some(_)) => Lies::Known(false),
            (Kind::Bookmark, _) => Lies::Bookmark,
            (Kind::Device, _) => Lies::Drive,
            (Kind::Share, _) => {
                let mut known = self.near.known.iter();
                let open = net::of_open(&place.path);
                let new = open.is_some() && !known.any(|k| k.is_at(&place.path));
                Lies::Share(new)
            }
            _ => Lies::Fixed,
        };
        self.work.about = vec![place.path.clone()];
        self.open_context(context::for_place(lies), at)
    }

    /// The menu of "Durchsuchen", of a list's ground, or of what is in it.
    pub fn net_menu(&mut self, item: Option<PathBuf>, at: (f32, f32)) -> Action {
        let lies = match item {
            Some(_) => Lies::Found,
            None => Lies::Around,
        };
        self.work.about = vec![item.unwrap_or_else(|| net::AROUND.into())];
        self.open_context(context::for_place(lies), at)
    }

    // ---- the cards ----

    pub fn ask_server(&mut self) -> Action {
        let text = t!("smb://nas/photos or sftp://name@server").to_owned();
        let mut card = Card::new(t!("Connect to server").into(), text, t!("Connect"));
        card.inputs = vec![Input::new(t!("Address"), "")];
        card.switches = vec![(t!("Keep in the sidebar"), true, Rect::default())];
        self.show_card(card, Asking::Server)
    }

    /// What was typed as a server.
    pub fn server_typed(&mut self, card: &Card) -> Result<Action, String> {
        let Some(address) = net::parse(card.typed(0)) else {
            return Err(t!("This is no address of a server.").into());
        };
        let keep = card.switched(0);
        let path = address.path();
        if net::is_list(&path) {
            if keep {
                return Ok(Action::Do(Errand::KeepOpen(address)));
            }
            return Ok(self.go(path));
        }
        Ok(Action::Do(Errand::Connect(address, keep)))
    }

    pub fn ask_near(&mut self, name: &str, ask: Ask) {
        let title = t!("Log in to “{name}”", name = name);
        let (mut card, answer) = match ask {
            Ask::Login {
                user,
                wrong,
                can_keep,
                guest,
                reply,
            } => {
                let mut card = Card::new(title, String::new(), t!("Connect"));
                let has_user = !user.is_empty();
                card.inputs = vec![
                    Input::new(t!("User name"), &user),
                    Input::secret(t!("Password")),
                ];
                card.on = usize::from(has_user);
                if can_keep {
                    let label = t!("Remember the password");
                    card.switches.push((label, true, Rect::default()));
                }
                if can_keep && guest {
                    let label = t!("As a guest, without a password");
                    card.switches.push((label, false, Rect::default()));
                }
                if wrong {
                    card.problem = t!("Wrong name or password").into();
                }
                (card, Answer::Login(reply))
            }
            Ask::Choose { text, reply } => {
                let title = t!("Question from “{name}”", name = name);
                (Card::new(title, text, t!("Continue")), Answer::Go(reply))
            }
            Ask::Unlock { wrong, reply } => {
                let title = t!("“{name}” is locked", name = name);
                let mut card = Card::new(title, String::new(), t!("Open"));
                card.inputs = vec![Input::secret(t!("Password"))];
                if wrong {
                    card.problem = t!("Wrong password").into();
                }
                (card, Answer::Unlock(reply))
            }
        };
        card.sudden = true;
        self.show_card(card, Asking::Near(answer));
    }
}

/// An entry of a list of the network.
pub fn entry(name: &str, kind: &str, mime: &str, address: &Address) -> Entry {
    Entry {
        theme: None,
        name: name.into(),
        key: name.to_lowercase().into(),
        dir: true,
        size: 0,
        mtime: 0,
        mime: Arc::from(mime),
        kind: Arc::from(kind),
        hidden: false,
        filters: u64::MAX,
        date: "".into(),
        amount: kind.into(),
        chosen: false,
        // Its address is all there is of a path.
        from: Some(Arc::from(Path::new(""))),
        place: "".into(),
        hit: None,
        used: 0,
        stored: Some(address.text().into()),
        more: Default::default(),
    }
}

/// The name shown for `address` where it is being connected.
fn called(app: &App, address: &Address) -> String {
    let path = address.path();
    let place = app.places.iter().find(|p| p.path == path);
    place.map_or_else(|| app.label(address), |p| p.label.clone())
}

fn asker(got: &Sender<Got>, name: &str) -> Asker {
    let (got, name) = (got.clone(), name.to_owned());
    Box::new(move |ask| drop(got.send(Got::Near(name.clone(), ask))))
}

/// `work`, unless the user stops it; that has no reason to tell.
async fn unless<T>(
    stop: Arc<AtomicBool>,
    work: impl std::future::Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let stopped = async {
        while !stop.load(Ordering::Relaxed) {
            tokio::time::sleep(STEP).await;
        }
    };
    tokio::select! {
        done = work => done,
        () = stopped => Err(String::new()),
    }
}

/// `work` that waits for a server and cannot be stopped: nobody has to
/// wait for it with it.
async fn aside<T: Send + 'static>(work: impl FnOnce() -> T + Send + 'static) -> Result<T, String> {
    let (say, said) = oneshot::channel();
    in_thread("aside", move || drop(say.send(work())));
    said.await.map_err(|e| e.to_string())
}

async fn open(address: &Address, ask: Asker) -> Result<PathBuf, String> {
    match address {
        Address::Fstab(folder) => {
            let own = folder.clone();
            aside(move || gvfs::fstab("mount", &own)).await??;
            Ok(folder.clone())
        }
        Address::Disk(node) => match disks::open(node, &ask).await {
            Ok(folder) => folder.ok_or_else(String::new),
            Err(e) => Err(gvfs::said(&e)),
        },
        _ => match gvfs::connect(address, ask).await? {
            Some(folder) => Ok(folder),
            None => Ok(address.path()),
        },
    }
}

async fn shares_of(server: Server, ask: Asker) -> Result<Vec<Entry>, String> {
    gvfs::connect(&Address::Server(server.clone()), ask).await?;
    let shares = aside(move || gvfs::shares(&server)).await??;
    let entries = shares.iter().map(|address| {
        let name = match address {
            Address::Server(s) => s.share.as_str(),
            _ => "",
        };
        entry(name, t!("Share##network"), SHARE, address)
    });
    Ok(entries.collect())
}

async fn servers() -> Vec<Entry> {
    let found = find::servers().await;
    let entries = found.iter().map(|f| {
        let kind = match &f.address {
            Address::Server(s) if s.ssh => t!("SSH server"),
            _ => t!("Server"),
        };
        entry(&f.name, kind, SERVER, &f.address)
    });
    entries.collect()
}

impl Ui {
    pub(super) fn follow_devices(&self) {
        let got = self.got.clone();
        in_thread("devices", move || {
            let tell = |devices| got.send(Got::Devices(devices)).is_ok();
            if let Err(e) = block_on(devices::follow(tell)) {
                tracing::info!("devices: {e}");
            }
        });
    }

    /// Fill a list of the network.
    pub(super) fn read_net(&mut self, generation: u64) {
        let dir = self.app.browser.dir.clone();
        let name = self.app.net_name(&dir).unwrap_or_default();
        let (got, ask) = (self.got.clone(), asker(&self.got, &name));
        let half = self.app.id;
        in_thread("network", move || {
            let work = async {
                Ok(match net::server_of(&dir) {
                    Some(server) => shares_of(server, ask).await,
                    None => Ok(servers().await),
                })
            };
            let list = block_on(work).unwrap_or_else(|e| Err(e.to_string()));
            let _ = got.send(Got::Listed(half, generation, list));
        });
    }

    pub(super) fn net_listed(
        &mut self,
        half: u32,
        generation: u64,
        list: Result<Vec<Entry>, String>,
    ) {
        let (entries, error) = match list {
            Ok(entries) => (entries, None),
            Err(why) if why.is_empty() => (Vec::new(), Some(t!("Not logged in").to_owned())),
            Err(why) => (Vec::new(), Some(why)),
        };
        let dir = match &self.app.other {
            Some(other) if other.id == half => &other.browser.dir,
            _ if self.app.id == half => &self.app.browser.dir,
            _ => return,
        };
        if dir.to_str() == Some(net::AROUND) {
            let names = entries.iter();
            let names = names.map(|e| (e.path_in(Path::new("")), e.name.to_string()));
            self.app.near.names = names.collect();
            self.app.join_places();
        }
        self.done(Done::Listed {
            window: half,
            generation,
            entries,
            last: true,
            error: error.map(Failure::Other),
            seen: None,
        });
    }

    pub(super) fn connect(&mut self, address: Address, keep: bool) {
        let name = called(&self.app, &address);
        self.tasks += 1;
        let id = self.tasks;
        let stop = self.app.reaching(id, &name);
        let (got, ask) = (self.got.clone(), asker(&self.got, &name));
        in_thread("connect", move || {
            let work = async { Ok(unless(stop, open(&address, ask)).await) };
            let folder = block_on(work).unwrap_or_else(|e| Err(e.to_string()));
            let _ = got.send(Got::Connected(id, name, keep.then_some(address), folder));
        });
    }

    pub(super) fn connected(
        &mut self,
        id: u32,
        name: &str,
        keep: Option<Address>,
        folder: Result<PathBuf, String>,
    ) {
        let action = self.app.reached(id);
        self.apply(action, None);
        match folder {
            Ok(folder) => {
                if let Some(address) = keep {
                    self.keep(&address, true);
                }
                self.read_places();
                let action = self.app.go(folder);
                self.apply(action, None);
            }
            Err(why) if why.is_empty() => {}
            Err(why) => {
                let title = t!("No connection to “{name}”", name = name);
                let mut card = Card::told(title, why);
                card.sudden = true;
                self.app.show_card(card, Asking::Told);
            }
        }
    }

    /// Put a server at the left, or take it away.
    pub(super) fn keep(&mut self, address: &Address, on: bool) {
        if let Err(e) = known::keep(&config_home(), address, &self.app.label(address), on) {
            let _ = self.got.send(Got::Failed(e.to_string()));
        }
        self.read_places();
    }

    pub(super) fn read_known(&mut self) {
        self.app.near.known = known::read(&config_home());
    }

    /// Let go of the share, phone or drive open at `folder`.
    pub(super) fn let_go(&mut self, folder: PathBuf) {
        // Whoever stands in it goes home first.
        for id in [Some(self.app.id), self.app.other.as_ref().map(|o| o.id)] {
            let leave = |ui: &mut Ui| {
                if ui.app.browser.dir.starts_with(&folder) {
                    ui.app.go(ui.app.home.clone());
                    ui.read();
                }
            };
            if let Some(id) = id {
                self.in_half(id, leave);
            }
        }
        self.redraw();
        let got = self.got.clone();
        in_thread("let-go", move || {
            let done = if folder.parent().is_some_and(|p| p.ends_with("gvfs")) {
                let work = async { Ok(gvfs::disconnect(folder.clone()).await) };
                let done = block_on(work).unwrap_or_else(|e| Err(e.to_string()));
                done.map(|()| t!("Disconnected"))
            } else {
                let table = std::fs::read_to_string("/proc/self/mountinfo").unwrap_or_default();
                match disks::node_of(&folder, &table).filter(|n| n.starts_with("/dev")) {
                    Some(node) => block_on(disks::eject(&node))
                        .map(|()| t!("Can be unplugged now"))
                        .map_err(|e| gvfs::said(&e)),
                    None => gvfs::fstab("umount", &folder).map(|()| t!("Disconnected")),
                }
            };
            let _ = got.send(match done {
                Ok(told) => Got::LetGo(told),
                Err(why) => Got::Failed(why),
            });
        });
    }
}

/// Where the GTK bookmarks are.
fn config_home() -> PathBuf {
    let niwoe = niwoe_config::config_directory();
    niwoe.parent().unwrap_or(&niwoe).to_owned()
}
