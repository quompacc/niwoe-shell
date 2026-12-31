//! GNOME's prompter (`org.gnome.keyring.SystemPrompter`): the keyring asks
//! through it to be unlocked, gcr's ssh agent for the password of a key. By
//! holding the name this dialog comes instead of `gcr-prompter`.
//!
//! A program begins on its object, is told `PromptReady`, asks with
//! `PerformPrompt` and gets the answer with the next `PromptReady`. Passwords
//! cross the bus encrypted; that part does Arch's own libgcr (`exchange.rs`).

use std::collections::HashMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use niwoe_i18n::t;
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use tokio::sync::oneshot;
use tracing::{debug, info, warn};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};
use zbus::{fdo, interface, message::Header, Connection};

use crate::ask::{paragraphs, Answer, Kind, Question};
use crate::dbus::DbusEvent;
use crate::details::sanitize;
use crate::exchange::Exchange;

const NAME: &str = "org.gnome.keyring.SystemPrompter";
const PATH: &str = "/org/gnome/keyring/Prompter";
const CALLBACK: &str = "org.gnome.keyring.internal.Prompter.Callback";
/// Programs that may prompt at the same time; more are refused.
const MOST: usize = 16;

/// Who asks: its name on the bus and its object.
type Caller = (String, OwnedObjectPath);

struct Prompt {
    exchange: Exchange,
    texts: HashMap<String, String>,
    new: bool,
    /// The question on the screen or waiting for it.
    asked: Option<String>,
    who: String,
}

#[derive(Clone)]
struct Prompter {
    tx: Sender<DbusEvent>,
    prompts: Arc<Mutex<HashMap<Caller, Prompt>>>,
}

fn caller(header: &Header<'_>, callback: ObjectPath<'_>) -> fdo::Result<Caller> {
    let sender = header
        .sender()
        .ok_or_else(|| fdo::Error::Failed("no sender".into()))?;
    Ok((sender.to_string(), callback.into()))
}

#[interface(name = "org.gnome.keyring.internal.Prompter")]
impl Prompter {
    async fn begin_prompting(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &Connection,
        callback: ObjectPath<'_>,
    ) -> fdo::Result<()> {
        let caller = caller(&header, callback)?;
        let who = program(bus, &caller.0).await;
        let exchange = Exchange::new().ok_or_else(|| fdo::Error::Failed("no libgcr".into()))?;
        let hello = exchange.begin();
        {
            let mut prompts = self.prompts.lock().unwrap();
            if prompts.len() >= MOST || prompts.contains_key(&caller) {
                return Err(fdo::Error::Failed("already prompting".into()));
            }
            let prompt = Prompt {
                exchange,
                texts: HashMap::new(),
                new: false,
                asked: None,
                who,
            };
            prompts.insert(caller.clone(), prompt);
        }
        // After the answer to this call: the caller waits for that first.
        let bus = bus.clone();
        tokio::spawn(async move { ready(&bus, &caller, "", None, &hello).await });
        Ok(())
    }

