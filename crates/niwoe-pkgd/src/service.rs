//! `org.niwoe.Packages1` on the system bus.
//!
//! Every method that acts asks polkit first, with the caller's unique bus
//! name as subject (never its PID, which could be reused). One operation at
//! a time: a second caller gets `busy` before polkit is asked. Progress,
//! log lines and the end go out as signals; `GetState` tells a client that
//! comes back (a restarted shell) what is running.

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::{mpsc, oneshot};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::Value;
use zbus::{fdo, interface, proxy, Connection};

use crate::activity::Activity;
use crate::job::{Job, Operation, Outcome, Sink, Snapshots, Tools};
use crate::names;
use crate::runner::Control;
use crate::track::Phase;

pub const BUS_NAME: &str = "org.niwoe.Packages1";
pub const PATH: &str = "/org/niwoe/Packages1";

pub const ACTION_REFRESH: &str = "org.niwoe.packages.refresh";
pub const ACTION_UPDATE: &str = "org.niwoe.packages.update";
/// Stopping what another program started.
pub const ACTION_CANCEL: &str = "org.niwoe.packages.cancel";
pub const ACTION_INSTALL: &str = "org.niwoe.packages.install";
pub const ACTION_REMOVE: &str = "org.niwoe.packages.remove";
pub const ACTION_ROLLBACK: &str = "org.niwoe.packages.rollback";

/// The service quits after this long without calls or work; D-Bus starts
/// it again on the next call.
pub const IDLE_EXIT: Duration = Duration::from_secs(60);

/// polkit's CheckAuthorization flag: the agent may ask for a password.
const ALLOW_USER_INTERACTION: u32 = 1;

/// Events waiting for the bus at most. Progress beyond this is dropped
/// (the next one follows soon); phases, log lines and the end wait.
pub const EVENT_QUEUE: usize = 1024;

/// The package names shown in polkit's message, cut to this many bytes.
const DETAIL_NAMES: usize = 200;

/// A lock that a panicking holder left behind is still used: the state it
/// guards is plain data and stays consistent between statements.
pub(crate) fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// polkit details for a change: the names (cut, with the count of the
/// rest) and how many. The actions' messages show them as `$(packages)`;
/// polkit fills that in before the dialog sees it.
pub fn polkit_details(names: &[String]) -> HashMap<&'static str, String> {
    let mut shown = String::new();
    let mut count = 0;
    for name in names {
        if !shown.is_empty() && shown.len() + name.len() + 2 > DETAIL_NAMES {
            break;
        }
        if !shown.is_empty() {
            shown.push_str(", ");
        }
        shown.push_str(name);
        count += 1;
    }
    if count < names.len() {
        shown.push_str(&format!(" … (+{})", names.len() - count));
    }
    HashMap::from([("packages", shown), ("count", names.len().to_string())])
}

