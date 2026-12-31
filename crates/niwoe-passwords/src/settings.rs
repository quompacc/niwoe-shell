//! Which database was open last (`~/.config/niwoe/passwords.toml`). Only
//! where things lie, never what opens them.

use std::path::PathBuf;

use niwoe_sys::atomic_file::{write_atomic, MODE_PRIVATE};
use niwoe_vault::stick::{Slot, Stick};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub database: Option<PathBuf>,
    pub key_file: Option<PathBuf>,
    pub yubikey: Option<Yubikey>,
    /// A touch opens it again while the program runs (`ui/reopen.rs`).
    pub reopen: bool,
    /// The names YubiKeys got for that; they open nothing by themselves.
    pub keys: Vec<String>,
    /// Without a key or a click for so many minutes it locks.
    pub lock_after: LockAfter,
}

/// Minutes until it locks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(transparent)]
pub struct LockAfter(u64);

impl Default for LockAfter {
    fn default() -> LockAfter {
        LockAfter(5)
    }
}

impl LockAfter {
    const CHOICES: [u64; 5] = [1, 5, 15, 30, 60];

    /// A number typed into the file never keeps it open for longer.
    pub fn minutes(self) -> u64 {
        self.0.clamp(1, 60)
    }

    pub fn next(self) -> LockAfter {
        let longer = Self::CHOICES.into_iter().find(|m| *m > self.minutes());
        LockAfter(longer.unwrap_or(Self::CHOICES[0]))
    }
}

/// The number of a YubiKey, and the slot that answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Yubikey {
    pub serial: u32,
    pub slot: u8,
}

impl Yubikey {
    pub fn stick(self) -> Stick {
        let slot = match self.slot {
            1 => Slot::Slot1,
            _ => Slot::Slot2,
        };
        Stick::new(self.serial, slot)
    }
}

fn file() -> PathBuf {
    niwoe_config::config_directory().join("passwords.toml")
}

impl Settings {
    pub fn load() -> Settings {
        let text = std::fs::read_to_string(file()).unwrap_or_default();
        toml::from_str(&text).unwrap_or_else(|e| {
            tracing::warn!("passwords.toml: {e}");
            Settings::default()
        })
    }

    pub fn save(&self) {
        let Ok(text) = toml::to_string(self) else {
            return;
        };
        if let Err(e) = write_atomic(&file(), text.as_bytes(), MODE_PRIVATE) {
            tracing::warn!("passwords.toml: {e}");
        }
    }
}
