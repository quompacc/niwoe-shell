//! Choosing a music folder in NIWOE's file dialog, asked over the portal on
//! a thread of its own.

use std::collections::HashMap;
use std::os::unix::ffi::OsStringExt;
use std::path::PathBuf;

use niwoe_i18n::t;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, MessageStream};

const PORTAL: &str = "org.freedesktop.portal.Desktop";

/// Ask; the answer comes over `out`, `None` when nothing was chosen.
pub fn pick(out: Sender<Option<PathBuf>>) -> bool {
    std::thread::Builder::new()
        .name("folder".into())
        .spawn(move || {
            let runtime = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build();
            let chosen = match runtime {
                Ok(runtime) => runtime.block_on(ask()).unwrap_or_else(|e| {
                    tracing::warn!("folder dialog: {e}");
                    None
                }),
                Err(_) => None,
            };
            let _ = out.send(chosen);
        })
        .is_ok()
}

async fn ask() -> zbus::Result<Option<PathBuf>> {
    let bus = zbus::Connection::session().await?;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(PORTAL)?
        .interface("org.freedesktop.portal.Request")?
        .member("Response")?
        .build();
    let mut answers = MessageStream::for_match_rule(rule, &bus, Some(16)).await?;
    let options = HashMap::from([
        ("directory", Value::from(true)),
        ("modal", Value::from(false)),
    ]);
    let title = t!("Choose a music folder");
    let request: OwnedObjectPath = bus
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
        return Ok(first.and_then(|uri| path_of(uri)));
    }
    Ok(None)
}

async fn next(stream: &mut MessageStream) -> Option<zbus::Result<zbus::Message>> {
    use zbus::export::futures_core::Stream;
    std::future::poll_fn(|cx| std::pin::Pin::new(&mut *stream).poll_next(cx)).await
}

/// `file:///srv/Meine%20Musik` as a path.
fn path_of(uri: &str) -> Option<PathBuf> {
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
    fn an_address_becomes_a_path() {
        assert_eq!(
            path_of("file:///srv/Meine%20Musik"),
            Some("/srv/Meine Musik".into())
        );
        assert_eq!(path_of("smb://nas/x"), None);
        assert_eq!(path_of("file:///a%2"), None);
    }
}
