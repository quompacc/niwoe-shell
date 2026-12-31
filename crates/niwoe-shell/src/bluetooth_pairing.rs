//! Pairing with a device that has a code: a phone shows one to compare, a
//! keyboard wants one typed. BlueZ asks an agent for it. Ours is there only
//! while a pairing the user started runs, and answers for that device alone,
//! so nobody pairs from outside. The question goes to the main loop through
//! [`take_news`], the answer comes back in its [`Ask`].

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use niwoe_i18n::t;
use tokio::sync::{oneshot, Notify};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue};
use zbus::{interface, Connection};

const BLUEZ: &str = "org.bluez";
const AGENT_PATH: &str = "/org/niwoe/BluetoothAgent";
/// Reading a code and typing it on the other device takes a while.
const TIMEOUT: Duration = Duration::from_secs(90);
/// The longest code there is, of old devices.
pub(crate) const MAX_CODE: usize = 16;

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Question {
    /// Both devices show this code.
    Compare(String),
    /// The code is typed on the device.
    TypeThere(String),
    /// The device has a code that is typed here.
    TypeHere,
    /// Nothing to answer: it did not work.
    Failed,
}

/// A question on screen. Gone without an answer, it ends the pairing.
#[derive(Debug)]
pub(crate) struct Ask {
    pub(crate) device: String,
    pub(crate) question: Question,
    answer: Option<oneshot::Sender<String>>,
    cancel: Option<Arc<Notify>>,
}

impl Ask {
    /// "Yes", with what was typed.
    pub(crate) fn accept(mut self, typed: &str) {
        self.cancel = None;
        if let Some(answer) = self.answer.take() {
            let _ = answer.send(typed.to_string());
        }
    }

    pub(crate) fn note(&self) -> &'static str {
        match self.question {
            Question::Compare(_) => t!("Does the device show the same code?"),
            Question::TypeThere(_) => t!("Type this code on the device, then Enter"),
            Question::TypeHere => t!("Enter the code of the device"),
            Question::Failed => t!("The device did not pair. Is it on and ready to pair?"),
        }
    }

    /// Whether there is something to say yes to.
    pub(crate) fn has_yes(&self) -> bool {
        matches!(self.question, Question::Compare(_) | Question::TypeHere)
    }
}

impl Drop for Ask {
    fn drop(&mut self) {
        if let Some(cancel) = self.cancel.take() {
            cancel.notify_one();
        }
    }
}

#[derive(Debug)]
pub(crate) enum News {
    Ask(Ask),
    /// The pairing ended; its question goes.
    Over,
}

static NEWS: Mutex<Option<News>> = Mutex::new(None);

pub(crate) fn take_news() -> Option<News> {
    NEWS.lock().unwrap_or_else(|e| e.into_inner()).take()
}

fn tell(news: News) {
    // The one before is dropped after the lock is free.
    let _before = NEWS.lock().unwrap_or_else(|e| e.into_inner()).replace(news);
    crate::wake::wake();
}

#[derive(Debug, zbus::DBusError)]
#[zbus(prefix = "org.bluez.Error")]
enum Refused {
    #[zbus(error)]
    ZBus(zbus::Error),
    Rejected(String),
}

struct Agent {
    path: OwnedObjectPath,
    name: String,
    cancel: Arc<Notify>,
}

impl Agent {
    /// BlueZ also brings what other devices ask while ours is the only agent.
    fn check(&self, device: &ObjectPath<'_>) -> Result<(), Refused> {
        if self.path.as_str() == device.as_str() {
            return Ok(());
        }
        tracing::warn!("bluetooth: another device asked while pairing; refused");
        Err(Refused::Rejected("not the chosen device".into()))
    }

    fn show(&self, question: Question, answer: Option<oneshot::Sender<String>>) {
        tell(News::Ask(Ask {
            device: self.name.clone(),
            question,
            answer,
            cancel: Some(self.cancel.clone()),
        }));
    }

    async fn ask(&self, question: Question) -> Result<String, Refused> {
        let (answer, answered) = oneshot::channel();
        self.show(question, Some(answer));
        answered
            .await
            .map_err(|_| Refused::Rejected("the user said no".into()))
    }
}

#[interface(name = "org.bluez.Agent1")]
impl Agent {
    async fn request_confirmation(
        &self,
        device: ObjectPath<'_>,
        passkey: u32,
    ) -> Result<(), Refused> {
        self.check(&device)?;
        self.ask(Question::Compare(six_digits(passkey)))
            .await
            .map(|_| ())
    }

