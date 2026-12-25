//! Installing a program from "Öffnen mit" (board 07 right): the same way
//! as the store, through `org.niwoe.Packages1` on the system bus; polkit
//! asks for the password. A thread of its own follows the service's
//! signals (no polling) and reports steps to the window side.

use niwoe_i18n::t;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use zbus::export::futures_core::Stream;
use zbus::{fdo, Connection, MatchRule, MessageStream};

use super::worker::Done;

const BUS_NAME: &str = "org.niwoe.Packages1";
const PATH: &str = "/org/niwoe/Packages1";
const INTERFACE: &str = "org.niwoe.Packages1";

/// How an installation goes.
#[derive(Debug, Clone, PartialEq)]
pub enum Step {
    /// 0.0..=1.0, and what the service does now.
    Progress(f64),
    /// The end: installed, or why not (shown as is).
    Done { ok: bool, detail: String },
}

#[zbus::proxy(
    interface = "org.niwoe.Packages1",
    default_service = "org.niwoe.Packages1",
    default_path = "/org/niwoe/Packages1"
)]
trait Packages {
    fn install(&self, names: &[&str]) -> zbus::Result<()>;
}

/// Install `package` for `window`; steps arrive as [`Done::Install`].
pub fn start(window: u32, package: String, done: Sender<Done>) {
    let report = done.clone();
    let started = std::thread::Builder::new()
        .name("portal-install".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let step = match runtime {
                Ok(rt) => rt.block_on(run(window, &package, &done)),
                Err(e) => failed(&format!("{e}")),
            };
            let _ = done.send(Done::Install { window, step });
        });
    if let Err(e) = started {
        let _ = report.send(Done::Install {
            window,
            step: failed(&format!("{e}")),
        });
    }
}

fn failed(detail: &str) -> Step {
    tracing::warn!("install: {detail}");
    Step::Done {
        ok: false,
        detail: detail.to_owned(),
    }
}

async fn run(window: u32, package: &str, done: &Sender<Done>) -> Step {
    let conn = match Connection::system().await {
        Ok(conn) => conn,
        Err(e) => return failed(&t!("System bus: {error}", error = e)),
    };
    // Subscribed before the call, so no signal of the work is missed.
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(BUS_NAME)
        .and_then(|b| b.path(PATH))
        .and_then(|b| b.interface(INTERFACE))
        .map(|b| b.build());
    let mut stream = match rule {
        Ok(rule) => match MessageStream::for_match_rule(rule, &conn, Some(256)).await {
            Ok(stream) => stream,
            Err(e) => return failed(&format!("{e}")),
        },
        Err(e) => return failed(&format!("{e}")),
    };
    let proxy = match PackagesProxy::new(&conn).await {
        Ok(proxy) => proxy,
        Err(e) => return failed(&format!("{e}")),
    };
    if let Err(e) = proxy.install(&[package]).await {
        return failed(&match &e {
            zbus::Error::MethodError(_, Some(text), _) => text.clone(),
            other => format!("{other}"),
        });
    }
    // Only the service's own signals count.
    let owner = match fdo::DBusProxy::new(&conn).await {
        Ok(dbus) => {
            let name = zbus::names::BusName::try_from(BUS_NAME).ok();
            match name {
                Some(name) => dbus.get_name_owner(name).await.ok(),
                None => None,
            }
        }
        Err(_) => None,
    };
    let Some(owner) = owner else {
        return failed(t!("Package service not reachable"));
    };
    while let Some(message) = next(&mut stream).await {
        let Ok(message) = message else { continue };
        let header = message.header();
        if header.sender().map(|s| s.as_str()) != Some(owner.as_str()) {
            continue;
        }
        let member = header.member().map(|m| m.as_str().to_owned());
        let body = message.body();
        match member.as_deref() {
            Some("Progress") => {
                if let Ok((fraction, _)) = body.deserialize::<(f64, String)>() {
                    let fraction = if fraction.is_finite() { fraction } else { 0.0 };
                    let _ = done.send(Done::Install {
                        window,
                        step: Step::Progress(fraction.clamp(0.0, 1.0)),
                    });
                }
            }
            Some("Finished") => {
                type Body = (bool, String, String, String, String, Vec<String>);
                if let Ok((ok, code, detail, ..)) = body.deserialize::<Body>() {
                    let detail = if detail.is_empty() { code } else { detail };
                    return Step::Done {
                        ok,
                        detail: detail
                            .chars()
                            .filter(|c| !c.is_control())
                            .take(200)
                            .collect(),
                    };
                }
            }
            _ => {}
        }
    }
    failed(t!("Package service ended"))
}

async fn next<S: Stream + Unpin>(stream: &mut S) -> Option<S::Item> {
    std::future::poll_fn(|cx| std::pin::Pin::new(&mut *stream).poll_next(cx)).await
}
