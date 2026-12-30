//! Storing a secret in a slot, after Yubico's description of a slot's
//! settings. The only place where a key is changed: what was in the slot is
//! gone after it, so it is looked at once more right before.

use std::sync::atomic::AtomicBool;
use std::time::Instant;

use zeroize::Zeroizing;

use crate::config::Slot;
use crate::error::ChallengeResponseError as Error;
use crate::talk::{self, checksum, Command, Reports, Status, PATIENCE, PAUSE};
use crate::Result;

pub const SECRET: usize = 20;

/// What shall be in a slot.
pub struct SetUp<'a> {
    pub slot: Slot,
    pub secret: &'a [u8; SECRET],
    /// It answers only when touched.
    pub touch: bool,
    /// Also when something is in the slot already.
    pub over: bool,
}

/// The settings of a slot, and where in them things are.
const SETTINGS: usize = 52;
const UID: usize = 16;
const KEY: usize = 22;
const EXTRA: usize = 45;
const TICKET: usize = 46;
const CONFIG: usize = 47;
const SUM: usize = 50;
/// The part of the secret that is in the key's place; the rest is in the
/// one before.
const IN_KEY: usize = 16;

/// Programs may ask for its number, and its flags may be changed later.
const NUMBER_SEEN: u8 = 0x04;
const MAY_UPDATE: u8 = 0x20;
/// It answers questions,
const ANSWERS: u8 = 0x40;
/// with an HMAC-SHA1, to ones that may be shorter than 64 bytes,
const HMAC: u8 = 0x22;
const SHORTER: u8 = 0x04;
/// after a touch.
const TOUCHED: u8 = 0x08;

/// Keys before this cannot answer with an HMAC.
const FIRST: (u8, u8, u8) = (2, 2, 0);

fn settings(new: &SetUp) -> Zeroizing<[u8; SETTINGS]> {
    let mut s = Zeroizing::new([0; SETTINGS]);
    let (key, rest) = new.secret.split_at(IN_KEY);
    s[KEY..KEY + IN_KEY].copy_from_slice(key);
    s[UID..UID + rest.len()].copy_from_slice(rest);
    s[EXTRA] = NUMBER_SEEN | MAY_UPDATE;
    s[TICKET] = ANSWERS;
    s[CONFIG] = HMAC | SHORTER | if new.touch { TOUCHED } else { 0 };
    let sum = !checksum(&s[..SUM]);
    s[SUM..].copy_from_slice(&sum.to_le_bytes());
    s
}

/// Store it in the key with this number, and in no other.
pub fn write(key: &mut impl Reports, serial: u32, new: &SetUp) -> Result<()> {
    let number = talk::ask(key, Command::Serial, &[], 4, &AtomicBool::new(false))?;
    if number[..] != serial.to_be_bytes() {
        return Err(Error::DeviceNotFound);
    }
    let before = Status::read(key)?;
    let slots = before.slots();
    if slots.version < FIRST {
        return Err(Error::TooOld);
    }
    let (command, at) = match new.slot {
        Slot::Slot1 => (Command::SetUp1, 0),
        Slot::Slot2 => (Command::SetUp2, 1),
    };
    if slots.used[at] && !new.over {
        return Err(Error::Used);
    }
    // After the settings the code that protects the slot would follow; one
    // that has such a code refuses this.
    talk::send(key, command, &settings(new)[..])?;
    let start = Instant::now();
    loop {
        let now = Status::read(key)?;
        // It counts what is stored.
        if now.rests() && now.count() == before.count().wrapping_add(1) && now.slots().used[at] {
            return Ok(());
        }
        if start.elapsed() > PATIENCE {
            return Err(Error::Refused);
        }
        std::thread::sleep(PAUSE);
    }
}

#[cfg(test)]
#[path = "setup_tests.rs"]
mod tests;