    /// Comes again with every key typed on the device.
    fn display_passkey(
        &self,
        device: ObjectPath<'_>,
        passkey: u32,
        entered: u16,
    ) -> Result<(), Refused> {
        self.check(&device)?;
        if entered == 0 {
            self.show(Question::TypeThere(six_digits(passkey)), None);
        }
        Ok(())
    }

    fn display_pin_code(&self, device: ObjectPath<'_>, pincode: String) -> Result<(), Refused> {
        self.check(&device)?;
        let shown = pincode.chars().filter(|c| !c.is_control());
        self.show(Question::TypeThere(shown.take(MAX_CODE).collect()), None);
        Ok(())
    }

    async fn request_pin_code(&self, device: ObjectPath<'_>) -> Result<String, Refused> {
        self.check(&device)?;
        self.ask(Question::TypeHere).await
    }

    async fn request_passkey(&self, device: ObjectPath<'_>) -> Result<u32, Refused> {
        self.check(&device)?;
        let typed = self.ask(Question::TypeHere).await?;
        passkey(&typed).ok_or_else(|| Refused::Rejected("not a code of six digits".into()))
    }

    /// A device without a screen or keys, like headphones: the user chose it.
    fn request_authorization(&self, device: ObjectPath<'_>) -> Result<(), Refused> {
        self.check(&device)
    }

    fn authorize_service(&self, device: ObjectPath<'_>, _uuid: String) -> Result<(), Refused> {
        self.check(&device)
    }

    fn cancel(&self) {
        tell(News::Over);
    }

    fn release(&self) {}
}

fn six_digits(code: u32) -> String {
    let code = format!("{code:06}");
    let (first, rest) = code.split_at(3);
    format!("{first} {rest}")
}

fn passkey(typed: &str) -> Option<u32> {
    let digits: String = typed.chars().filter(|c| !c.is_whitespace()).collect();
    let plain = (1..=6).contains(&digits.len()) && digits.bytes().all(|b| b.is_ascii_digit());
    digits.parse().ok().filter(|_| plain)
}

/// Pairs with the device `addr` of the adapter `controller`. Blocking, for a
/// worker. Whether it is paired now; what went wrong is shown.
pub(crate) fn pair(controller: &str, addr: &str) -> bool {
    let runtime = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build();
    let result = match runtime {
        Ok(runtime) => runtime.block_on(run(controller, addr)),
        Err(error) => Err(zbus::Error::InputOutput(Arc::new(error))),
    };
    let paired = matches!(result, Ok((_, End::Paired)));
    let failed = |device: String| {
        News::Ask(Ask {
            device,
            question: Question::Failed,
            answer: None,
            cancel: None,
        })
    };
    match result {
        Ok((_, End::Paired)) => tell(News::Over),
        Ok((_, End::Cancelled)) => tell(News::Over),
        Ok((name, End::Failed)) => tell(failed(name)),
        Err(error) => {
            tracing::warn!(%error, "bluetooth: pairing");
            tell(failed(addr.to_string()));
        }
    }
    paired
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    Paired,
    Cancelled,
    Failed,
}

type Objects = HashMap<OwnedObjectPath, HashMap<String, HashMap<String, OwnedValue>>>;

/// The device's path below that adapter, and its name.
fn find(objects: &Objects, controller: &str, addr: &str) -> Option<(OwnedObjectPath, String)> {
    let text = |path: &OwnedObjectPath, interface: &str, key: &str| {
        let value = objects.get(path)?.get(interface)?.get(key)?;
        value.downcast_ref::<String>().ok()
    };
    let adapter = objects
        .keys()
        .find(|path| text(path, "org.bluez.Adapter1", "Address").as_deref() == Some(controller))?;
    let below = format!("{}/", adapter.as_str());
    let device = objects.keys().find(|path| {
        path.as_str().starts_with(&below)
            && text(path, "org.bluez.Device1", "Address").as_deref() == Some(addr)
    })?;
    let name = text(device, "org.bluez.Device1", "Alias").unwrap_or_else(|| addr.to_string());
    Some((device.clone(), name))
}