    async fn perform_prompt(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &Connection,
        callback: ObjectPath<'_>,
        kind: String,
        properties: HashMap<String, OwnedValue>,
        exchange: String,
    ) -> fdo::Result<()> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let caller = caller(&header, callback)?;
        let (reply, answer) = oneshot::channel();
        let (question, kind) = {
            let mut prompts = self.prompts.lock().unwrap();
            let prompt = prompts
                .get_mut(&caller)
                .filter(|prompt| prompt.asked.is_none())
                .ok_or_else(|| fdo::Error::Failed("not ready to prompt".into()))?;
            prompt.update(properties);
            let kind = match (kind.as_str(), prompt.new) {
                ("password", false) => Kind::Password,
                ("password", true) => Kind::New,
                ("confirm", _) => Kind::Confirm,
                _ => return Err(fdo::Error::InvalidArgs("unknown kind of prompt".into())),
            };
            if !prompt.exchange.receive(&exchange) {
                return Err(fdo::Error::InvalidArgs("invalid exchange".into()));
            }
            let id = format!("prompter-{}", NEXT.fetch_add(1, Ordering::Relaxed));
            prompt.asked = Some(id.clone());
            (prompt.question(id, kind, reply), kind)
        };
        let _ = self.tx.send(DbusEvent::Ask(question));
        let (bus, prompts) = (bus.clone(), self.prompts.clone());
        tokio::spawn(async move {
            let answer = answer.await.unwrap_or(Answer::No);
            let (said, strength, sealed) = {
                let mut prompts = prompts.lock().unwrap();
                // Taken back meanwhile.
                let Some(prompt) = prompts.get_mut(&caller) else {
                    return;
                };
                prompt.asked = None;
                // Without it the keyring takes a new password for an empty one.
                let strength = (kind == Kind::New && matches!(answer, Answer::Yes(_))).then_some(1);
                let word = match &answer {
                    Answer::Yes(word) if !word.is_empty() => Some(word.as_str()),
                    _ => None,
                };
                let said = if matches!(answer, Answer::Yes(_)) {
                    "yes"
                } else {
                    "no"
                };
                (said, strength, prompt.exchange.send(word))
            };
            ready(&bus, &caller, said, strength, &sealed).await;
        });
        Ok(())
    }

    async fn stop_prompting(
        &self,
        #[zbus(header)] header: Header<'_>,
        #[zbus(connection)] bus: &Connection,
        callback: ObjectPath<'_>,
    ) -> fdo::Result<()> {
        let caller = caller(&header, callback)?;
        if self.forget(|known| *known == caller) {
            let bus = bus.clone();
            tokio::spawn(async move { call(&bus, &caller, "PromptDone", &()).await });
        }
        Ok(())
    }
}

impl Prompter {
    /// Ends the prompts of these callers and takes their dialogs away.
    fn forget(&self, whose: impl Fn(&Caller) -> bool) -> bool {
        let mut prompts = self.prompts.lock().unwrap();
        let before = prompts.len();
        prompts.retain(|caller, prompt| {
            let gone = whose(caller);
            if let Some(cookie) = prompt.asked.take_if(|_| gone) {
                let _ = self.tx.send(DbusEvent::Cancel { cookie });
            }
            !gone
        });
        prompts.len() < before
    }
}

impl Prompt {
    /// Only what changed comes with a question.
    fn update(&mut self, properties: HashMap<String, OwnedValue>) {
        for (name, value) in properties {
            match (&name[..], &*value) {
                ("password-new", Value::Bool(new)) => self.new = *new,
                ("title" | "message" | "description" | "warning", Value::Str(text)) => {
                    self.texts.insert(name, text.to_string());
                }
                _ => {}
            }
        }
    }

    fn question(&self, id: String, kind: Kind, reply: oneshot::Sender<Answer>) -> Question {
        let text = |name: &str| self.texts.get(name).map_or("", |text| text.trim());
        // The window's title is the short name of it; a yes or no answers the
        // sentence below.
        let title = match kind {
            Kind::Confirm => [text("message"), text("title"), t!("Please confirm")],
            _ => [text("title"), text("message"), t!("Password needed")],
        };
        let title = title.into_iter().find(|text| !text.is_empty());
        if let Some((key, wrong)) = ssh_key(text("description")).filter(|_| kind == Kind::Password)
        {
            return Question {
                id,
                kind,
                title: t!("Unlock an SSH key").to_owned(),
                paragraphs: paragraphs(key),
                subline: t!("Asked by {program}", program = self.who),
                wrong: if wrong { t!("Wrong password") } else { "" }.to_owned(),
                reply,
            };
        }
        Question {
            id,
            kind,
            title: sanitize(title.unwrap_or_default()),
            paragraphs: paragraphs(text("description")),
            subline: t!("Asked by {program}", program = self.who),
            wrong: sanitize(text("warning")),
            reply,
        }
    }
}

