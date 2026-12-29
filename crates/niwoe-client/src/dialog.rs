//! Questions over the desktop's portal: a folder to choose, a name to save
//! under, printing. Each waits for the user, so ask on a thread.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

use niwoe_mime::uri;
use zbus::zvariant::{OwnedObjectPath, OwnedValue, Value};
use zbus::{MatchRule, MessageStream};

pub const PORTAL: &str = "org.freedesktop.portal.Desktop";
pub const PATH: &str = "/org/freedesktop/portal/desktop";

/// What a dialog answers: 0 for done, 1 for cancelled. `None`: the portal
/// went away.
pub type Answer = Option<(u32, HashMap<String, OwnedValue>)>;

/// Run `work` on this thread to its end.
pub fn block_on<T>(work: impl std::future::Future<Output = zbus::Result<T>>) -> zbus::Result<T> {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| zbus::Error::Failure(e.to_string()))?;
    runtime.block_on(work)
}

/// The user chooses a folder; `None` when none was. `accept` is written on
/// the button, `start` is where to begin.
pub fn folder(
    title: &str,
    accept: Option<&str>,
    start: Option<&Path>,
) -> zbus::Result<Option<PathBuf>> {
    let mut options = HashMap::from([
        ("directory", Value::from(true)),
        ("modal", Value::from(false)),
    ]);
    if let Some(accept) = accept {
        options.insert("accept_label", accept.into());
    }
    if let Some(start) = start {
        options.insert("current_folder", bytes(start).into());
    }
    let body = ("", title, options);
    block_on(ask("FileChooser", "OpenFile", &body)).map(chosen)
}

/// The user chooses a file that is there; `start` is where to begin.
pub fn file(title: &str, start: Option<&Path>) -> zbus::Result<Option<PathBuf>> {
    let mut options = HashMap::from([("modal", Value::from(false))]);
    if let Some(start) = start {
        options.insert("current_folder", bytes(start).into());
    }
    let body = ("", title, options);
    block_on(ask("FileChooser", "OpenFile", &body)).map(chosen)
}

/// The user chooses a place for a file, `name` in `dir` to begin with.
pub fn save(title: &str, dir: &Path, name: &str) -> zbus::Result<Option<PathBuf>> {
    let options = HashMap::from([
        ("current_name", Value::from(name)),
        ("current_folder", Value::from(bytes(dir))),
    ]);
    let body = ("", title, options);
    block_on(ask("FileChooser", "SaveFile", &body)).map(chosen)
}

/// A folder's name as the portal wants it: bytes, ended by a zero.
fn bytes(dir: &Path) -> Vec<u8> {
    let mut bytes = dir.as_os_str().as_encoded_bytes().to_vec();
    bytes.push(0);
    bytes
}

fn chosen(answer: Answer) -> Option<PathBuf> {
    let (_, results) = answer.filter(|(code, _)| *code == 0)?;
    let uris = results.get("uris")?.try_clone().ok()?;
    let uris: Vec<String> = uris.try_into().ok()?;
    uri::to_path(uris.first()?)
}

/// Call `method` of the portal's `part` and wait for the user.
pub async fn ask<B>(part: &str, method: &str, body: &B) -> zbus::Result<Answer>
where
    B: zbus::export::serde::Serialize + zbus::zvariant::DynamicType,
{
    let bus = zbus::Connection::session().await?;
    // The answer can come before the call returns, so listen first.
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

pub async fn next(stream: &mut MessageStream) -> Option<zbus::Result<zbus::Message>> {
    use zbus::export::futures_core::Stream;
    std::future::poll_fn(|cx| std::pin::Pin::new(&mut *stream).poll_next(cx)).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_folder_that_was_chosen_counts() {
        let answer = |code: u32, uri: &str| {
            let uris = OwnedValue::try_from(Value::from(vec![uri.to_owned()])).unwrap();
            chosen(Some((code, HashMap::from([("uris".to_owned(), uris)]))))
        };
        let path = "file:///run/media/mara/Gr%C3%BCn%20A";
        assert_eq!(answer(0, path), Some("/run/media/mara/Grün A".into()));
        assert_eq!(answer(1, path), None);
        assert_eq!(answer(0, "smb://nas/x"), None);
        assert_eq!(chosen(Some((0, HashMap::new()))), None);
        assert_eq!(chosen(None), None);
    }
}
