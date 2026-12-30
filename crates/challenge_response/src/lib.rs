//! Asking a YubiKey: it answers a question with an HMAC-SHA1 only it can
//! make. Nothing is calculated here. Its memory is written in one place only
//! (`setup.rs`), when somebody sets up a slot. The names are those `keepass` calls.

pub mod config;
pub mod error;
mod setup;
mod talk;
mod usb;

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

use zeroize::Zeroizing;

use config::{Config, Slot};
use error::ChallengeResponseError as Error;
use talk::{Command, Status};

pub use setup::{SetUp, SECRET};

type Result<T> = std::result::Result<T, Error>;

/// Set while a key blinks and waits to be touched.
static TOUCH: AtomicBool = AtomicBool::new(false);

/// Whether a key waits to be touched right now.
pub fn wants_touch() -> bool {
    TOUCH.load(Ordering::Relaxed)
}

/// The answer to the last question. A file just written is opened once to
/// check it; that asks the same, and nobody should have to touch twice.
struct Last {
    serial: u32,
    slot: Slot,
    question: Vec<u8>,
    answer: Zeroizing<Vec<u8>>,
}

static LAST: Mutex<Option<Last>> = Mutex::new(None);

fn last() -> MutexGuard<'static, Option<Last>> {
    LAST.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Drop the last answer: the next question goes to the key again.
pub fn forget() {
    *last() = None;
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Device {
    pub name: Option<String>,
    pub serial: Option<u32>,
    place: usb::Place,
}

/// What a key says of its two slots.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Slots {
    pub version: (u8, u8, u8),
    /// Something is stored in the slot, whatever it is for.
    pub used: [bool; 2],
}

fn command(slot: Slot) -> Command {
    match slot {
        Slot::Slot1 => Command::Hmac1,
        Slot::Slot2 => Command::Hmac2,
    }
}

pub struct ChallengeResponse;

impl ChallengeResponse {
    pub fn new() -> Result<Self> {
        Ok(ChallengeResponse)
    }

    /// The keys that are plugged in.
    pub fn find_all_devices(&mut self) -> Result<Vec<Device>> {
        let mut all = Vec::new();
        for (place, name) in usb::plugged_in()? {
            let mut key = usb::Key::open(&place)?;
            let answer = talk::ask(&mut key, Command::Serial, &[], 4, &TOUCH);
            // A key may keep its number to itself.
            let serial = answer
                .ok()
                .map(|a| u32::from_be_bytes([a[0], a[1], a[2], a[3]]));
            all.push(Device {
                name,
                serial,
                place,
            });
        }
        Ok(all)
    }

    pub fn find_device_from_serial(&mut self, serial: u32) -> Result<Device> {
        let all = self.find_all_devices()?;
        all.into_iter()
            .find(|d| d.serial == Some(serial))
            .ok_or(Error::DeviceNotFound)
    }

    pub fn slots(&mut self, device: &Device) -> Result<Slots> {
        let status = Status::read(&mut usb::Key::open(&device.place)?)?;
        Ok(status.slots())
    }

    /// Whether a slot is set up to answer questions. Changes nothing.
    pub fn answers(&mut self, device: &Device, slot: Slot) -> Result<bool> {
        talk::answers(&mut usb::Key::open(&device.place)?, command(slot))
    }

    /// Store a secret in a slot of this very key. What was there is gone.
    pub fn set_up(&mut self, device: &Device, new: &SetUp) -> Result<()> {
        // One that hides its number could be any.
        let serial = device.serial.ok_or(Error::DeviceNotFound)?;
        setup::write(&mut usb::Key::open(&device.place)?, serial, new)
    }

    /// The key's answer, 20 bytes.
    pub fn challenge_response_hmac(
        &mut self,
        question: &[u8],
        config: Config,
    ) -> Result<Zeroizing<Vec<u8>>> {
        let (serial, slot) = (config.device.serial.unwrap_or(0), config.slot);
        if let Some(l) = last().as_ref() {
            if serial != 0 && (l.serial, l.slot) == (serial, slot) && l.question == question {
                return Ok(l.answer.clone());
            }
        }
        let padded = talk::padded(question)?;
        let mut key = usb::Key::open(&config.device.place)?;
        let answer = talk::ask(&mut key, command(slot), &padded[..], 20, &TOUCH)?;
        *last() = Some(Last {
            serial,
            slot,
            question: question.to_vec(),
            answer: answer.clone(),
        });
        Ok(answer)
    }
}
