use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Arc, Mutex};

use smithay_client_toolkit::reexports::calloop::channel as cchannel;
use tracing::{debug, error, info, warn};
use zbus::object_server::SignalEmitter;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{connection::Builder, fdo, interface, Connection, Proxy};

const SERVICE_NAME: &str = "org.kde.StatusNotifierWatcher";
const OBJECT_PATH: &str = "/StatusNotifierWatcher";
/// Where an item registered by its bus name alone lives.
pub(crate) const ITEM_PATH: &str = "/StatusNotifierItem";

type DbusMenuProperties = std::collections::HashMap<String, OwnedValue>;
type DbusMenuLayoutNode = (i32, DbusMenuProperties, Vec<OwnedValue>);

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatusNotifierItem {
    /// The bus name the item is reached at.
    pub service: String,
    /// The item's object path on that connection.
    pub path: String,
    pub title: Option<String>,
    /// The application's own name for the item (`Id`).
    pub id: Option<String>,
    pub icon_name: Option<String>,
    /// The raster icon (`IconPixmap`), for items without a themed one.
    pub icon_pixmap: Option<Arc<crate::status_notifier_icon::TrayPixmap>>,
    pub menu_path: Option<String>,
    /// The item only has a menu: a left click opens it (`ItemIsMenu`).
    pub item_is_menu: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DbusEvent {
    ItemsChanged(Vec<StatusNotifierItem>),
    MenuLayout(StatusNotifierMenuState),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct StatusNotifierMenuState {
    pub service: String,
    /// The item's name for the menu's head, see [`StatusNotifierItem::name`].
    pub title: String,
    pub menu_path: String,
    pub point: ActivationPoint,
    pub menu: DbusMenu,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DbusMenu {
    revision: u32,
    root_id: i32,
    items: Vec<DbusMenuItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DbusMenuItem {
    id: i32,
    label: String,
    enabled: bool,
    kind: DbusMenuItemKind,
    children: Vec<DbusMenuItem>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct DbusMenuEntry {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    pub separator: bool,
    pub depth: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum DbusMenuItemKind {
    Standard,
    Separator,
}

impl DbusMenu {
    pub(crate) fn visible_item_count(&self) -> usize {
        self.items.iter().map(DbusMenuItem::subtree_count).sum()
    }

    pub(crate) fn actionable_item_count(&self) -> usize {
        self.items.iter().map(DbusMenuItem::actionable_count).sum()
    }

    pub(crate) fn first_item_label(&self) -> Option<&str> {
        self.items.iter().find_map(DbusMenuItem::first_label)
    }

    pub(crate) fn display_entries(&self) -> Vec<DbusMenuEntry> {
        let mut entries = Vec::new();
        for item in &self.items {
            item.push_display_entries(0, &mut entries);
        }
        entries
    }
}

impl DbusMenuItem {
    fn subtree_count(&self) -> usize {
        1 + self
            .children
            .iter()
            .map(DbusMenuItem::subtree_count)
            .sum::<usize>()
    }

    fn actionable_count(&self) -> usize {
        let self_count = usize::from(self.enabled && self.kind == DbusMenuItemKind::Standard);
        self_count
            + self
                .children
                .iter()
                .map(DbusMenuItem::actionable_count)
                .sum::<usize>()
    }

    fn first_label(&self) -> Option<&str> {
        if !self.label.is_empty() {
            return Some(self.label.as_str());
        }
        self.children.iter().find_map(DbusMenuItem::first_label)
    }

    fn push_display_entries(&self, depth: usize, entries: &mut Vec<DbusMenuEntry>) {
        entries.push(DbusMenuEntry {
            id: self.id,
            label: self.label.clone(),
            enabled: self.enabled,
            separator: self.kind == DbusMenuItemKind::Separator,
            depth,
        });
        for child in &self.children {
            child.push_display_entries(depth + 1, entries);
        }
    }
}

impl StatusNotifierItem {
    /// Bus name and path in one string, to tell items apart.
    pub(crate) fn key(&self) -> String {
        format!("{}{}", self.service, self.path)
    }

    /// What to call the item: its `Title`, else its `Id`, else the last
    /// part of the path it registered (Ayatana: `nm_applet`), else the
    /// last part of a well-known bus name. Never a unique bus name such
    /// as `:1.20`, which means nothing to the user.
    pub(crate) fn name(&self) -> Option<&str> {
        fn given(value: &Option<String>) -> Option<&str> {
            value
                .as_deref()
                .map(str::trim)
                .filter(|value| !value.is_empty())
        }
        given(&self.title)
            .or_else(|| given(&self.id))
            .or_else(|| {
                (self.path != ITEM_PATH)
                    .then(|| self.path.rsplit('/').next())
                    .flatten()
            })
            .or_else(|| {
                (!self.service.starts_with(':'))
                    .then(|| self.service.rsplit('.').next())
                    .flatten()
            })
            .filter(|name| !name.is_empty())
    }
}

/// Where a registered item lives, and the id the watcher lists it under.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Registration {
    pub id: String,
    pub bus: String,
    pub path: String,
}

/// Read the argument of `RegisterStatusNotifierItem`. By the watcher
/// convention a bus name means the item at [`ITEM_PATH`] on that name; an
/// object path (Ayatana/libappindicator: `/org/ayatana/NotificationItem/x`)
/// means the item at that path on the caller's own connection, listed as
/// `<caller><path>` like other watchers do; `<bus>/<path>` names both.
pub(crate) fn parse_registration(arg: &str, sender: Option<&str>) -> Option<Registration> {
    let arg = arg.trim();
    let (bus, path) = match arg.find('/') {
        None => (arg, ITEM_PATH),
        Some(0) => (sender?, arg),
        Some(slash) => arg.split_at(slash),
    };
    if bus.is_empty() || zbus::zvariant::ObjectPath::try_from(path).is_err() {
        return None;
    }
    let id = if arg.starts_with('/') {
        format!("{bus}{path}")
    } else {
        arg.to_string()
    };
    Some(Registration {
        id,
        bus: bus.to_string(),
        path: path.to_string(),
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct ActivationPoint {
    pub x: i32,
    pub y: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ActivationKind {
    Activate,
    SecondaryActivate,
    ContextMenu,
}

impl ActivationKind {
    fn method_name(self) -> &'static str {
        match self {
            ActivationKind::Activate => "Activate",
            ActivationKind::SecondaryActivate => "SecondaryActivate",
            ActivationKind::ContextMenu => "ContextMenu",
        }
    }

    fn log_name(self) -> &'static str {
        match self {
            ActivationKind::Activate => "activate",
            ActivationKind::SecondaryActivate => "secondary-activate",
            ActivationKind::ContextMenu => "context-menu",
        }
    }
}

#[derive(Default)]
struct WatcherState {
    /// Registered items by their id (see [`parse_registration`]).
    items: BTreeMap<String, StatusNotifierItem>,
    /// The unique bus name that registered each item, by id.
    owners: BTreeMap<String, String>,
    hosts: BTreeSet<String>,
}

impl WatcherState {
    /// Drop what a bus name that left the bus had registered or served;
    /// returns the ids of the removed items.
    fn remove_vanished(&mut self, name: &str) -> Vec<String> {
        let gone: Vec<String> = self
            .items
            .iter()
            .filter(|(id, item)| {
                item.service == name || self.owners.get(*id).is_some_and(|o| o == name)
            })
            .map(|(id, _)| id.clone())
            .collect();
        for id in &gone {
            self.items.remove(id);
            self.owners.remove(id);
        }
        self.hosts.remove(name);
        gone
    }
}

struct StatusNotifierWatcher {
    state: Arc<Mutex<WatcherState>>,
    tx: cchannel::Sender<DbusEvent>,
}

#[interface(name = "org.kde.StatusNotifierWatcher")]
impl StatusNotifierWatcher {
    async fn register_status_notifier_item(
        &self,
        #[zbus(connection)] connection: &Connection,
        #[zbus(header)] header: zbus::message::Header<'_>,
        #[zbus(signal_emitter)] emitter: SignalEmitter<'_>,
        service: String,
    ) -> fdo::Result<()> {
        let sender = header.sender().map(|s| s.to_string());
        let Some(registration) = parse_registration(&service, sender.as_deref()) else {
            return Err(fdo::Error::InvalidArgs(format!(
                "not a notifier service or path: {service:?}"
            )));
        };
        let item = resolve_item_details(connection, &registration.bus, &registration.path).await;
        let id = registration.id;
        let items = {
            let mut state = self.state.lock().expect("status notifier state lock");
            state.items.insert(id.clone(), item.clone());
            if let Some(sender) = sender {
                state.owners.insert(id.clone(), sender);
            }
            snapshot_items(&state)
        };
        let _ = Self::status_notifier_item_registered(&emitter, &id).await;
        info!(
            id = %id,
            title = item.title.as_deref().unwrap_or(""),
            icon_name = item.icon_name.as_deref().unwrap_or(""),
            "status-notifier: item registered"
        );
        self.send_items(items);
        Ok(())
    }

    async fn register_status_notifier_host(&self, service: String) -> fdo::Result<()> {
        let service = normalize_service(service);
        if service.is_empty() {
            return Err(fdo::Error::InvalidArgs("empty notifier host".to_string()));
        }
        let mut state = self.state.lock().expect("status notifier state lock");
        state.hosts.insert(service.clone());
        info!(service = %service, "status-notifier: host registered");
        Ok(())
    }

    #[zbus(property)]
    async fn registered_status_notifier_items(&self) -> Vec<String> {
        let state = self.state.lock().expect("status notifier state lock");
        state.items.keys().cloned().collect()
    }

    #[zbus(property)]
    async fn is_status_notifier_host_registered(&self) -> bool {
        true
    }

    #[zbus(property)]
    async fn protocol_version(&self) -> i32 {
        0
    }

    #[zbus(signal)]
    async fn status_notifier_item_registered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn status_notifier_item_unregistered(
        emitter: &SignalEmitter<'_>,
        service: &str,
    ) -> zbus::Result<()>;
}

impl StatusNotifierWatcher {
    fn send_items(&self, items: Vec<StatusNotifierItem>) {
        if let Err(e) = self.tx.send(DbusEvent::ItemsChanged(items)) {
            warn!(error = ?e, "status-notifier: main loop channel closed; dropping update");
        }
    }
}

pub(crate) struct StatusNotifierSource {
    pub rx: cchannel::Channel<DbusEvent>,
    pub tx: cchannel::Sender<DbusEvent>,
}

pub fn spawn() -> std::io::Result<StatusNotifierSource> {
    let (tx, rx) = cchannel::channel::<DbusEvent>();
    let watcher_tx = tx.clone();
    std::thread::Builder::new()
        .name("status-notifier-dbus".to_string())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    error!(error = %e, "status-notifier: tokio runtime build failed; watcher disabled");
                    return;
                }
            };
            crate::dbus_retry::keep_serving("status-notifier", SERVICE_NAME, &rt, || {
                run(watcher_tx.clone())
            });
        })?;
    Ok(StatusNotifierSource { rx, tx })
}

/// Left click. An item that is only a menu (`ItemIsMenu`), or that
/// answers `Activate` as unknown (Ayatana/libappindicator items such as
/// nm-applet), opens its menu like a right click, as other trays do.
pub(crate) fn activate_item(
    item: StatusNotifierItem,
    point: ActivationPoint,
    tx: Option<cchannel::Sender<DbusEvent>>,
) {
    if item.item_is_menu {
        debug!(service = %item.service, "status-notifier: item is a menu; opening it");
        context_menu_item(item, point, tx);
        return;
    }
    forward_item_activation(item, point, ActivationKind::Activate, tx);
}

pub(crate) fn secondary_activate_item(item: StatusNotifierItem, point: ActivationPoint) {
    forward_item_activation(item, point, ActivationKind::SecondaryActivate, None);
}

/// Whether a D-Bus error says the item does not offer the method, as
/// opposed to a call that failed.
fn method_unsupported(error_name: &str) -> bool {
    matches!(
        error_name,
        "org.freedesktop.DBus.Error.UnknownMethod" | "org.freedesktop.DBus.Error.NotSupported"
    )
}

pub(crate) fn activate_menu_item(service: String, menu_path: String, item_id: i32) {
    let builder = std::thread::Builder::new().name("status-notifier-dbusmenu-event".to_string());
    if let Err(e) = builder.spawn(move || {
        let rt = match tokio::runtime::Builder::new_current_thread().enable_all().build() {
            Ok(rt) => rt,
            Err(e) => {
                error!(error = %e, service = %service, menu_path = %menu_path, item_id, "status-notifier: dbusmenu event runtime build failed");
                return;
            }
        };
        rt.block_on(async move {
            match send_dbus_menu_event(&service, &menu_path, item_id).await {
                Ok(()) => info!(service = %service, menu_path = %menu_path, item_id, "status-notifier: dbusmenu clicked event sent"),
                Err(e) => warn!(error = %e, service = %service, menu_path = %menu_path, item_id, "status-notifier: dbusmenu clicked event failed"),
            }
        });
    }) {
        warn!(error = %e, "status-notifier: dbusmenu event thread spawn failed");
    }
}

pub(crate) fn context_menu_item(
    item: StatusNotifierItem,
    point: ActivationPoint,
    tx: Option<cchannel::Sender<DbusEvent>>,
) {
    let service = item.service.clone();
    let title = item.name().unwrap_or_default().to_string();
    let menu_path = item.menu_path.clone();
    forward_item_activation(item, point, ActivationKind::ContextMenu, None);
    if let Some(menu_path) = menu_path {
        inspect_dbus_menu(service, title, menu_path, point, tx);
    }
}

include!("status_notifier/activation_and_menu.rs");

#[cfg(test)]
#[path = "status_notifier_tests.rs"]
mod tests;
