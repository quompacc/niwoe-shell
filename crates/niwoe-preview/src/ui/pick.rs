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
    // A folder's name as the portal wants it: bytes, ended by a zero.
    let mut dir = dir.as_os_str().as_encoded_bytes().to_vec();
    dir.push(0);
    let options = HashMap::from([
        ("current_name", Value::from(name)),
        ("current_folder", Value::from(dir)),
    ]);
    let body = ("", t!("Save as"), options);
    let answer = portal("FileChooser", "SaveFile", &body).await?;
    let Some((code, results)) = answer else {
        return Ok(None);
    };
    let uris: Vec<String> = results
        .get("uris")
        .and_then(|v| v.try_clone().ok())
        .and_then(|v| v.try_into().ok())
        .unwrap_or_default();
    let first = uris.first().filter(|_| code == 0);
    Ok(first.and_then(|u| niwoe_folder::uri::to_path(u)))
}

/// What a dialog of the portal answers: 0 for done, 1 for cancelled.
pub type Answer = Option<(u32, HashMap<String, OwnedValue>)>;

/// Call `method` of the portal's `part` and wait for the user.
pub async fn portal<B>(part: &str, method: &str, body: &B) -> zbus::Result<Answer>
where
    B: zbus::export::serde::Serialize + zbus::zvariant::DynamicType,
{
    let bus = zbus::Connection::session().await?;
    let rule = MatchRule::builder()
        .msg_type(zbus::message::Type::Signal)
        .sender(PORTAL)?
        .interface("org.freedesktop.portal.Request")?
        .member("Response")?
        .build();
    let mut answers = MessageStream::for_match_rule(rule, &bus, Some(16)).await?;
    let part = format!("org.freedesktop.portal.{part}");
    let request: OwnedObjectPath = bus
        .call_method(Some(PORTAL), PATH, Some(part.as_str()), method, body)
        .await?
        .body()
        .deserialize()?;
    while let Some(answer) = next(&mut answers).await {
        let answer = answer?;
        if answer.header().path().map(|p| p.as_str()) == Some(request.as_str()) {
            return Ok(Some(answer.body().deserialize()?));
        }
    }
    Ok(None)
}

async fn next(stream: &mut MessageStream) -> Option<zbus::Result<zbus::Message>> {
    use zbus::export::futures_core::Stream;
    std::future::poll_fn(|cx| std::pin::Pin::new(&mut *stream).poll_next(cx)).await
}
