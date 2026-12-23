//! Talks to `org.niwoe.Packages1` on the system bus. Each request runs on
//! a short-lived thread with its own small tokio runtime (the shell's event
//! loop is calloop); while an update runs, that thread follows the
//! service's signals until the service reports idle. No polling.
//!
//! Signals count only from the service itself: the match rule names the
//! well-known name, but anyone on the bus may send a signal straight to
//! this connection. Every signal's sender is compared with the unique name
//! that owns `org.niwoe.Packages1`, and what a signal carries is cut to
//! sizes the page can show.

use super::{update, CheckState, Entry, Finished, Job, Running, Service};

use zbus::export::futures_core::Stream;
use zbus::names::OwnedUniqueName;
use zbus::{fdo, Connection, MatchRule, MessageStream};

const BUS_NAME: &str = "org.niwoe.Packages1";
const PATH: &str = "/org/niwoe/Packages1";
const INTERFACE: &str = "org.niwoe.Packages1";

/// Longest log line, detail and item the page takes from a signal.
const MAX_TEXT: usize = 1024;
/// Short fields: phase, code, effect, snapshot name, package name.
const MAX_FIELD: usize = 128;
/// Package names in one `Finished`.
const MAX_CHANGED: usize = 4096;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Task {
    Check,
    /// An update, or the store's install or removal.
    Run(Job),
    Cancel,
    /// The snapshots for the page "Wiederherstellung".
    Snapshots,
}

type EntryTuple = (String, String, String, String, u64, String);

#[zbus::proxy(
    interface = "org.niwoe.Packages1",
    default_service = "org.niwoe.Packages1",
    default_path = "/org/niwoe/Packages1"
)]
trait Packages {
    fn check_updates(&self) -> zbus::Result<(bool, String, String, Vec<EntryTuple>)>;
    fn install_updates(&self, names: &[&str]) -> zbus::Result<()>;
    fn install(&self, names: &[&str]) -> zbus::Result<()>;
    fn remove(&self, names: &[&str]) -> zbus::Result<()>;
    fn snapshots(&self) -> zbus::Result<(Vec<(String, i64)>, bool)>;
    fn rollback(&self, name: &str) -> zbus::Result<()>;
    fn cancel(&self) -> zbus::Result<bool>;
    fn get_state(&self) -> zbus::Result<(String, String, bool)>;
    fn snapshot_support(&self) -> zbus::Result<(bool, String)>;
}

pub(super) fn spawn(task: Task) {
    let started = std::thread::Builder::new()
        .name("niwoe-updates".into())
        .spawn(move || {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(e) => {
                    tracing::warn!("updates runtime: {e}");
                    return;
                }
            };
            runtime.block_on(run(task));
        });
    if let Err(e) = started {
        tracing::warn!("updates thread: {e}");
    }
}

/// The code the page shows for a failed call.
pub(crate) fn error_code(error: &zbus::Error) -> &'static str {
    match error {
        zbus::Error::MethodError(name, message, _) => match name.as_str() {
            "org.freedesktop.DBus.Error.AccessDenied" => "not-authorized",
            "org.freedesktop.DBus.Error.ServiceUnknown" => "no-service",
            "org.freedesktop.DBus.Error.InvalidArgs" => "invalid",
            "org.freedesktop.DBus.Error.NoReply" => "service-lost",
            "org.freedesktop.DBus.Error.Failed" if message.as_deref() == Some("busy") => "busy",
            _ => "internal",
        },
        zbus::Error::FDO(e) => match **e {
            fdo::Error::AccessDenied(_) => "not-authorized",
            fdo::Error::ServiceUnknown(_) => "no-service",
            fdo::Error::NoReply(_) => "service-lost",
            _ => "internal",
        },
        zbus::Error::InputOutput(_) => "no-bus",
        _ => "internal",
    }
}

async fn run(task: Task) {
    let conn = match Connection::system().await {
        Ok(conn) => conn,
        Err(e) => {
            tracing::warn!("updates: system bus: {e}");
            fail_task(task, "no-bus");
            return;
        }
    };
    let proxy = match PackagesProxy::new(&conn).await {
        Ok(proxy) => proxy,
        Err(e) => {
            fail_task(task, error_code(&e));
            return;
        }
    };
    match task {
        Task::Check => check(&conn, &proxy).await,
        Task::Run(job) => {
            run_job(&conn, &proxy, &job).await;
            // A run may take a snapshot or delete an old one.
            read_snapshots(&proxy).await;
        }
        Task::Snapshots => read_snapshots(&proxy).await,
        Task::Cancel => {
            if let Err(e) = proxy.cancel().await {
                tracing::warn!("updates: cancel: {e}");
            }
        }
    }
}