#[proxy(
    interface = "org.freedesktop.PolicyKit1.Authority",
    default_service = "org.freedesktop.PolicyKit1",
    default_path = "/org/freedesktop/PolicyKit1/Authority"
)]
trait Authority {
    #[allow(clippy::type_complexity)]
    fn check_authorization(
        &self,
        subject: &(&str, HashMap<&str, Value<'_>>),
        action_id: &str,
        details: &HashMap<&str, &str>,
        flags: u32,
        cancellation_id: &str,
    ) -> zbus::Result<(bool, bool, HashMap<String, String>)>;
}

/// Asks polkit whether the sender of `header` may do `action`.
async fn authorize(
    conn: &Connection,
    header: &Header<'_>,
    action: &str,
    details: &HashMap<&str, String>,
) -> fdo::Result<()> {
    let sender = header
        .sender()
        .ok_or_else(|| fdo::Error::AccessDenied("no sender".into()))?;
    let subject_details = HashMap::from([("name", Value::from(sender.as_str()))]);
    let authority = AuthorityProxy::new(conn)
        .await
        .map_err(|e| fdo::Error::Failed(format!("polkit: {e}")))?;
    let details: HashMap<&str, &str> = details.iter().map(|(k, v)| (*k, v.as_str())).collect();
    let (authorized, _challenge, _) = authority
        .check_authorization(
            &("system-bus-name", subject_details),
            action,
            &details,
            ALLOW_USER_INTERACTION,
            "",
        )
        .await
        .map_err(|e| fdo::Error::Failed(format!("polkit: {e}")))?;
    tracing::info!(%sender, action, authorized, "polkit");
    if authorized {
        Ok(())
    } else {
        Err(fdo::Error::AccessDenied("not-authorized".into()))
    }
}

struct Running {
    /// Tells this operation from the next one (a cancel is for this one).
    id: u64,
    op: &'static str,
    action: &'static str,
    owner: String,
    phase: Phase,
    cancellable: bool,
    control: Arc<Control>,
}

pub enum Event {
    Phase(Phase, bool),
    Progress(f64, String),
    Log(String),
    Finished(&'static str, Outcome),
}

pub struct Service {
    running: Arc<Mutex<Option<Running>>>,
    next_id: AtomicU64,
    activity: Arc<Activity>,
    events: mpsc::Sender<Event>,
    snapshots: Arc<dyn Snapshots>,
}

/// The job thread's side of the events. A full queue slows the job's
/// reading of pacman's output, never pacman (it writes into a file).
struct ChannelSink {
    events: mpsc::Sender<Event>,
    running: Arc<Mutex<Option<Running>>>,
}

impl Sink for ChannelSink {
    fn phase(&self, phase: Phase, cancellable: bool) {
        if let Some(r) = lock(&self.running).as_mut() {
            r.phase = phase;
            r.cancellable = cancellable;
        }
        let _ = self.events.blocking_send(Event::Phase(phase, cancellable));
    }
    fn progress(&self, fraction: f64, item: &str) {
        let _ = self
            .events
            .try_send(Event::Progress(fraction, item.to_string()));
    }
    fn log(&self, line: &str) {
        let _ = self.events.blocking_send(Event::Log(line.to_string()));
    }
}

fn busy_error() -> fdo::Error {
    fdo::Error::Failed("busy".into())
}

fn names_error(e: names::NameError) -> fdo::Error {
    fdo::Error::InvalidArgs(e.to_string())
}

type EntryTuple = (String, String, String, String, u64, String);

impl Service {
    pub fn new(
        activity: Arc<Activity>,
        events: mpsc::Sender<Event>,
        snapshots: Arc<dyn Snapshots>,
    ) -> Self {
        Self {
            running: Arc::default(),
            next_id: AtomicU64::new(1),
            activity,
            events,
            snapshots,
        }
    }

    fn is_busy(&self) -> bool {
        lock(&self.running).is_some()
    }

    /// Claims the single slot and starts `op` on a worker thread. The
    /// outcome goes to `reply` (if any) and out as `Finished`.
    fn start(
        &self,
        op: Operation,
        action: &'static str,
        owner: &str,
        reply: Option<oneshot::Sender<Outcome>>,
    ) -> fdo::Result<()> {
        let control = Arc::new(Control::default());
        {
            // Checked again here: polkit's dialog may have been open for a
            // while, and another caller may have started meanwhile.
            let mut running = lock(&self.running);
            if running.is_some() {
                return Err(busy_error());
            }
            *running = Some(Running {
                id: self.next_id.fetch_add(1, Ordering::Relaxed),
                op: op.id(),
                action,
                owner: owner.to_string(),
                phase: Phase::Resolving,
                cancellable: true,
                control: control.clone(),
            });
        }
        self.activity.job(true);
        let sink = ChannelSink {
            events: self.events.clone(),
            running: self.running.clone(),
        };
        let running = self.running.clone();
        let activity = self.activity.clone();
        let snapshots = self.snapshots.clone();
        let events = self.events.clone();
        tracing::info!(op = op.id(), owner, "start");
        let spawned = std::thread::Builder::new()
            .name("niwoe-pkgd-job".into())
            .spawn(move || {
                let _awake = crate::awake::hold();
                let tools = Tools::system();
                // A panic in the job must not leave the slot taken for good.
                let outcome = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
                    Job::new(&tools, snapshots.as_ref(), &sink, &control).run(&op)
                }))
                .unwrap_or_else(|_| Outcome {
                    code: "internal".into(),
                    detail: "the service hit an internal error".into(),
                    ..Outcome::default()
                });
                tracing::info!(
                    op = op.id(),
                    success = outcome.success,
                    code = %outcome.code,
                    snapshot = %outcome.snapshot,
                    "end"
                );
                let _ = events.blocking_send(Event::Finished(op.id(), outcome.clone()));
                if let Some(reply) = reply {
                    let _ = reply.send(outcome);
                }
                *lock(&running) = None;
                // After `Finished`: a client following the work stops here.
                let _ = events.blocking_send(Event::Phase(Phase::Idle, false));
                activity.job(false);
            });
        if spawned.is_err() {
            *lock(&self.running) = None;
            self.activity.job(false);
            return Err(fdo::Error::Failed("internal".into()));
        }
        Ok(())
    }

    async fn change(
        &self,
        conn: &Connection,
        header: &Header<'_>,
        names: Vec<String>,
        action: &'static str,
        make: fn(Vec<String>) -> Operation,
        need_names: bool,
    ) -> fdo::Result<()> {
        let names = names::validate(&names).map_err(names_error)?;
        if need_names && names.is_empty() {
            return Err(fdo::Error::InvalidArgs("no package names".into()));
        }
        if self.is_busy() {
            return Err(busy_error());
        }
        authorize(conn, header, action, &polkit_details(&names)).await?;
        let owner = header.sender().map(|s| s.to_string()).unwrap_or_default();
        self.start(make(names), action, &owner, None)
    }
}

