//! `org.niwoe.Packages1` on the system bus.
//!
//! Every method that acts asks polkit first, with the caller's unique bus
//! name as subject (never its PID, which could be reused). One operation at
//! a time: a second caller gets `busy` before polkit is asked. Progress,
//! log lines and the end go out as signals; `GetState` tells a client that
//! comes back (a restarted shell) what is running.

use std::collections::HashMap;
use std::sync::{Arc, Condvar, Mutex};
use std::time::{Duration, Instant};

use tokio::sync::{mpsc, oneshot};
use zbus::message::Header;
use zbus::object_server::SignalEmitter;
use zbus::zvariant::Value;
use zbus::{fdo, interface, proxy, Connection};

use crate::job::{Job, Operation, Outcome, Sink, Snapshots, Tools};
use crate::names;
use crate::runner::Control;
use crate::track::Phase;

pub const BUS_NAME: &str = "org.niwoe.Packages1";
pub const PATH: &str = "/org/niwoe/Packages1";

pub const ACTION_REFRESH: &str = "org.niwoe.packages.refresh";
pub const ACTION_UPDATE: &str = "org.niwoe.packages.update";
pub const ACTION_INSTALL: &str = "org.niwoe.packages.install";
pub const ACTION_REMOVE: &str = "org.niwoe.packages.remove";

/// The service quits after this long without calls or work; D-Bus starts
/// it again on the next call.
pub const IDLE_EXIT: Duration = Duration::from_secs(60);

/// polkit's CheckAuthorization flag: the agent may ask for a password.
const ALLOW_USER_INTERACTION: u32 = 1;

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
async fn authorize(conn: &Connection, header: &Header<'_>, action: &str) -> fdo::Result<()> {
    let sender = header
        .sender()
        .ok_or_else(|| fdo::Error::AccessDenied("no sender".into()))?;
    let subject_details = HashMap::from([("name", Value::from(sender.as_str()))]);
    let authority = AuthorityProxy::new(conn)
        .await
        .map_err(|e| fdo::Error::Failed(format!("polkit: {e}")))?;
    let (authorized, _challenge, _) = authority
        .check_authorization(
            &("system-bus-name", subject_details),
            action,
            &HashMap::new(),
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

/// Counts calls in flight and running work; ends the process when idle.
#[derive(Default)]
pub struct Activity {
    state: Mutex<ActivityState>,
    changed: Condvar,
}

struct ActivityState {
    calls: usize,
    job: bool,
    last: Instant,
}

impl Default for ActivityState {
    fn default() -> Self {
        Self {
            calls: 0,
            job: false,
            last: Instant::now(),
        }
    }
}

pub struct CallGuard<'a>(&'a Activity);

impl Drop for CallGuard<'_> {
    fn drop(&mut self) {
        self.0.update(|s| s.calls = s.calls.saturating_sub(1));
    }
}

impl Activity {
    fn update(&self, f: impl FnOnce(&mut ActivityState)) {
        if let Ok(mut s) = self.state.lock() {
            f(&mut s);
            s.last = Instant::now();
        }
        self.changed.notify_all();
    }

    pub fn call(&self) -> CallGuard<'_> {
        self.update(|s| s.calls += 1);
        CallGuard(self)
    }

    fn job(&self, running: bool) {
        self.update(|s| s.job = running);
    }

    /// Blocks until the service has been idle for `idle`.
    pub fn wait_idle(&self, idle: Duration) {
        let Ok(mut guard) = self.state.lock() else {
            return;
        };
        loop {
            let busy = guard.calls > 0 || guard.job;
            let left = idle.saturating_sub(guard.last.elapsed());
            if !busy && left.is_zero() {
                return;
            }
            let wait = if busy { idle } else { left };
            guard = match self.changed.wait_timeout(guard, wait) {
                Ok((g, _)) => g,
                Err(_) => return,
            };
        }
    }
}