fn fail_task(task: Task, code: &str) {
    match task {
        Task::Check => update(|v| v.check = CheckState::Failed(code.into())),
        Task::Run(_) => end_install(Finished {
            code: code.into(),
            ..Finished::default()
        }),
        Task::Cancel => {}
        Task::Snapshots => update(|v| v.restore.read = Err(code.into())),
    }
}

async fn read_snapshots(proxy: &PackagesProxy<'_>) {
    let answer = proxy.snapshots().await;
    update(|v| match answer {
        Ok((list, aside)) => v.restore.take(list, aside),
        Err(e) => v.restore.read = Err(error_code(&e).into()),
    });
}

fn end_install(finished: Finished) {
    let mut more = None;
    update(|v| {
        v.apply_finished(finished);
        // "Update all" goes on with Flathub's programs.
        more = v
            .finished
            .as_ref()
            .filter(|f| f.job == Job::Update && f.success && !v.flathub.is_empty())
            .map(|f| f.changed.clone());
    });
    super::mark_ended();
    if let Some(after) = more {
        super::run_flathub(crate::flathub::Task::Update { after });
    }
}

async fn check(conn: &Connection, proxy: &PackagesProxy<'_>) {
    update(|v| v.check = CheckState::Checking);
    match proxy.snapshot_support().await {
        Ok(support) => update(|v| {
            v.service = Service::Available;
            v.snapshots = Some(support);
        }),
        Err(e) if error_code(&e) == "no-service" => {
            update(|v| v.service = Service::Missing);
            let result = tokio::task::spawn_blocking(super::legacy_query).await;
            let clock = super::local_clock();
            update(|v| match result {
                Ok(Ok(entries)) => {
                    v.entries = entries;
                    v.checked_at = clock;
                    v.check = CheckState::Ready;
                }
                Ok(Err(code)) => v.check = CheckState::Failed(code),
                Err(_) => v.check = CheckState::Failed("internal".into()),
            });
            return;
        }
        Err(e) => {
            update(|v| v.check = CheckState::Failed(error_code(&e).into()));
            return;
        }
    }
    // A shell restarted during an update follows it to its end first.
    if let Ok((op, phase, cancellable)) = proxy.get_state().await {
        if !op.is_empty() {
            if op != "check" {
                update(|v| {
                    v.running = Some(Running {
                        phase: bounded(phase, MAX_FIELD),
                        cancellable,
                        ..Running::default()
                    })
                });
            }
            match Watch::new(conn).await {
                Ok(watch) => follow(watch).await,
                Err(e) => tracing::warn!("updates: signals: {e}"),
            }
        }
    }
    let result = proxy.check_updates().await;
    let clock = super::local_clock();
    update(|v| match result {
        Ok((true, _, _, list)) => {
            v.entries = list.into_iter().map(entry).collect();
            v.checked_at = clock;
            v.check = CheckState::Ready;
        }
        Ok((false, code, detail, _)) => {
            tracing::info!(code, detail, "updates: check failed");
            v.check = CheckState::Failed(code);
        }
        Err(e) => v.check = CheckState::Failed(error_code(&e).into()),
    });
}

fn entry((name, current, new, _action, download, effect): EntryTuple) -> Entry {
    Entry {
        name,
        current,
        new,
        download,
        effect,
    }
}

async fn run_job(conn: &Connection, proxy: &PackagesProxy<'_>, job: &Job) {
    // Subscribed before the call, so no signal of the new work is missed.
    // The service may only start with this call (D-Bus activation): its
    // unique name is asked for once the call is answered.
    let mut watch = match Watch::new(conn).await {
        Ok(watch) => watch,
        Err(e) => {
            fail_task(Task::Run(job.clone()), error_code(&e));
            return;
        }
    };
    let called = match job {
        Job::Update => proxy.install_updates(&[]).await,
        Job::Install(name) => proxy.install(&[name.as_str()]).await,
        Job::Remove(name) => proxy.remove(&[name.as_str()]).await,
        Job::Rollback(name) => proxy.rollback(name).await,
        // Never sent here: `crate::flathub` runs it.
        Job::Flathub(_) => return,
    };
    if let Err(e) = called {
        tracing::info!("packages: {job:?}: {e}");
        fail_task(Task::Run(job.clone()), error_code(&e));
        return;
    }
    if watch.owner.is_none() {
        watch.owner = owner_of(&watch.dbus).await;
    }
    follow(watch).await;
}

