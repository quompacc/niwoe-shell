// dbus side of the notification daemon: bind the well-known service name
// `org.freedesktop.Notifications` on the session bus and implement the
// freedesktop spec methods. Incoming Notify/CloseNotification requests
// are forwarded as `DbusEvent`s into a calloop channel so the shell's
// calloop-based main loop can react.
//
// The dbus side runs on its own OS thread with a current-thread tokio
// runtime — that's the smallest async footprint that zbus v5 will
// accept. The main loop itself stays purely calloop-driven.
//
// Notify (with actions and the image hints), CloseNotification,
// GetCapabilities, GetServerInformation, and the signals
// NotificationClosed and ActionInvoked. The main loop hands signals back
// through [`Link`]; they go to the sender of the notification only.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use smithay_client_toolkit::reexports::calloop::channel as cchannel;
use tracing::{error, info, warn};
use zbus::{connection::Builder, fdo, interface, message::Header, zvariant::OwnedValue};

use tokio::sync::mpsc;

use super::intake::{
    parse_actions, sanitize_text, SenderTracker, MAX_APP_BYTES, MAX_BODY_BYTES, MAX_SUMMARY_BYTES,
};
use super::state::{expires_in_from_timeout, Notification, Signal, Urgency};

const SERVICE_NAME: &str = "org.freedesktop.Notifications";
const OBJECT_PATH: &str = "/org/freedesktop/Notifications";

/// Messages crossing from the dbus thread into the calloop main loop.
pub enum DbusEvent {
    /// A `Notify` call has produced a fully-formed [`Notification`]; the
    /// main loop should queue + render it.
    Notify(Notification),
    /// `CloseNotification(id)` — main loop should find and dismiss the
    /// popup if it is still on screen.
    Close(u32),
}

/// The main loop's way back: signals for the senders, and notices of
/// the shell itself whose picture is decoded off the main loop.
#[derive(Clone)]
pub struct Link {
    local: cchannel::Sender<DbusEvent>,
    signals: mpsc::UnboundedSender<Signal>,
}

impl Link {
    pub fn signal(&self, signal: Signal) {
        if self.signals.send(signal).is_err() {
            warn!("notifications: dbus thread gone; signal dropped");
        }
    }

    /// Show `notice` once the picture of `file` is decoded, on a worker
    /// thread; without a picture when it cannot be read.
    pub fn notice_with_picture(&self, mut notice: Notification, file: std::path::PathBuf) {
        let local = self.local.clone();
        let spawned = std::thread::Builder::new()
            .name("notice-picture".into())
            .spawn(move || {
                notice.image = super::preview::from_file(&file).map(Arc::new);
                let _ = local.send(DbusEvent::Notify(notice));
            });
        if let Err(error) = spawned {
            warn!(%error, "notifications: no worker for the picture");
        }
    }
}

struct NotificationsService {
    /// Monotonic ID counter. 0 is reserved by the spec as "not a valid
    /// id"; we start at 1. If a caller passes a non-zero replaces_id we
    /// reuse it instead of allocating a new one.
    next_id: Arc<AtomicU32>,
    tx: cchannel::Sender<DbusEvent>,
    /// Who created which id; only that sender may replace it, and only it
    /// hears the signals of that id.
    senders: Arc<Mutex<SenderTracker>>,
}

