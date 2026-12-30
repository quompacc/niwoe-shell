//! Setting up a YubiKey for databases: a secret from the system's random
//! numbers goes into one of its slots. It cannot be read from there again,
//! so it is shown once; with it a spare key can be set up.

use challenge_response::config::Slot;
use challenge_response::error::ChallengeResponseError as Error;
use challenge_response::SECRET;
use hmac::{Hmac, KeyInit, Mac};
use zeroize::Zeroizing;

/// In pairs of figures, as Yubico's own programs and KeePassXC's
/// instructions take it.
const DIGITS: usize = 2 * SECRET;

#[derive(Clone)]
pub struct Secret(Zeroizing<[u8; SECRET]>);

impl Secret {
    /// None when the system has no random numbers.
    pub fn new() -> Option<Secret> {
        let mut bytes = Zeroizing::new([0; SECRET]);
        getrandom::fill(&mut *bytes).ok()?;
        Some(Secret(bytes))
    }

    /// One that was written down, with or without spaces.
    pub fn parse(said: &str) -> Option<Secret> {
        let mut bytes = Zeroizing::new([0; SECRET]);
        let mut count = 0;
        for c in said.chars().filter(|c| !c.is_whitespace()) {
            let digit = c.to_digit(16)? as u8;
            let byte = bytes.get_mut(count / 2)?;
            *byte = *byte << 4 | digit;
            count += 1;
        }
        (count == DIGITS).then_some(Secret(bytes))
    }

    /// For writing down: groups of four, half of them in each line.
    pub fn lines(&self) -> [Zeroizing<String>; 2] {
        let line = |bytes: &[u8]| {
            let mut out = Zeroizing::new(String::with_capacity(DIGITS));
            for (i, byte) in bytes.iter().enumerate() {
                if i > 0 && i % 2 == 0 {
                    out.push(' ');
                }
                for half in [byte >> 4, byte & 15] {
                    out.extend(char::from_digit(half.into(), 16));
                }
            }
            out
        };
        let (a, b) = self.0.split_at(SECRET / 2);
        [line(a), line(b)]
    }

    #[cfg_attr(test, allow(dead_code))]
    fn answers(&self, question: &[u8], answer: &[u8]) -> bool {
        // Any length of a key will do for an HMAC.
        Hmac::<sha1::Sha1>::new_from_slice(&*self.0)
            .is_ok_and(|mac| mac.chain_update(question).verify_slice(answer).is_ok())
    }
}

/// Which slot of which key, and how.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SetUp {
    pub serial: u32,
    pub slot: Slot,
    /// It answers only when touched.
    pub touch: bool,
    /// Also when something is in the slot: that is gone then.
    pub over: bool,
}

/// Store the secret, and ask the key something to see that it answers with
/// it. False: it is stored, but nobody touched the key for that question.
#[cfg(not(test))]
pub fn set_up(new: &SetUp, secret: &Secret) -> Result<bool, Error> {
    use challenge_response::config::Config;

    let mut keys = challenge_response::ChallengeResponse::new()?;
    let device = keys.find_device_from_serial(new.serial)?;
    let what = challenge_response::SetUp {
        slot: new.slot,
        secret: &secret.0,
        touch: new.touch,
        over: new.over,
    };
    keys.set_up(&device, &what)?;
    let mut question = [0; 32];
    getrandom::fill(&mut question).map_err(std::io::Error::from)?;
    // The end must not look like what fills it up.
    question[31] = 1;
    let _once = crate::stick::Once;
    challenge_response::forget();
    match keys.challenge_response_hmac(&question, Config::new_from(device).set_slot(new.slot)) {
        Ok(answer) if secret.answers(&question, &answer) => Ok(true),
        Ok(_) => Err(Error::Broken),
        Err(Error::NotTouched) => Ok(false),
        Err(e) => Err(e),
    }
}

/// Tests never change a real key, even if one is plugged in.
#[cfg(test)]
pub fn set_up(_: &SetUp, _: &Secret) -> Result<bool, Error> {
    Err(Error::DeviceNotFound)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_was_written_down_is_the_secret_again() {
        let secret = Secret::new().unwrap();
        let [a, b] = secret.lines();
        assert_eq!((a.len(), b.len()), (24, 24));
        let typed = format!(" {}\n{}", a.to_uppercase(), *b);
        assert_eq!(Secret::parse(&typed).unwrap().0, secret.0);
        assert_ne!(Secret::new().unwrap().0, secret.0);
        assert!(Secret::parse(&a).is_none(), "half of it");
        assert!(Secret::parse(&format!("{typed}0")).is_none());
        assert!(Secret::parse(&typed.replacen(' ', "g", 1)).is_none());
    }

    #[test]
    fn an_answer_is_checked_as_the_standard_has_it() {
        // RFC 2202, the first case for HMAC-SHA1.
        let secret = Secret(Zeroizing::new([0x0b; SECRET]));
        let answer = Secret::parse("b617318655057264e28bc0b6fb378c8ef146be00").unwrap();
        assert!(secret.answers(b"Hi There", &*answer.0));
        assert!(!secret.answers(b"Hi there", &*answer.0));
    }
}
