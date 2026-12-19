//! Small readers of `/sys` that the shell and the lock share.

pub mod battery;
pub mod link;

pub use battery::{BatterySnapshot, ChargeState};
pub use link::Link;