async fn run(controller: &str, addr: &str) -> zbus::Result<(String, End)> {
    let bus = Connection::system().await?;
    let manager = Some("org.freedesktop.DBus.ObjectManager");
    let reply = bus
        .call_method(Some(BLUEZ), "/", manager, "GetManagedObjects", &())
        .await?;
    let objects: Objects = reply.body().deserialize()?;
    let Some((path, name)) = find(&objects, controller, addr) else {
        return Ok((addr.to_string(), End::Failed));
    };
    let cancel = Arc::new(Notify::new());
    let agent = Agent {
        path: path.clone(),
        name: name.clone(),
        cancel: cancel.clone(),
    };
    bus.object_server().at(AGENT_PATH, agent).await?;
    let agents = Some("org.bluez.AgentManager1");
    let ours = (ObjectPath::try_from(AGENT_PATH)?, "KeyboardDisplay");
    bus.call_method(Some(BLUEZ), "/org/bluez", agents, "RegisterAgent", &ours)
        .await?;

    // BlueZ forgets the agent when this connection ends.
    let device = Some("org.bluez.Device1");
    let end = tokio::select! {
        done = bus.call_method(Some(BLUEZ), &path, device, "Pair", &()) => match done {
            Ok(_) => End::Paired,
            Err(error) => {
                tracing::warn!(%error, "bluetooth: not paired");
                // The user's own no comes back as a failure too.
                let own = tokio::time::timeout(Duration::ZERO, cancel.notified()).await;
                if own.is_ok() { End::Cancelled } else { End::Failed }
            }
        },
        () = cancel.notified() => {
            let _ = bus.call_method(Some(BLUEZ), &path, device, "CancelPairing", &()).await;
            End::Cancelled
        }
        () = tokio::time::sleep(TIMEOUT) => {
            let _ = bus.call_method(Some(BLUEZ), &path, device, "CancelPairing", &()).await;
            End::Failed
        }
    };
    Ok((name, end))
}

#[cfg(test)]
mod tests {
    use super::*;
    use zbus::zvariant::Value;

    fn agent() -> Agent {
        Agent {
            path: OwnedObjectPath::try_from("/org/bluez/hci0/dev_AA").unwrap(),
            name: "Phone".into(),
            cancel: Arc::new(Notify::new()),
        }
    }

    #[test]
    fn only_the_chosen_device_is_answered() {
        let (agent, path) = (agent(), |p| ObjectPath::try_from(p).unwrap());
        let asks = |p| agent.request_authorization(path(p)).is_ok();
        assert!(asks("/org/bluez/hci0/dev_AA"));
        assert!(!asks("/org/bluez/hci0/dev_BB"));
        assert!(!asks("/org/bluez/hci0/dev_AA/service0"));
        let other = path("/org/bluez/hci0/dev_BB");
        assert!(agent
            .authorize_service(other.clone(), String::new())
            .is_err());
        assert!(agent.display_passkey(other, 1, 0).is_err());
    }

    #[test]
    fn codes_keep_their_zeros_and_only_digits_are_one() {
        assert_eq!(six_digits(42), "000 042");
        assert_eq!(passkey("000 042"), Some(42));
        for wrong in ["", "12a", "+12", "1234567", "-1"] {
            assert_eq!(passkey(wrong), None, "{wrong}");
        }
    }

    fn ask(cancel: &Arc<Notify>) -> (Ask, oneshot::Receiver<String>) {
        let (answer, answered) = oneshot::channel();
        let ask = Ask {
            device: "Phone".into(),
            question: Question::Compare("1".into()),
            answer: Some(answer),
            cancel: Some(cancel.clone()),
        };
        (ask, answered)
    }

    #[tokio::test]
    async fn a_question_that_goes_unanswered_ends_the_pairing() {
        let cancel = Arc::new(Notify::new());
        let gone = || tokio::time::timeout(Duration::ZERO, cancel.notified());
        let (yes, answered) = ask(&cancel);
        yes.accept("");
        assert!(answered.await.is_ok() && gone().await.is_err());
        let (no, answered) = ask(&cancel);
        drop(no);
        assert!(answered.await.is_err() && gone().await.is_ok());
    }

    #[test]
    fn the_device_is_the_one_below_the_adapter_in_use() {
        let mut objects = Objects::new();
        let mut put = |path: &str, interface: &str, address: &str| {
            let value = |text: &str| Value::from(text).try_to_owned().unwrap();
            let facts = HashMap::from([
                ("Address".to_string(), value(address)),
                ("Alias".to_string(), value(path)),
            ]);
            objects.insert(
                OwnedObjectPath::try_from(path).unwrap(),
                HashMap::from([(interface.to_string(), facts)]),
            );
        };
        for (adapter, address) in [("/org/bluez/hci0", "A0"), ("/org/bluez/hci1", "A1")] {
            put(adapter, "org.bluez.Adapter1", address);
            put(&format!("{adapter}/dev_D"), "org.bluez.Device1", "D");
        }
        let (path, name) = find(&objects, "A1", "D").unwrap();
        assert_eq!(path.as_str(), "/org/bluez/hci1/dev_D");
        assert_eq!(name, "/org/bluez/hci1/dev_D");
        assert!(find(&objects, "A2", "D").is_none() && find(&objects, "A0", "E").is_none());
    }
}
