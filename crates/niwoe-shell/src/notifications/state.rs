// Notification state: the wire data model we receive from dbus and the
// queue the shell main loop renders: title, body, app, urgency, expire
// timeout, actions and a preview picture.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

pub use super::preview::Preview;

/// Default time a notification stays on screen if the sender did not
/// specify an `expire_timeout`. The freedesktop spec says -1 means
/// "server-default", 0 means "never expire". We treat positive ms as
/// authoritative.
pub const DEFAULT_EXPIRE_MS: i32 = niwoe_tokens::Notifications::DEFAULT.default_expire_ms as i32;

/// The id of the shell's own notices. The dbus side counts up from 1 and
/// never gets here.
pub const SHELL_NOTICE_ID: u32 = u32::MAX;

/// `urgency` hint from the freedesktop spec.
/// 0 = low, 1 = normal, 2 = critical. Anything else maps to Normal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Urgency {
    Low,
    #[default]
    Normal,
    Critical,
}

impl Urgency {
    pub fn from_byte(b: u8) -> Self {
        match b {
            0 => Urgency::Low,
            2 => Urgency::Critical,
            _ => Urgency::Normal,
        }
    }
}

/// One in-flight notification, populated from a successful
/// `org.freedesktop.Notifications.Notify` call.
#[derive(Debug, Clone)]
pub struct Notification {
    /// Server-assigned ID, monotonically increasing from 1. 0 is reserved
    /// by the spec as "not a valid id". We use this for CloseNotification
    /// lookups and for the NotificationClosed signal.
    pub id: u32,
    /// `app_name` from the caller — usually the sending app's binary
    /// or freedesktop ID. Used as a small label above the title.
    pub app: String,
    /// `summary` field — the one-line title. Rendered prominently.
    pub title: String,
    /// `body` field — multi-line message body. Optional (may be empty).
    pub body: String,
    pub urgency: Urgency,
    pub created_at: Instant,
    /// Effective expiry duration after which the popup auto-dismisses.
    /// `None` means "never auto-expire" (= the sender passed 0).
    pub expires_in: Option<Duration>,
    /// Buttons, in the sender's order, without the `default` action.
    pub actions: Vec<Action>,
    /// The sender offered a `default` action: a click on the toast invokes
    /// it.
    pub default_action: bool,
    /// The picture from the `image-data` or `image-path` hint, already
    /// scaled down off the main loop.
    pub image: Option<Arc<Preview>>,
    /// The file of a shell notice: what its actions open.
    pub file: Option<PathBuf>,
}

/// One button of a notification (freedesktop `actions`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Action {
    pub key: String,
    pub label: String,
}

/// Why a notification closed (`NotificationClosed`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CloseReason {
    Expired = 1,
    Dismissed = 2,
    Closed = 3,
}

/// What the main loop tells the sender of a notification.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Signal {
    ActionInvoked(u32, String),
    Closed(u32, CloseReason),
}

impl Notification {
    /// A notification with only the essentials; the rest empty.
    pub fn new(id: u32, app: &str, title: &str, body: &str, expires_in: Option<Duration>) -> Self {
        Self {
            id,
            app: app.into(),
            title: title.into(),
            body: body.into(),
            urgency: Urgency::Normal,
            created_at: Instant::now(),
            expires_in,
            actions: Vec::new(),
            default_action: false,
            image: None,
            file: None,
        }
    }

    /// True if `created_at + expires_in` is in the past.
    pub fn is_expired(&self, now: Instant) -> bool {
        match self.expires_in {
            Some(ttl) => now.saturating_duration_since(self.created_at) >= ttl,
            None => false,
        }
    }
}

/// Compute the effective `expires_in` from a freedesktop `expire_timeout`
/// (signed ms, with -1 = server-default and 0 = never).
pub fn expires_in_from_timeout(timeout_ms: i32) -> Option<Duration> {
    match timeout_ms {
        0 => None,
        t if t < 0 => Some(Duration::from_millis(DEFAULT_EXPIRE_MS as u64)),
        t => Some(Duration::from_millis(t as u64)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timeout_zero_means_never() {
        assert_eq!(expires_in_from_timeout(0), None);
    }

    #[test]
    fn timeout_negative_means_default() {
        assert_eq!(
            expires_in_from_timeout(-1),
            Some(Duration::from_millis(DEFAULT_EXPIRE_MS as u64))
        );
    }

    #[test]
    fn timeout_positive_used_as_is() {
        assert_eq!(
            expires_in_from_timeout(3_000),
            Some(Duration::from_millis(3_000))
        );
    }

    #[test]
    fn urgency_byte_mapping() {
        assert_eq!(Urgency::from_byte(0), Urgency::Low);
        assert_eq!(Urgency::from_byte(1), Urgency::Normal);
        assert_eq!(Urgency::from_byte(2), Urgency::Critical);
        // Anything else => Normal (defensive).
        assert_eq!(Urgency::from_byte(7), Urgency::Normal);
    }

    #[test]
    fn expired_when_ttl_elapsed() {
        let now = Instant::now();
        let n = Notification {
            created_at: now - Duration::from_millis(10_000),
            ..Notification::new(1, "test", "t", "b", Some(Duration::from_millis(5_000)))
        };
        assert!(n.is_expired(now));
    }

    #[test]
    fn never_expires_with_none() {
        let now = Instant::now();
        let n = Notification {
            created_at: now - Duration::from_secs(3600),
            ..Notification::new(1, "test", "t", "b", None)
        };
        assert!(!n.is_expired(now));
    }
}
