//! Which key is asked, and which of its two slots.

use crate::Device;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// The one a short touch types from.
    Slot1,
    /// The one of a long touch.
    Slot2,
}

impl Slot {
    #[allow(clippy::should_implement_trait)] // keepass calls it so
    pub fn from_str(s: &str) -> Option<Slot> {
        match s {
            "1" => Some(Slot::Slot1),
            "2" => Some(Slot::Slot2),
            _ => None,
        }
    }
}

/// Only HMAC-SHA1 is known here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Sha1,
}

#[derive(Debug, Clone)]
pub struct Config {
    pub(crate) device: Device,
    pub(crate) slot: Slot,
}

impl Config {
    pub fn new_from(device: Device) -> Config {
        Config {
            device,
            slot: Slot::Slot2,
        }
    }

    /// Questions are always padded, which suits either setting of the key.
    pub fn set_variable_size(self, _: bool) -> Config {
        self
    }

    pub fn set_mode(self, _: Mode) -> Config {
        self
    }

    pub fn set_slot(mut self, slot: Slot) -> Config {
        self.slot = slot;
        self
    }
}