/// The key ssh-add asks for, and whether the last password was wrong. gcr
/// puts ssh-add's English line into a sentence of its own.
fn ssh_key(text: &str) -> Option<(&str, bool)> {
    let asked = |line: &'static str| text.split_once(line).map(|(_, key)| key);
    let (key, wrong) = match asked("Bad passphrase, try again for ") {
        Some(key) => (key, true),
        None => (asked("Enter passphrase for ")?, false),
    };
    let end = key
        .rfind(": ")
        .or_else(|| key.rfind(':'))
        .unwrap_or(key.len());
    Some((key[..end].trim(), wrong))
}

/// The program behind a name on the bus.
async fn program(bus: &Connection, name: &str) -> String {
    let asked = async {
        let pid = fdo::DBusProxy::new(bus)
            .await?
            .get_connection_unix_process_id(name.try_into()?)
            .await?;
        zbus::Result::Ok(pid)
    };
    asked
        .await
        .ok()
        .and_then(|pid| std::fs::read_link(format!("/proc/{pid}/exe")).ok())
        .and_then(|path| Some(sanitize(&path.file_name()?.to_string_lossy())))
        .unwrap_or_else(|| "?".to_owned())
}

async fn ready(
    bus: &Connection,
    caller: &Caller,
    said: &str,
    strength: Option<i32>,
    exchange: &str,
) {
    // libgcr unwraps what it gets twice (gcr-system-prompt.c).
    let wrapped = |much: i32| Value::Value(Box::new(Value::from(much)));
    let strength = strength.map(|much| ("password-strength", wrapped(much)));
    let properties: HashMap<&str, Value<'_>> = strength.into_iter().collect();
    call(bus, caller, "PromptReady", &(said, properties, exchange)).await;
}

async fn call<B>(bus: &Connection, (name, path): &Caller, method: &str, body: &B)
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    let sent = bus.call_method(Some(name.as_str()), path, Some(CALLBACK), method, body);
    if let Err(error) = sent.await {
        // Usual for PromptDone: many callers are gone by then.
        debug!(%error, method, "prompter: the caller did not take it");
    }
}

/// Serves the prompter for the whole session, on a thread of its own.
pub fn spawn(tx: Sender<DbusEvent>) {
    if Exchange::new().is_none() {
        warn!("prompter: no libgcr; the keyring asks with its own dialog");
        return;
    }
    let serve = move || {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?;
        runtime.block_on(run(tx))
    };
    let thread = std::thread::Builder::new().name("prompter".to_owned());
    let started = thread.spawn(move || {
        if let Err(error) = serve() {
            warn!(%error, "prompter: ended; the keyring asks with its own dialog");
        }
    });
    if let Err(error) = started {
        warn!(%error, "prompter: no thread");
    }
}

async fn run(tx: Sender<DbusEvent>) -> zbus::Result<()> {
    use futures_util::StreamExt;
    let prompter = Prompter {
        tx,
        prompts: Arc::default(),
    };
    let bus = zbus::connection::Builder::session()?
        .serve_at(PATH, prompter.clone())?
        .build()
        .await?;
    let proxy = fdo::DBusProxy::new(&bus).await?;
    let mut gone = proxy.receive_name_owner_changed().await?;
    // Waits in line when gcr-prompter is just asking something.
    let got = bus
        .request_name_with_flags(NAME, fdo::RequestNameFlags::ReplaceExisting.into())
        .await?;
    info!(?got, "prompter: serving");
    while let Some(change) = gone.next().await {
        let change = change.args()?;
        if change.new_owner().is_none() {
            prompter.forget(|(name, _)| name == change.name().as_str());
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::ssh_key;

    #[test]
    fn the_ssh_key_is_found_in_what_gcr_says() {
        let said = |line: &str| {
            format!("An application wants access to the private key “{line}”, but it is locked")
        };
        assert_eq!(
            ssh_key(&said("Enter passphrase for /home/mara/.ssh/id: ")),
            Some(("/home/mara/.ssh/id", false))
        );
        assert_eq!(
            ssh_key(&said("Bad passphrase, try again for /home/mara/.ssh/id: ")),
            Some(("/home/mara/.ssh/id", true))
        );
        assert_eq!(ssh_key("Der Schlüsselbund ist gesperrt"), None);
    }
}
