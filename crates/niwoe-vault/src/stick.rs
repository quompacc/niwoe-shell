//! A YubiKey as one more part of the key. It answers a question that is in
//! the file, and every saving asks another one: so it is needed for opening
//! and for saving. Its answer is not kept from one to the next.

pub use crate::stick_setup::{set_up, Secret, SetUp};
use challenge_response::ChallengeResponse;
use keepass::error::{ChallengeResponseKeyError, DatabaseKeyError};
use keepass::ChallengeResponseKey;

pub use challenge_response::config::Slot;
pub use challenge_response::error::ChallengeResponseError as Error;
pub use challenge_response::wants_touch;

/// Which key, and which of its slots. Another one serves when that is not
/// plugged in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stick {
    pub serial: u32,
    pub slot: Slot,
    /// For tests: what answers. None is a key that is not plugged in.
    #[cfg(test)]
    pub secret: Option<String>,
}

impl Stick {
    pub fn new(serial: u32, slot: Slot) -> Stick {
        Stick {
            serial,
            slot,
            #[cfg(test)]
            secret: None,
        }
    }

    /// The part of the key keepass asks. It has to be plugged in for that.
    #[cfg(not(test))]
    pub(crate) fn part(&self) -> Result<ChallengeResponseKey, Error> {
        let slot = match self.slot {
            Slot::Slot1 => "1",
            Slot::Slot2 => "2",
        };
        let keys = ChallengeResponse::new()?.find_all_devices()?;
        let mut serials = keys.iter().filter_map(|k| k.serial);
        // A spare one has the same secret but another number.
        let serial = serials
            .clone()
            .find(|s| *s == self.serial)
            .or_else(|| serials.next())
            .ok_or(Error::DeviceNotFound)?;
        let key = ChallengeResponseKey::get_yubikey(Some(serial)).map_err(|e| match e {
            ChallengeResponseKeyError::Api(e) => e,
            _ => Error::DeviceNotFound,
        })?;
        Ok(ChallengeResponseKey::YubikeyChallenge(key, slot.to_owned()))
    }

    /// Tests never speak to a real key, even if one is plugged in.
    #[cfg(test)]
    pub(crate) fn part(&self) -> Result<ChallengeResponseKey, Error> {
        let secret = self.secret.clone().ok_or(Error::DeviceNotFound)?;
        Ok(ChallengeResponseKey::LocalChallenge(secret))
    }
}

/// A key that is plugged in, and which of its slots answer questions.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub serial: u32,
    pub answers: Vec<Slot>,
    /// Something is in the first slot, in the second.
    pub used: [bool; 2],
}

/// The keys plugged in. One that hides its number cannot be told from
/// others and is left out. Takes a second or two; changes nothing.
pub fn find() -> Result<Vec<Found>, Error> {
    let mut keys = ChallengeResponse::new()?;
    let mut all = Vec::new();
    for device in keys.find_all_devices()? {
        let Some(serial) = device.serial else {
            continue;
        };
        let used = keys.slots(&device)?.used;
        let mut answers = Vec::new();
        for (slot, used) in [Slot::Slot1, Slot::Slot2].into_iter().zip(used) {
            if used && keys.answers(&device, slot)? {
                answers.push(slot);
            }
        }
        all.push(Found {
            serial,
            answers,
            used,
        });
    }
    Ok(all)
}

/// While one file is opened or saved the last answer may serve again: what
/// was written is opened to check it. After that it is gone.
pub(crate) struct Once;

impl Drop for Once {
    fn drop(&mut self) {
        challenge_response::forget();
    }
}

/// Not a wrong key, but one that did not answer.
pub(crate) fn failed(error: DatabaseKeyError) -> Option<crate::Error> {
    match error {
        DatabaseKeyError::ChallengeResponse(ChallengeResponseKeyError::Api(e)) => {
            Some(crate::Error::Stick(e))
        }
        // Only the present format asks one.
        DatabaseKeyError::ChallengeResponse(ChallengeResponseKeyError::NotPerformed) => {
            Some(crate::Error::OldFormat)
        }
        _ => None,
    }
}
