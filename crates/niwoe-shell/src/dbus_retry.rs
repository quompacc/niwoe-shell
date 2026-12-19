//! Keeps a D-Bus service of the shell up for the whole session.
//!
//! The notification daemon and the tray watcher each own a well-known bus
//! name on their own thread. Taking the name can fail (another daemon holds
//! it, the bus is not up yet) and a held name can be lost (the bus went
//! away, another owner replaced it). The shell never takes a name from its
//! owner ([`request_names`]): while another program holds it, the thread
//! waits for NameOwnerChanged to report it free. Other failures are tried
//! again after a growing pause that a lost name does not shorten. Sleeping
//! a dedicated D-Bus thread is not UI polling: the event loop is never
//! woken by it.

use std::future::Future;
use std::time::{Duration, Instant};

use tracing::{debug, info, warn};
use zbus::export::futures_core::Stream;
use zbus::{connection::Builder, fdo, Connection};

const FIRST_DELAY: Duration = Duration::from_secs(1);
const MAX_DELAY: Duration = Duration::from_secs(60);

/// Pause before the next attempt: doubles up to [`MAX_DELAY`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Backoff {
    next: Duration,
}

impl Default for Backoff {
    fn default() -> Self {
        Self { next: FIRST_DELAY }
    }
}

impl Backoff {
    pub(crate) fn next_delay(&mut self) -> Duration {
        let delay = self.next;
        self.next = (self.next * 2).min(MAX_DELAY);
        delay
    }

    pub(crate) fn reset(&mut self) {
        *self = Self::default();
    }
}

/// A connection builder that asks for its names politely: it never
/// replaces an owner, and another program may take the name over.
pub(crate) fn request_names(builder: Builder<'_>) -> Builder<'_> {
    builder
        .replace_existing_names(false)
        .allow_name_replacements(true)
}

/// Run `serve` again and again on `rt`. One call takes `name` and serves
/// until it is lost (`Ok`), or fails to come up (`Err`). While another
/// program owns the name the thread waits until it is free. Logs once per
/// change of state; repeated failures go to debug.
pub(crate) fn keep_serving<F, Fut>(
    label: &str,
    name: &str,
    rt: &tokio::runtime::Runtime,
    mut serve: F,
) -> !
where
    F: FnMut() -> Fut,
    Fut: Future<Output = zbus::Result<()>>,
{
    let mut backoff = Backoff::default();
    let mut state = State::Starting;
    loop {
        let started = Instant::now();
        match rt.block_on(serve()) {
            Ok(()) => {
                warn!("{label}: lost its bus name; not taking it back from a new owner");
                // Only a long stable run earns quick retries again.
                if started.elapsed() >= MAX_DELAY {
                    backoff.reset();
                }
                state = State::Starting;
            }
            Err(zbus::Error::NameTaken) => {
                if state != State::Waiting {
                    warn!("{label}: another program owns {name}; waiting until it is free");
                    state = State::Waiting;
                }
                match rt.block_on(until_name_free(name)) {
                    Ok(()) => info!("{label}: {name} is free; taking it"),
                    Err(error) => debug!(%error, "{label}: cannot watch {name}"),
                }
            }
            Err(error) if state == State::Failing => {
                debug!(%error, "{label}: still not on the bus")
            }
            Err(error) => {
                warn!(%error, "{label}: not on the bus; retrying with backoff");
                state = State::Failing;
            }
        }
        std::thread::sleep(backoff.next_delay());
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum State {
    Starting,
    Waiting,
    Failing,
}

/// Wait until `name` has no owner on the session bus. `Err` when that
/// cannot be watched (no bus, the connection closed).
async fn until_name_free(name: &str) -> zbus::Result<()> {
    let conn = Connection::session().await?;
    let dbus = fdo::DBusProxy::new(&conn).await?;
    // Subscribed before the check, so a release in between is not missed.
    let mut changes = dbus
        .receive_name_owner_changed_with_args(&[(0, name)])
        .await?;
    let bus_name = zbus::names::BusName::try_from(name)?;
    if !dbus.name_has_owner(bus_name).await? {
        return Ok(());
    }
    while let Some(signal) = next_signal(&mut changes).await {
        let Ok(args) = signal.args() else {
            continue;
        };
        if args.name().as_str() == name && args.new_owner().is_none() {
            return Ok(());
        }
    }
    Err(zbus::Error::Failure("bus connection closed".to_string()))
}

/// The next item of a signal stream.
pub(crate) async fn next_signal<S: Stream + Unpin>(stream: &mut S) -> Option<S::Item> {
    std::future::poll_fn(|cx| std::pin::Pin::new(&mut *stream).poll_next(cx)).await
}

/// True when a NameOwnerChanged for `name` means this connection lost it.
pub(crate) fn lost_name(
    changed: &str,
    new_owner: Option<&str>,
    name: &str,
    me: Option<&str>,
) -> bool {
    changed == name && new_owner != me
}

/// Wait until this connection no longer owns `name`, or the bus is gone.
pub(crate) async fn until_name_lost(conn: &Connection, name: &str) -> zbus::Result<()> {
    let dbus = fdo::DBusProxy::new(conn).await?;
    let mut changes = dbus
        .receive_name_owner_changed_with_args(&[(0, name)])
        .await?;
    let me = conn.unique_name().map(|n| n.to_string());
    while let Some(signal) = next_signal(&mut changes).await {
        let Ok(args) = signal.args() else {
            continue;
        };
        let new_owner = args.new_owner().as_ref().map(|owner| owner.to_string());
        if lost_name(
            args.name().as_str(),
            new_owner.as_deref(),
            name,
            me.as_deref(),
        ) {
            return Ok(());
        }
    }
    info!("{name}: bus connection closed");
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn backoff_doubles_up_to_a_minute_and_resets() {
        let mut backoff = Backoff::default();
        let delays: Vec<u64> = (0..8).map(|_| backoff.next_delay().as_secs()).collect();
        assert_eq!(delays, [1, 2, 4, 8, 16, 32, 60, 60]);
        backoff.reset();
        assert_eq!(backoff.next_delay(), FIRST_DELAY);
    }

    #[test]
    fn only_another_owner_or_none_means_the_name_is_lost() {
        let name = "org.freedesktop.Notifications";
        assert!(!lost_name(name, Some(":1.5"), name, Some(":1.5")));
        assert!(lost_name(name, Some(":1.9"), name, Some(":1.5")));
        assert!(lost_name(name, None, name, Some(":1.5")));
        assert!(!lost_name("org.other", None, name, Some(":1.5")));
    }
}
