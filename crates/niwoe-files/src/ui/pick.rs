//! Questions for NIWOE's own dialogs, asked over the portal on a thread:
//! a folder to copy to, a program to open a file with.

use std::collections::HashMap;
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};

use niwoe_folder::uri;
use niwoe_i18n::t;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use zbus::zvariant::{Fd, OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, MessageStream};

use super::errand::{in_thread, Got};
use super::work::Picking;

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";

pub fn block_on<T>(work: impl std::future::Future<Output = zbus::Result<T>>) -> zbus::Result<T> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| zbus::Error::Failure(e.to_string()))?;
    runtime.block_on(work)
}

/// Ask for a folder to put `items` in.
pub fn folder(what: Picking, items: Vec<PathBuf>, start: PathBuf, got: Sender<Got>) {
    in_thread("folder", move || match block_on(ask_folder(what, &start)) {
        Ok(Some(to)) => drop(got.send(Got::Picked(what, items, to))),
        Ok(None) => {}
        Err(e) => {
            tracing::warn!("folder dialog: {e}");
            let _ = got.send(Got::Failed(e.to_string()));
        }
    });
}

async fn ask_folder(what: Picking, start: &Path) -> zbus::Result<Option<PathBuf>> {
    let bus = zbus::Connection::session().await?;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(PORTAL)?
        .interface("org.freedesktop.portal.Request")?
        .member("Response")?
        .build();
    let mut answers = MessageStream::for_match_rule(rule, &bus, Some(16)).await?;
    let (title, accept) = match what {
        Picking::Copy => (t!("Copy to"), t!("Copy here")),
        Picking::Move => (t!("Move to"), t!("Move here")),
        Picking::Extract => (t!("Extract to"), t!("Extract here")),
    };
    // A folder's name as the portal wants it: bytes, ended by a zero.
    let mut dir = start.as_os_str().as_encoded_bytes().to_vec();
    dir.push(0);
    let options = HashMap::from([
        ("directory", Value::from(true)),
        ("modal", Value::from(false)),
        ("accept_label", Value::from(accept)),
        ("current_folder", Value::from(dir)),
    ]);
    let request: OwnedObjectPath = bus
        .call_method(
            Some(PORTAL),
            PATH,
            Some("org.freedesktop.portal.FileChooser"),
            "OpenFile",
            &("", title, options),
        )
        .await?
        .body()
        .deserialize()?;
    while let Some(answer) = next(&mut answers).await {
        let answer = answer?;
        if answer.header().path().map(|p| p.as_str()) != Some(request.as_str()) {
            continue;
        }
        let body = answer.body();
        let (code, results): (u32, HashMap<String, OwnedValue>) = body.deserialize()?;
        let uris: Vec<String> = results
            .get("uris")
            .and_then(|v| v.try_clone().ok())
            .and_then(|v| v.try_into().ok())
            .unwrap_or_default();
        let first = uris.first().filter(|_| code == 0);
        return Ok(first.and_then(|u| uri::to_path(u)));
    }
    Ok(None)
}

pub async fn next(stream: &mut MessageStream) -> Option<zbus::Result<zbus::Message>> {
    use zbus::export::futures_core::Stream;
    std::future::poll_fn(|cx| std::pin::Pin::new(&mut *stream).poll_next(cx)).await
}

/// Let the user choose the program for `file`: NIWOE's "Öffnen mit".
pub fn program(file: PathBuf, got: Sender<Got>) {
    in_thread("open-with", move || {
        let asked = std::fs::File::open(&file)
            .map_err(|e| e.to_string())
            .and_then(|opened| block_on(ask_program(&opened)).map_err(|e| e.to_string()));
        if let Err(e) = asked {
            let _ = got.send(Got::Failed(e));
        }
    });
}

async fn ask_program(file: &std::fs::File) -> zbus::Result<()> {
    let bus = zbus::Connection::session().await?;
    let options = HashMap::from([("ask", Value::from(true))]);
    bus.call_method(
        Some(PORTAL),
        PATH,
        Some("org.freedesktop.portal.OpenURI"),
        "OpenFile",
        &("", Fd::from(file.as_fd()), options),
    )
    .await?;
    Ok(())
}