#[interface(name = "org.niwoe.Packages1")]
impl Service {
    /// Refreshes the repository index and lists the updates:
    /// (success, code, detail, [(name, installed, new, action, download, effect)]).
    async fn check_updates(
        &self,
        #[zbus(connection)] conn: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<(bool, String, String, Vec<EntryTuple>)> {
        let _call = self.activity.call();
        if self.is_busy() {
            return Err(busy_error());
        }
        authorize(conn, &header, ACTION_REFRESH, &HashMap::new()).await?;
        let owner = header.sender().map(|s| s.to_string()).unwrap_or_default();
        let (tx, rx) = oneshot::channel();
        self.start(Operation::Check, ACTION_REFRESH, &owner, Some(tx))?;
        let outcome = rx
            .await
            .map_err(|_| fdo::Error::Failed("internal".into()))?;
        Ok((
            outcome.success,
            outcome.code,
            outcome.detail,
            outcome
                .entries
                .into_iter()
                .map(|e| {
                    (
                        e.name,
                        e.current,
                        e.new,
                        e.action,
                        e.download,
                        e.effect.code().to_string(),
                    )
                })
                .collect(),
        ))
    }

    /// Installs all updates; `names` has to be empty, as Arch knows no
    /// updates of single packages. Returns once the work has started; the
    /// end comes as `Finished`.
    async fn install_updates(
        &self,
        #[zbus(connection)] conn: &Connection,
        #[zbus(header)] header: Header<'_>,
        names: Vec<String>,
    ) -> fdo::Result<()> {
        let _call = self.activity.call();
        if !names.is_empty() {
            return Err(fdo::Error::InvalidArgs("only whole updates".into()));
        }
        self.change(
            conn,
            &header,
            names,
            ACTION_UPDATE,
            |_| Operation::Update,
            false,
        )
        .await
    }

    /// For the store: installs packages from the configured repositories.
    async fn install(
        &self,
        #[zbus(connection)] conn: &Connection,
        #[zbus(header)] header: Header<'_>,
        names: Vec<String>,
    ) -> fdo::Result<()> {
        let _call = self.activity.call();
        self.change(
            conn,
            &header,
            names,
            ACTION_INSTALL,
            Operation::Install,
            true,
        )
        .await
    }

    /// For the store: removes packages and what only they needed.
    async fn remove(
        &self,
        #[zbus(connection)] conn: &Connection,
        #[zbus(header)] header: Header<'_>,
        names: Vec<String>,
    ) -> fdo::Result<()> {
        let _call = self.activity.call();
        self.change(conn, &header, names, ACTION_REMOVE, Operation::Remove, true)
            .await
    }

    /// The snapshots the system can return to, newest first, each with its
    /// time (seconds since 1970); and whether it already returned to one and
    /// waits for the restart.
    async fn snapshots(&self) -> (Vec<(String, i64)>, bool) {
        let _call = self.activity.call();
        let list = self
            .snapshots
            .list()
            .into_iter()
            .filter_map(|name| crate::snapshot::time_of(&name).map(|time| (name, time)))
            .collect();
        (list, self.snapshots.set_aside())
    }

    /// Returns the system to the snapshot `name`; it takes effect with the
    /// next restart. The end comes as `Finished`.
    async fn rollback(
        &self,
        #[zbus(connection)] conn: &Connection,
        #[zbus(header)] header: Header<'_>,
        name: String,
    ) -> fdo::Result<()> {
        let _call = self.activity.call();
        let time = crate::snapshot::local_time(&name)
            .ok_or_else(|| fdo::Error::InvalidArgs("no snapshot name".into()))?;
        if self.is_busy() {
            return Err(busy_error());
        }
        let details = HashMap::from([("time", time)]);
        authorize(conn, &header, ACTION_ROLLBACK, &details).await?;
        let owner = header.sender().map(|s| s.to_string()).unwrap_or_default();
        self.start(Operation::Rollback(name), ACTION_ROLLBACK, &owner, None)
    }