/// The service's signals, changes of its name's owner, and the owner.
struct Watch {
    stream: MessageStream,
    owners: fdo::NameOwnerChangedStream,
    dbus: fdo::DBusProxy<'static>,
    owner: Option<OwnedUniqueName>,
}

impl Watch {
    /// Subscribes first, then asks for the owner, so no change is missed.
    async fn new(conn: &Connection) -> zbus::Result<Self> {
        let rule = MatchRule::builder()
            .msg_type(zbus::message::Type::Signal)
            .sender(BUS_NAME)?
            .path(PATH)?
            .interface(INTERFACE)?
            .build();
        let stream = MessageStream::for_match_rule(rule, conn, Some(512)).await?;
        let dbus = fdo::DBusProxy::new(conn).await?;
        let owners = dbus
            .receive_name_owner_changed_with_args(&[(0, BUS_NAME)])
            .await?;
        let owner = owner_of(&dbus).await;
        Ok(Self {
            stream,
            owners,
            dbus,
            owner,
        })
    }
}

async fn owner_of(dbus: &fdo::DBusProxy<'_>) -> Option<OwnedUniqueName> {
    let name = zbus::names::BusName::try_from(BUS_NAME).ok()?;
    dbus.get_name_owner(name).await.ok()
}

/// Follows the service's signals until it reports idle or goes away.
async fn follow(watch: Watch) {
    let Watch {
        mut stream,
        mut owners,
        owner,
        ..
    } = watch;
    let mut got_finished = false;
    // Without the owner's name no signal can be told from a fake one.
    if let Some(owner) = owner {
        loop {
            tokio::select! {
                message = next(&mut stream) => {
                    let Some(Ok(message)) = message else { break };
                    match handle(&message, owner.as_str()) {
                        Signal::Idle => break,
                        Signal::Finished => got_finished = true,
                        Signal::Other | Signal::Foreign => {}
                    }
                }
                // A change of the owner ends the work being followed: the
                // service went away, a new one knows nothing of it. Not the
                // service's own start: a call that activated it is answered
                // before this loop, its NameOwnerChanged is still queued.
                change = next(&mut owners) => {
                    let Some(change) = change else { break };
                    let new_owner = change
                        .args()
                        .ok()
                        .and_then(|a| a.new_owner().as_ref().map(|o| o.to_string()));
                    if owner_left(new_owner.as_deref(), owner.as_str()) {
                        break;
                    }
                }
            }
        }
    }
    let running = super::state()
        .lock()
        .map(|v| v.running.is_some())
        .unwrap_or(false);
    if running && !got_finished {
        end_install(Finished {
            code: "service-lost".into(),
            ..Finished::default()
        });
    }
}

/// Whether a change of the service's name to `new_owner` means the owner
/// being followed is gone: anything but that owner taking the name.
fn owner_left(new_owner: Option<&str>, owner: &str) -> bool {
    new_owner != Some(owner)
}

async fn next<S: Stream + Unpin>(stream: &mut S) -> Option<S::Item> {
    crate::dbus_retry::next_signal(stream).await
}

enum Signal {
    Idle,
    Finished,
    Other,
    /// Not from the service: ignored.
    Foreign,
}

/// `text` without control characters, at most `max` characters.
fn bounded(text: String, max: usize) -> String {
    if text.len() <= max && !text.chars().any(char::is_control) {
        return text;
    }
    text.chars().filter(|c| !c.is_control()).take(max).collect()
}

