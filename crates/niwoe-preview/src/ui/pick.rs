//! Under which name to save: NIWOE's file dialog, asked over the portal
//! on a thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use niwoe_i18n::t;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, MessageStream};

const PORTAL: &str = "org.freedesktop.portal.Desktop";
const PATH: &str = "/org/freedesktop/portal/desktop";

type Picked = Result<Option<PathBuf>, String>;

/// Ask for a place; `path` is where the text is now.
pub fn name(path: Option<PathBuf>, name: String, then: impl FnOnce(Picked) + Send + 'static) {
    super::in_thread("save-as", move || {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let dir = path.as_deref().and_then(Path::parent).map(Path::to_owned);
        let name = match path {
            Some(_) => name,
            None => format!("{name}.txt"),
        };
        let asked = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .map_err(|e| e.to_string())
            .and_then(|runtime| {
                let dir = dir.or(home).unwrap_or_else(|| "/".into());
                runtime
                    .block_on(ask(&dir, &name))
                    .map_err(|e| e.to_string())
            });
        if let Err(e) = &asked {
            tracing::warn!("save dialog: {e}");
        }
        then(asked);
    });
}

async fn ask(dir: &Path, name: &str) -> zbus::Result<Option<PathBuf>> {
    let bus = zbus::Connection::session().await?;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(PORTAL)?
        .interface("org.freedesktop.portal.Request")?
        .member("Response")?
        .build();
    let mut answers = MessageStream::for_match_rule(rule, &bus, Some(16)).await?;
    // A folder's name as the portal wants it: bytes, ended by a zero.
    let mut dir = dir.as_os_str().as_encoded_bytes().to_vec();
    dir.push(0);
    let options = HashMap::from([
        ("current_name", Value::from(name)),
        ("current_folder", Value::from(dir)),
    ]);
    let request: OwnedObjectPath = bus
        .call_method(
            Some(PORTAL),
            PATH,
            Some("org.freedesktop.portal.FileChooser"),
            "SaveFile",
            &("", t!("Save as"), options),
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
        return Ok(first.and_then(|u| niwoe_folder::uri::to_path(u)));
    }
    Ok(None)
}

async fn next(stream: &mut MessageStream) -> Option<zbus::Result<zbus::Message>> {
    use zbus::export::futures_core::Stream;
    std::future::poll_fn(|cx| std::pin::Pin::new(&mut *stream).poll_next(cx)).await
}