    /// Asks the running operation to stop. True when it will; false when
    /// nothing runs or it is past the point of no return.
    async fn cancel(
        &self,
        #[zbus(connection)] conn: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<bool> {
        let _call = self.activity.call();
        let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
        let found = lock(&self.running)
            .as_ref()
            .map(|r| (r.id, r.owner.clone(), r.action));
        let Some((id, owner, action)) = found else {
            return Ok(false);
        };
        if owner != sender {
            // The dialog has to say what is confirmed: stopping, not that
            // which runs. Looking for updates needs no password, nor does
            // stopping that.
            let action = match action {
                ACTION_REFRESH => ACTION_REFRESH,
                _ => ACTION_CANCEL,
            };
            authorize(conn, &header, action, &HashMap::new()).await?;
        }
        // Only the operation that was asked about (and authorized for); a
        // new one that started while polkit asked is not touched.
        let running = lock(&self.running);
        Ok(match running.as_ref() {
            Some(r) if r.id == id && r.cancellable => {
                r.control.request_cancel();
                true
            }
            _ => false,
        })
    }

    /// (operation, phase, cancellable); operation is empty when idle.
    async fn get_state(&self) -> (String, String, bool) {
        let _call = self.activity.call();
        lock(&self.running)
            .as_ref()
            .map(|r| (r.op.to_string(), r.phase.id().to_string(), r.cancellable))
            .unwrap_or_else(|| (String::new(), Phase::Idle.id().to_string(), false))
    }

    /// Whether a snapshot is taken before changes, and the file system of `/`.
    async fn snapshot_support(&self) -> (bool, String) {
        let _call = self.activity.call();
        match self.snapshots.support() {
            Ok(()) => (true, "btrfs".into()),
            Err(fs) => (false, fs),
        }
    }

    #[zbus(signal)]
    async fn phase(emitter: &SignalEmitter<'_>, phase: &str, cancellable: bool)
        -> zbus::Result<()>;

    #[zbus(signal)]
    async fn progress(emitter: &SignalEmitter<'_>, fraction: f64, item: &str) -> zbus::Result<()>;

    #[zbus(signal)]
    async fn log(emitter: &SignalEmitter<'_>, line: &str) -> zbus::Result<()>;

    /// The end of an update, install or remove (a check answers its call):
    /// (success, code, detail, snapshot, effect, changed packages).
    #[zbus(signal)]
    async fn finished(
        emitter: &SignalEmitter<'_>,
        success: bool,
        code: &str,
        detail: &str,
        snapshot: &str,
        effect: &str,
        changed: Vec<String>,
    ) -> zbus::Result<()>;
}

/// Sends the worker's events as signals, in order.
pub async fn forward(conn: Connection, mut events: mpsc::Receiver<Event>) {
    let Ok(emitter) = SignalEmitter::new(&conn, PATH) else {
        return;
    };
    while let Some(event) = events.recv().await {
        let sent = match event {
            Event::Phase(phase, cancellable) => {
                Service::phase(&emitter, phase.id(), cancellable).await
            }
            Event::Progress(fraction, item) => Service::progress(&emitter, fraction, &item).await,
            Event::Log(line) => Service::log(&emitter, &line).await,
            Event::Finished("check", _) => Ok(()),
            Event::Finished(_, o) => {
                Service::finished(
                    &emitter,
                    o.success,
                    &o.code,
                    &o.detail,
                    &o.snapshot,
                    o.effect.code(),
                    o.changed,
                )
                .await
            }
        };
        if let Err(e) = sent {
            tracing::warn!("signal: {e}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn polkit_sees_the_names_cut_with_the_count() {
        let few = polkit_details(&["sl".into(), "figlet".into()]);
        assert_eq!(few["packages"], "sl, figlet");
        assert_eq!(few["count"], "2");
        let many: Vec<String> = (0..100).map(|i| format!("package-{i:03}")).collect();
        let details = polkit_details(&many);
        assert!(details["packages"].len() < DETAIL_NAMES + 16);
        assert!(details["packages"].starts_with("package-000, package-001"));
        assert!(
            details["packages"].ends_with(" … (+85)"),
            "{}",
            details["packages"]
        );
        assert_eq!(details["count"], "100");
        assert_eq!(polkit_details(&[])["packages"], "");
    }

    #[test]
    fn a_poisoned_lock_is_still_usable() {
        let mutex = Arc::new(Mutex::new(1));
        let held = mutex.clone();
        let _ = std::thread::spawn(move || {
            let _guard = held.lock().unwrap();
            panic!("poison");
        })
        .join();
        assert!(mutex.is_poisoned());
        *lock(&mutex) += 1;
        assert_eq!(*lock(&mutex), 2);
    }
}
