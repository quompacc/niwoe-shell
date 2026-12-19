//! Keeps a D-Bus service of the shell up for the whole session.
//!
//! The notification daemon and the tray watcher each own a well-known bus
//! name on their own thread. Taking the name can fail (another daemon holds
//! it, the bus is not up yet) and a held name can be lost (the bus went
//! away, another owner replaced it). Instead of giving up, the thread tries
//! again after a growing pause. Sleeping a dedicated D-Bus thread is not UI
//! polling: the event loop is never woken by it.

use std::future::Future;
use std::time::Duration;

use tracing::{debug, info, warn};
use zbus::export::futures_core::Stream;
use zbus::{fdo, Connection};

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

/// Run `serve` again and again on `rt`. One call takes the name and serves
/// until it is lost (`Ok`), or fails to come up (`Err`). Logs once per
/// change between serving and failing; repeated failures go to debug.
pub(crate) fn keep_serving<F, Fut>(label: &str, rt: &tokio::runtime::Runtime, mut serve: F) -> !
where
    F: FnMut() -> Fut,
    Fut: Future<Output = zbus::Result<()>>,
{
    let mut backoff = Backoff::default();
    let mut failing = false;
    loop {
        match rt.block_on(serve()) {
            Ok(()) => {
                warn!("{label}: lost its bus name; taking it again");
                backoff.reset();
                failing = false;
            }
            Err(error) if failing => debug!(%error, "{label}: still not on the bus"),
            Err(error) => {
                warn!(%error, "{label}: not on the bus; retrying with backoff");
                failing = true;
            }
        }
        std::thread::sleep(backoff.next_delay());
    }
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
