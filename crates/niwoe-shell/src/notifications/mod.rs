// Phase A1 — notification daemon (`org.freedesktop.Notifications`).
//
// Split:
//   state.rs — wire data model (Notification, Urgency, expiry helpers)
//   dbus.rs  — zbus interface implementation + the dbus thread
//   preview.rs — the picture of a notification, decoded off the main loop
//
// Entry point: call `notifications::spawn()` once from shell main; it
// returns a calloop `Channel` you register with the loop. The
// resulting events ([`dbus::DbusEvent`]) are processed inline.

pub mod center;
pub mod dbus;
mod intake;
pub mod preview;
pub mod state;

pub use center::NotificationCenter;
pub use dbus::{spawn, DbusEvent, Link};
pub use state::Notification;
