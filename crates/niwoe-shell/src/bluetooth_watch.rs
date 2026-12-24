//! Listens to BlueZ: a device that connects or leaves shows at once, and
//! known headphones are called when the session starts or the adapter is
//! switched on. One thread that sleeps on the bus; nothing polls.

use std::collections::HashMap;
use std::time::Duration;

use zbus::message::Type;
use zbus::zvariant::{OwnedValue, Value};
use zbus::{MatchRule, Message, MessageStream};

/// BlueZ reports a connection in several signals; one read for all.
const SETTLE: Duration = Duration::from_millis(300);
/// Before listening again after the bus went away.
const PAUSE: Duration = Duration::from_secs(30);

/// Changes of these are shown. A search also reports signal strengths, many
/// times a second.
const SHOWN: [&str; 7] = [
    "Powered",
    "Discovering",
    "Connected",
    "Paired",
    "Bonded",
    "Alias",
    // The battery's.
    "Percentage",
];

pub(crate) fn start() {
    let spawned = std::thread::Builder::new()
        .name("niwoe-bluetooth".into())
        .spawn(|| {
            let runtime = match tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            {
                Ok(runtime) => runtime,
                Err(error) => {
                    tracing::warn!(%error, "bluetooth: no runtime");
                    return;
                }
            };
            call_known_devices();
            loop {
                if let Err(error) = runtime.block_on(listen()) {
                    tracing::debug!(%error, "bluetooth: not listening");
                }
                std::thread::sleep(PAUSE);
            }
        });
    if let Err(error) = spawned {
        tracing::warn!(%error, "bluetooth: watcher not started");
    }
}

/// Off this thread: a device that is not there takes seconds to give up.
fn call_known_devices() {
    let _ = std::thread::Builder::new()
        .name("niwoe-bluetooth-call".into())
        .spawn(crate::bluetooth::reconnect_audio);
}

async fn listen() -> zbus::Result<()> {
    let connection = zbus::Connection::system().await?;
    let rule = MatchRule::builder()
        .msg_type(Type::Signal)
        .sender("org.bluez")?
        .build();
    let mut signals = MessageStream::for_match_rule(rule, &connection, None).await?;
    while let Some(message) = crate::dbus_retry::next_signal(&mut signals).await {
        let mut news = read(&message?);
        if !news.shown {
            continue;
        }
        let settled = tokio::time::sleep(SETTLE);
        tokio::pin!(settled);
        loop {
            tokio::select! {
                () = &mut settled => break,
                next = crate::dbus_retry::next_signal(&mut signals) => match next {
                    Some(message) => news.powered |= read(&message?).powered,
                    None => break,
                },
            }
        }
        if news.powered {
            call_known_devices();
        }
        crate::bluetooth::changed();
    }
    Ok(())
}

#[derive(Debug, Default, PartialEq, Eq)]
struct News {
    /// Something the shell shows.
    shown: bool,
    /// The adapter was switched on.
    powered: bool,
}

fn read(message: &Message) -> News {
    let header = message.header();
    match header.member().map(|member| member.as_str()) {
        Some("InterfacesAdded" | "InterfacesRemoved") => News {
            shown: true,
            powered: false,
        },
        Some("PropertiesChanged") => message
            .body()
            .deserialize::<(String, HashMap<String, OwnedValue>, Vec<String>)>()
            .map(|(_, changed, _)| news(&changed))
            .unwrap_or_default(),
        _ => News::default(),
    }
}

fn news(changed: &HashMap<String, OwnedValue>) -> News {
    News {
        shown: SHOWN.iter().any(|name| changed.contains_key(*name)),
        powered: changed
            .get("Powered")
            .is_some_and(|value| matches!(**value, Value::Bool(true))),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn changed(name: &str, value: Value<'_>) -> HashMap<String, OwnedValue> {
        HashMap::from([(name.to_string(), value.try_to_owned().unwrap())])
    }

    #[test]
    fn signal_strengths_are_no_news_and_connections_are() {
        assert_eq!(news(&changed("RSSI", Value::I16(-60))), News::default());
        let connected = news(&changed("Connected", Value::Bool(true)));
        assert!(connected.shown && !connected.powered);
    }

    #[test]
    fn only_switching_on_calls_the_known_devices() {
        assert!(news(&changed("Powered", Value::Bool(true))).powered);
        let off = news(&changed("Powered", Value::Bool(false)));
        assert!(off.shown && !off.powered);
    }
}
