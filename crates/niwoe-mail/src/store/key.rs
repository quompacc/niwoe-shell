//! The key of the database: made once, kept in the keyring.

use std::io::Read;

use zeroize::Zeroizing;

use super::{Key, KEY_LEN};
use crate::secret;

/// Its name in the keyring, where accounts have numbers.
pub const NAME: &str = "store";

#[derive(Debug)]
pub enum KeyTrouble {
    /// The keyring does not answer: locked, or not there.
    Keyring(std::io::Error),
    /// There is a database, but the keyring has no key for it.
    Missing,
    /// What is in there is no key.
    Damaged,
}

/// The key, a new one if there is none. `kept`: there is a database. Its
/// key is then never replaced: a locked keyring says nothing else than one
/// without a key.
pub fn key(kept: bool) -> Result<Key, KeyTrouble> {
    if let Some(text) = secret::of(NAME).map_err(KeyTrouble::Keyring)? {
        return read(&text).ok_or(KeyTrouble::Damaged);
    }
    if kept {
        return Err(KeyTrouble::Missing);
    }
    let mut key: Key = Zeroizing::new([0; KEY_LEN]);
    std::fs::File::open("/dev/urandom")
        .and_then(|mut from| from.read_exact(&mut key[..]))
        .map_err(KeyTrouble::Keyring)?;
    let label = "NIWOE Mail: key of the stored mail";
    secret::keep(NAME, label, &write(&key)).map_err(KeyTrouble::Keyring)?;
    // What is not in the keyring would lock the mail away for good.
    match secret::of(NAME).map_err(KeyTrouble::Keyring)? {
        Some(text) if read(&text).as_ref() == Some(&key) => Ok(key),
        _ => Err(KeyTrouble::Damaged),
    }
}

fn write(key: &Key) -> Zeroizing<String> {
    let mut text = Zeroizing::new(String::with_capacity(2 * KEY_LEN));
    for byte in key.iter() {
        for half in [byte >> 4, byte & 15] {
            text.push(char::from_digit(half.into(), 16).unwrap_or('0'));
        }
    }
    text
}

fn read(text: &str) -> Option<Key> {
    let digits = text.as_bytes();
    if digits.len() != 2 * KEY_LEN {
        return None;
    }
    let mut key: Key = Zeroizing::new([0; KEY_LEN]);
    for (byte, pair) in key.iter_mut().zip(digits.chunks(2)) {
        let half = |d: u8| (d as char).to_digit(16);
        *byte = (half(pair[0])? * 16 + half(pair[1])?) as u8;
    }
    Some(key)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_key_survives_the_keyring_and_nothing_else_is_one() {
        let key: Key = Zeroizing::new(std::array::from_fn(|i| (i * 9) as u8));
        assert_eq!(read(&write(&key)), Some(key));
        for wrong in ["", "00", &"g".repeat(64), &"0".repeat(65)] {
            assert_eq!(read(wrong), None);
        }
    }
}
