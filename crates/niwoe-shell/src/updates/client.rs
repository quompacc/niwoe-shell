//! Talks to `org.niwoe.Packages1` on the system bus. Each request runs on
//! a short-lived thread with its own small tokio runtime (the shell's event
//! loop is calloop); while an update runs, that thread follows the
//! service's signals until the service reports idle. No polling.

use super::{update, CheckState, Entry, Finished, Running, Service};

use zbus::export::futures_core::Stream;
use zbus::{fdo, Connection, MatchRule, MessageStream};

const BUS_NAME: &str = "org.niwoe.Packages1";
const PATH: &str = "/org/niwoe/Packages1";
const INTERFACE: &str = "org.niwoe.Packages1";

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Task {
    Check,
    Install,
    Cancel,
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
        Task::Install => install(&conn, &proxy).await,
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
        Task::Install => end_install(Finished {
            code: code.into(),
            ..Finished::default()
        }),
        Task::Cancel => {}
    }
}

fn end_install(finished: Finished) {
    update(|v| v.apply_finished(finished));
    super::mark_ended();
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
                        phase,
                        cancellable,
                        ..Running::default()
                    })
                });
            }
            follow(conn, None).await;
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

async fn install(conn: &Connection, proxy: &PackagesProxy<'_>) {
    // Subscribed before the call, so no signal of the new work is missed.
    let stream = match subscribe(conn).await {
        Ok(stream) => stream,
        Err(e) => {
            fail_task(Task::Install, error_code(&e));
            return;
        }
    };
    if let Err(e) = proxy.install_updates(&[]).await {
        tracing::info!("updates: install: {e}");
        fail_task(Task::Install, error_code(&e));
        return;
    }
    follow(conn, Some(stream)).await;
}

async fn subscribe(conn: &Connection) -> zbus::Result<MessageStream> {
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(BUS_NAME)?
        .path(PATH)?
        .interface(INTERFACE)?
        .build();
    MessageStream::for_match_rule(rule, conn, Some(512)).await
}

/// Follows the service's signals until it reports idle or goes away.
async fn follow(conn: &Connection, stream: Option<MessageStream>) {
    let mut stream = match stream {
        Some(stream) => stream,
        None => match subscribe(conn).await {
            Ok(stream) => stream,
            Err(e) => {
                tracing::warn!("updates: signals: {e}");
                return;
            }
        },
    };
    let dbus = match fdo::DBusProxy::new(conn).await {
        Ok(dbus) => dbus,
        Err(_) => return,
    };
    let Ok(mut owners) = dbus
        .receive_name_owner_changed_with_args(&[(0, BUS_NAME)])
        .await
    else {
        return;
    };
    let mut got_finished = false;
    loop {
        tokio::select! {
            message = next(&mut stream) => {
                let Some(Ok(message)) = message else { break };
                match handle(&message) {
                    Signal::Idle => break,
                    Signal::Finished => got_finished = true,
                    Signal::Other => {}
                }
            }
            changed = next(&mut owners) => {
                let gone = changed
                    .as_ref()
                    .and_then(|c| c.args().ok())
                    .is_none_or(|a| a.new_owner().is_none());
                if gone {
                    break;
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

async fn next<S: Stream + Unpin>(stream: &mut S) -> Option<S::Item> {
    crate::dbus_retry::next_signal(stream).await
}

enum Signal {
    Idle,
    Finished,
    Other,
}

fn handle(message: &zbus::Message) -> Signal {
    let header = message.header();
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
            update(|v| {
                if let Some(r) = v.running.as_mut() {
                    r.phase = phase;
                    r.cancellable = cancellable && !r.cancel_requested;
                }
            });
        }
        "Progress" => {
            if let Ok((fraction, item)) = body.deserialize::<(f64, String)>() {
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
                    code,
                    detail,
                    snapshot,
                    effect,
                    changed,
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