fn handle(message: &zbus::Message, owner: &str) -> Signal {
    let header = message.header();
    if header.sender().map(|s| s.as_str()) != Some(owner) {
        return Signal::Foreign;
    }
    let Some(member) = header.member() else {
        return Signal::Other;
    };
    let body = message.body();
    match member.as_str() {
        "Phase" => {
            let Ok((phase, cancellable)) = body.deserialize::<(String, bool)>() else {
                return Signal::Other;
            };
            if phase == "idle" {
                return Signal::Idle;
            }
            let phase = bounded(phase, MAX_FIELD);
            update(|v| {
                if let Some(r) = v.running.as_mut() {
                    r.phase = phase;
                    r.cancellable = cancellable && !r.cancel_requested;
                }
            });
        }
        "Progress" => {
            if let Ok((fraction, item)) = body.deserialize::<(f64, String)>() {
                let item = bounded(item, MAX_FIELD);
                let fraction = if fraction.is_finite() { fraction } else { 0.0 };
                update(|v| {
                    if let Some(r) = v.running.as_mut() {
                        r.fraction = fraction.clamp(0.0, 1.0);
                        if !item.is_empty() {
                            r.item = item;
                        }
                    }
                });
            }
        }
        "Log" => {
            if let Ok((line,)) = body.deserialize::<(String,)>() {
                let line = bounded(line, MAX_TEXT);
                update(|v| v.push_log(line));
            }
        }
        "Finished" => {
            type Body = (bool, String, String, String, String, Vec<String>);
            if let Ok((success, code, detail, snapshot, effect, changed)) =
                body.deserialize::<Body>()
            {
                end_install(Finished {
                    success,
                    code: bounded(code, MAX_FIELD),
                    detail: bounded(detail, MAX_TEXT),
                    snapshot: bounded(snapshot, MAX_FIELD),
                    effect: bounded(effect, MAX_FIELD),
                    changed: changed
                        .into_iter()
                        .take(MAX_CHANGED)
                        .map(|n| bounded(n, MAX_FIELD))
                        .collect(),
                    // Taken from the running job when it is applied.
                    job: Job::Update,
                });
                return Signal::Finished;
            }
        }
        _ => {}
    }
    Signal::Other
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Seen in the VM (21.12.2026): an install that started the service
    /// ended as "service-lost", because the start itself was taken for a
    /// change of the owner.
    #[test]
    fn the_services_own_start_is_no_loss() {
        assert!(!owner_left(Some(":1.40"), ":1.40"));
        assert!(owner_left(None, ":1.40"));
        assert!(owner_left(Some(":1.41"), ":1.40"));
    }

    fn signal(
        sender: &str,
        member: &str,
        body: &(impl zbus::export::serde::Serialize + zbus::zvariant::DynamicType),
    ) -> zbus::Message {
        zbus::Message::signal(PATH, INTERFACE, member)
            .unwrap()
            .sender(sender)
            .unwrap()
            .build(body)
            .unwrap()
    }

    #[test]
    fn signals_from_anyone_but_the_service_are_ignored() {
        type Body = (
            bool,
            &'static str,
            &'static str,
            &'static str,
            &'static str,
            Vec<String>,
        );
        let fake: Body = (true, "", "", "", "", vec!["cairo".into()]);
        let message = signal(":1.99", "Finished", &fake);
        assert!(matches!(handle(&message, ":1.5"), Signal::Foreign));
        let idle = signal(":1.99", "Phase", &("idle", false));
        assert!(matches!(handle(&idle, ":1.5"), Signal::Foreign));
        let idle = signal(":1.5", "Phase", &("idle", false));
        assert!(matches!(handle(&idle, ":1.5"), Signal::Idle));
    }

    #[test]
    fn signal_texts_are_cut_and_cleaned() {
        assert_eq!(bounded("ok".into(), 10), "ok");
        assert_eq!(bounded("a\u{1b}[2Jb\nc".into(), 10), "a[2Jbc");
        assert_eq!(
            bounded("x".repeat(5000), MAX_TEXT).chars().count(),
            MAX_TEXT
        );
        assert_eq!(bounded("ä".repeat(3), 2), "ää");
    }

    #[test]
    fn method_errors_map_to_codes() {
        let make = |name: &str, msg: &str| {
            zbus::Error::MethodError(
                zbus::names::OwnedErrorName::try_from(name).unwrap(),
                Some(msg.into()),
                zbus::message::Message::method_call("/", "X")
                    .unwrap()
                    .build(&())
                    .unwrap(),
            )
        };
        assert_eq!(
            error_code(&make(
                "org.freedesktop.DBus.Error.AccessDenied",
                "not-authorized"
            )),
            "not-authorized"
        );
        assert_eq!(
            error_code(&make("org.freedesktop.DBus.Error.ServiceUnknown", "x")),
            "no-service"
        );
        assert_eq!(
            error_code(&make("org.freedesktop.DBus.Error.Failed", "busy")),
            "busy"
        );
        assert_eq!(
            error_code(&make("org.freedesktop.DBus.Error.Failed", "other")),
            "internal"
        );
    }
}
