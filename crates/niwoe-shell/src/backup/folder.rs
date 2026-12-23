//! Choosing a folder in the desktop's own dialog (the portal's file
//! chooser). It runs on a thread; the page comes back when it is done.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, MessageStream};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Purpose {
    Place { existing: bool },
    LeaveOut,
}

static OPEN: AtomicBool = AtomicBool::new(false);

pub(crate) fn pick(purpose: Purpose, title: &'static str) {
    if OPEN.swap(true, Ordering::AcqRel) {
        return;
    }
    let spawned = std::thread::Builder::new()
        .name("backup-folder".into())
        .spawn(move || {
            match ask(title) {
                Ok(Some(folder)) => match purpose {
                    Purpose::Place { existing } => super::action::chosen(&folder, existing),
                    Purpose::LeaveOut => super::action::leave_out(&folder),
                },
                Ok(None) => {}
                Err(error) => {
                    tracing::warn!("folder dialog: {error}");
                    super::update(|v| {
                        v.note = Some(super::Note::Failed(niwoe_backup::Failure::Other));
                    });
                }
            }
            OPEN.store(false, Ordering::Release);
            super::REOPEN.store(true, Ordering::Release);
            crate::wake::wake();
        });
    if spawned.is_err() {
        OPEN.store(false, Ordering::Release);
    }
}

fn ask(title: &str) -> Result<Option<PathBuf>, String> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    runtime
        .block_on(portal(title))
        .map_err(|error| error.to_string())
}

const PORTAL: &str = "org.freedesktop.portal.Desktop";

async fn portal(title: &str) -> zbus::Result<Option<PathBuf>> {
    let conn = zbus::Connection::session().await?;
    // The answer can come before the call returns, so listen first.
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(PORTAL)?
        .interface("org.freedesktop.portal.Request")?
        .member("Response")?
        .build();
    let mut answers = MessageStream::for_match_rule(rule, &conn, Some(16)).await?;
    let mut options = HashMap::<&str, Value<'_>>::new();
    options.insert("directory", Value::from(true));
    options.insert("modal", Value::from(false));
    let request: OwnedObjectPath = conn
        .call_method(
            Some(PORTAL),
            "/org/freedesktop/portal/desktop",
            Some("org.freedesktop.portal.FileChooser"),
            "OpenFile",
            &("", title, options),
        )
        .await?
        .body()
        .deserialize()?;
    while let Some(answer) = crate::dbus_retry::next_signal(&mut answers).await {
        let answer = answer?;
        if answer.header().path().map(|p| p.as_str()) != Some(request.as_str()) {
            continue;
        }
        let body = answer.body();
        let (code, results): (u32, HashMap<String, OwnedValue>) = body.deserialize()?;
        let uris: Vec<String> = results
            .get("uris")
            .and_then(|value| value.try_clone().ok())
            .and_then(|value| value.try_into().ok())
            .unwrap_or_default();
        return Ok((code == 0)
            .then(|| uris.first().and_then(|uri| path_of(uri)))
            .flatten());
    }
    Ok(None)
}

/// The path of a `file://` address.
fn path_of(uri: &str) -> Option<PathBuf> {
    use std::os::unix::ffi::OsStringExt;
    let bytes = uri.strip_prefix("file://")?.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'%' {
            let digits = std::str::from_utf8(bytes.get(i + 1..i + 3)?).ok()?;
            out.push(u8::from_str_radix(digits, 16).ok()?);
            i += 3;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    let path = PathBuf::from(std::ffi::OsString::from_vec(out));
    path.is_absolute().then_some(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_folder_comes_as_an_address() {
        let path = |uri| path_of(uri).map(|p| p.to_string_lossy().into_owned());
        assert_eq!(
            path("file:///run/media/mara/Gr%C3%BCn%20A"),
            Some("/run/media/mara/Grün A".into())
        );
        assert_eq!(path("smb://nas/x"), None);
        assert_eq!(path("file:///a%2"), None);
    }
}
