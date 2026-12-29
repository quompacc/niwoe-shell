//! KeePass databases (`.kdbx`) without a window: open, change and save them,
//! one-time codes, new passwords, and which ones are due for a change.
//! Docs: `docs/passwoerter.md`.

pub mod cipher;
pub mod due;
pub mod generate;
mod merge;
pub mod otp;
pub mod vault;

pub use vault::{Error, Unlock, Vault};