struct Running {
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
    activity: Arc<Activity>,
    events: mpsc::UnboundedSender<Event>,
    snapshots: Arc<dyn Snapshots>,
}

struct ChannelSink {
    events: mpsc::UnboundedSender<Event>,
    running: Arc<Mutex<Option<Running>>>,
}

impl Sink for ChannelSink {
    fn phase(&self, phase: Phase, cancellable: bool) {
        if let Ok(mut running) = self.running.lock() {
            if let Some(r) = running.as_mut() {
                r.phase = phase;
                r.cancellable = cancellable;
            }
        }
        let _ = self.events.send(Event::Phase(phase, cancellable));
    }
    fn progress(&self, fraction: f64, item: &str) {
        let _ = self
            .events
            .send(Event::Progress(fraction, item.to_string()));
    }
    fn log(&self, line: &str) {
        let _ = self.events.send(Event::Log(line.to_string()));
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
        events: mpsc::UnboundedSender<Event>,
        snapshots: Arc<dyn Snapshots>,
    ) -> Self {
        Self {
            running: Arc::default(),
            activity,
            events,
            snapshots,
        }
    }

    fn is_busy(&self) -> bool {
        self.running.lock().map(|r| r.is_some()).unwrap_or(true)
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
            let mut running = self.running.lock().map_err(|_| busy_error())?;
            if running.is_some() {
                return Err(busy_error());
            }
            *running = Some(Running {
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
                let tools = Tools::system();
                let outcome = Job::new(&tools, snapshots.as_ref(), &sink, &control).run(&op);
                tracing::info!(
                    op = op.id(),
                    success = outcome.success,
                    code = %outcome.code,
                    snapshot = %outcome.snapshot,
                    "end"
                );
                let _ = events.send(Event::Finished(op.id(), outcome.clone()));
                if let Some(reply) = reply {
                    let _ = reply.send(outcome);
                }
                if let Ok(mut r) = running.lock() {
                    *r = None;
                }
                // After `Finished`: a client following the work stops here.
                let _ = events.send(Event::Phase(Phase::Idle, false));
                activity.job(false);
            });
        if spawned.is_err() {
            if let Ok(mut r) = self.running.lock() {
                *r = None;
            }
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
        authorize(conn, header, action).await?;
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
        authorize(conn, &header, ACTION_REFRESH).await?;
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

    /// Installs updates: all of them, or only `names`. Returns once the work
    /// has started; the end comes as `Finished`.
    async fn install_updates(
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
            ACTION_UPDATE,
            Operation::Update,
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

    /// Asks the running operation to stop. True when it will; false when
    /// nothing runs or it is past the point of no return.
    async fn cancel(
        &self,
        #[zbus(connection)] conn: &Connection,
        #[zbus(header)] header: Header<'_>,
    ) -> fdo::Result<bool> {
        let _call = self.activity.call();
        let sender = header.sender().map(|s| s.to_string()).unwrap_or_default();
        let (owner, action) = match self
            .running
            .lock()
            .ok()
            .and_then(|r| r.as_ref().map(|r| (r.owner.clone(), r.action)))
        {
            Some(found) => found,
            None => return Ok(false),
        };
        if owner != sender {
            authorize(conn, &header, action).await?;
        }
        let running = self.running.lock().map_err(|_| busy_error())?;
        Ok(match running.as_ref() {
            Some(r) if r.cancellable => {
                r.control.request_cancel();
                true
            }
            _ => false,
        })
    }

    /// (operation, phase, cancellable); operation is empty when idle.
    async fn get_state(&self) -> (String, String, bool) {
        let _call = self.activity.call();
        self.running
            .lock()
            .ok()
            .and_then(|r| {
                r.as_ref()
                    .map(|r| (r.op.to_string(), r.phase.id().to_string(), r.cancellable))
            })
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
pub async fn forward(conn: Connection, mut events: mpsc::UnboundedReceiver<Event>) {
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
