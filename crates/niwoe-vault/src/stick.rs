//! A YubiKey as one more part of the key. It answers a question that is in
//! the file, and every saving asks another one: so it is needed for opening
//! and for saving. Its answer is not kept from one to the next.

use challenge_response::ChallengeResponse;
use keepass::error::{ChallengeResponseKeyError, DatabaseKeyError};
use keepass::ChallengeResponseKey;

pub use challenge_response::config::Slot;
pub use challenge_response::error::ChallengeResponseError as Error;
pub use challenge_response::wants_touch;

/// Which key, and which of its slots.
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
        let key = ChallengeResponseKey::get_yubikey(Some(self.serial)).map_err(|e| match e {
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

/// A key that is plugged in.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    pub serial: u32,
    pub name: String,
    /// Which slots hold something. Only trying tells whether it answers.
    pub used: [bool; 2],
}

/// The keys plugged in. One that hides its number cannot be told from
/// others and is left out.
pub fn plugged_in() -> Result<Vec<Found>, Error> {
    let mut keys = ChallengeResponse::new()?;
    let mut all = Vec::new();
    for device in keys.find_all_devices()? {
        let Some(serial) = device.serial else {
            continue;
        };
        all.push(Found {
            serial,
            used: keys.slots(&device)?.used,
            name: device.name.unwrap_or_default(),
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