#[interface(name = "org.freedesktop.Notifications")]
impl NotificationsService {
    /// Spec method: <https://specifications.freedesktop.org/notification-spec/notification-spec-latest.html#command-notify>
    #[allow(clippy::too_many_arguments)]
    async fn notify(
        &self,
        app_name: String,
        replaces_id: u32,
        _app_icon: String,
        summary: String,
        body: String,
        actions: Vec<String>,
        hints: HashMap<String, OwnedValue>,
        expire_timeout: i32,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<u32> {
        let sender = header.sender().map(|name| name.as_str().to_owned());
        let id = {
            let mut senders = self.senders.lock().unwrap_or_else(|e| e.into_inner());
            let id = if replaces_id != 0 && senders.may_replace(replaces_id, sender.as_deref()) {
                replaces_id
            } else {
                self.next_id.fetch_add(1, Ordering::Relaxed)
            };
            senders.record(id, sender.as_deref());
            id
        };
        let urgency = hints
            .get("urgency")
            .and_then(|v| u8::try_from(v).ok())
            .map(Urgency::from_byte)
            .unwrap_or_default();

        let (actions, default_action) =
            parse_actions(&actions, niwoe_tokens::Notifications::DEFAULT.max_actions);
        let notif = Notification {
            id,
            app: sanitize_text(&app_name, MAX_APP_BYTES, false),
            title: sanitize_text(&summary, MAX_SUMMARY_BYTES, false),
            body: sanitize_text(&body, MAX_BODY_BYTES, true),
            urgency,
            created_at: Instant::now(),
            expires_in: expires_in_from_timeout(expire_timeout),
            actions,
            default_action,
            // Decoded here, on the D-Bus thread, never in the main loop.
            image: super::preview::from_hints(&hints).map(Arc::new),
            file: None,
        };

        if let Err(e) = self.tx.send(DbusEvent::Notify(notif)) {
            warn!(error = ?e, "notifications: main loop channel closed; dropping");
            // Still return Ok with the id — the spec says the id is just
            // an opaque handle; the caller can't tell whether we'll
            // actually render it.
        }
        Ok(id)
    }

    /// Spec method: <https://specifications.freedesktop.org/notification-spec/notification-spec-latest.html#command-close-notification>
    async fn close_notification(
        &self,
        id: u32,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<()> {
        let sender = header.sender().map(|name| name.as_str().to_owned());
        let own = {
            let senders = self.senders.lock().unwrap_or_else(|e| e.into_inner());
            senders.may_replace(id, sender.as_deref())
        };
        if !own {
            return Ok(());
        }
        if let Err(e) = self.tx.send(DbusEvent::Close(id)) {
            warn!(error = ?e, id, "notifications: main loop channel closed during Close");
        }
        Ok(())
    }

    /// Spec method: <https://specifications.freedesktop.org/notification-spec/notification-spec-latest.html#command-get-capabilities>
    /// Multi-line body, action buttons, pictures (`image-data`,
    /// `image-path`). No markup, no icon themes for `app_icon`.
    async fn get_capabilities(&self) -> fdo::Result<Vec<String>> {
        Ok(vec!["body".into(), "actions".into(), "icon-static".into()])
    }

    /// Spec method: <https://specifications.freedesktop.org/notification-spec/notification-spec-latest.html#command-get-server-information>
    async fn get_server_information(&self) -> fdo::Result<(String, String, String, String)> {
        Ok((
            "niwoe-shell".to_string(),
            "NIWOE Desktop".to_string(),
            env!("CARGO_PKG_VERSION").to_string(),
            // Spec version we target — 1.2 is the current stable.
            "1.2".to_string(),
        ))
    }
}

/// Spawn the notification daemon on its own OS thread with a
/// current-thread tokio runtime. Returns the calloop `Channel` end the
/// main loop should register; the matching `Sender` is moved into the
/// dbus thread.
pub fn spawn() -> std::io::Result<(cchannel::Channel<DbusEvent>, Link)> {
    let (tx, rx) = cchannel::channel::<DbusEvent>();
    let (signals, outgoing) = mpsc::unbounded_channel();
    let link = Link {
        local: tx.clone(),
        signals,
    };
    let outgoing = Arc::new(tokio::sync::Mutex::new(outgoing));
    std::thread::Builder::new()
        .name("notifications-dbus".to_string())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(rt) => rt,
                Err(e) => {
                    error!(error = %e, "notifications: tokio runtime build failed; daemon disabled");
                    return;
                }
            };
            // Ids stay unique across a reconnect: a reused id would replace
            // an older entry in the history.
            let next_id = Arc::new(AtomicU32::new(1));
            crate::dbus_retry::keep_serving("notifications", SERVICE_NAME, &rt, || {
                run(tx.clone(), next_id.clone(), outgoing.clone())
            });
        })?;
    Ok((rx, link))
}

/// Take the name and serve until it is lost.
async fn run(
    tx: cchannel::Sender<DbusEvent>,
    next_id: Arc<AtomicU32>,
    outgoing: Arc<tokio::sync::Mutex<mpsc::UnboundedReceiver<Signal>>>,
) -> zbus::Result<()> {
    let senders = Arc::new(Mutex::new(SenderTracker::default()));
    let service = NotificationsService {
        next_id,
        tx,
        senders: senders.clone(),
    };
    let conn = crate::dbus_retry::request_names(Builder::session()?)
        .name(SERVICE_NAME)?
        .serve_at(OBJECT_PATH, service)?
        .build()
        .await?;
    info!(
        service = SERVICE_NAME,
        path = OBJECT_PATH,
        "notifications: dbus daemon ready"
    );
    let mut outgoing = outgoing.lock().await;
    tokio::select! {
        lost = crate::dbus_retry::until_name_lost(&conn, SERVICE_NAME) => lost,
        () = send_signals(&conn, &mut outgoing, &senders) => Ok(()),
    }
}

/// Emit what the main loop hands over, each to the sender of its id.
async fn send_signals(
    conn: &zbus::Connection,
    outgoing: &mut mpsc::UnboundedReceiver<Signal>,
    senders: &Mutex<SenderTracker>,
) {
    while let Some(signal) = outgoing.recv().await {
        let id = match &signal {
            Signal::ActionInvoked(id, _) | Signal::Closed(id, _) => *id,
        };
        let owner = senders
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .owner(id)
            .map(str::to_owned);
        let Some(owner) = owner else {
            continue;
        };
        let sent = match &signal {
            Signal::ActionInvoked(id, key) => {
                conn.emit_signal(
                    Some(owner.as_str()),
                    OBJECT_PATH,
                    SERVICE_NAME,
                    "ActionInvoked",
                    &(*id, key.as_str()),
                )
                .await
            }
            Signal::Closed(id, reason) => {
                conn.emit_signal(
                    Some(owner.as_str()),
                    OBJECT_PATH,
                    SERVICE_NAME,
                    "NotificationClosed",
                    &(*id, *reason as u32),
                )
                .await
            }
        };
        if let Err(error) = sent {
            warn!(%error, id, "notifications: signal not sent");
        }
    }
}
