//! Opening again with a touch: a password is sealed with a secret that only a
//! plugged in YubiKey gives, and only when it is touched (FIDO2
//! `hmac-secret`). What is sealed stays in memory and goes with the program.
//! The key keeps nothing, and none of its slots is used.
//!
//! The FIDO2 part is done by the programs of `libfido2`; what they say goes
//! through pipes, never through arguments.

use base64::prelude::{Engine, BASE64_STANDARD};
use niwoe_sys::fido::{ask, plugged_in};
pub use niwoe_sys::fido::{Stop, Trouble};
use ring::aead::{Aad, LessSafeKey, Nonce, UnboundKey, CHACHA20_POLY1305, NONCE_LEN};
use ring::digest::{digest, SHA256};
use zeroize::Zeroizing;

const PARTY: &str = "org.niwoe.passwords";
/// A password only the YubiKey opens.
pub struct Sealed {
    id: String,
    salt: String,
    nonce: [u8; NONCE_LEN],
    closed: Vec<u8>,
}

/// Seal `password`. `known` are the names keys got here before; a key without
/// one gets it first, which is one more touch, and it is added.
pub fn seal(password: &str, known: &mut Vec<String>, stop: &Stop) -> Result<Sealed, Trouble> {
    let all = plugged_in(stop)?;
    let first = all.first().ok_or(Trouble::NotPluggedIn)?;
    let (device, id) = match named(&all, known, stop)? {
        Some(found) => found,
        None => {
            let id = name(first, stop)?;
            known.push(id.clone());
            (first.clone(), id)
        }
    };
    let salt = random::<32>()?;
    let salt = BASE64_STANDARD.encode(salt);
    let key = secret(&device, &id, &salt, stop)?;
    let nonce = random()?;
    let closed = close(&key, nonce, password)?;
    Ok(Sealed {
        id,
        salt,
        nonce,
        closed,
    })
}

impl Sealed {
    pub fn open(&self, stop: &Stop) -> Result<Zeroizing<String>, Trouble> {
        let all = plugged_in(stop)?;
        if all.is_empty() {
            return Err(Trouble::NotPluggedIn);
        }
        let known = std::slice::from_ref(&self.id);
        let (device, _) = named(&all, known, stop)?.ok_or(Trouble::Another)?;
        let key = secret(&device, &self.id, &self.salt, stop)?;
        self.with(&key)
    }

    fn with(&self, key: &Zeroizing<String>) -> Result<Zeroizing<String>, Trouble> {
        let mut text = Zeroizing::new(self.closed.clone());
        let nonce = Nonce::assume_unique_for_key(self.nonce);
        let open = cipher(key)?.open_in_place(nonce, Aad::empty(), &mut text);
        let open = open.map_err(|_| Trouble::Wrong)?;
        let open = std::str::from_utf8(open).map_err(|_| Trouble::Wrong)?;
        Ok(Zeroizing::new(open.to_owned()))
    }
}

/// `key` opens one text only: every sealing asks for another secret.
fn close(
    key: &Zeroizing<String>,
    nonce: [u8; NONCE_LEN],
    password: &str,
) -> Result<Vec<u8>, Trouble> {
    // With room for the tag: growing would leave a copy of it behind.
    let mut text = Vec::with_capacity(password.len() + CHACHA20_POLY1305.tag_len());
    text.extend_from_slice(password.as_bytes());
    let nonce = Nonce::assume_unique_for_key(nonce);
    cipher(key)?
        .seal_in_place_append_tag(nonce, Aad::empty(), &mut text)
        .map_err(|_| Trouble::Failed)?;
    Ok(text)
}

fn cipher(secret: &Zeroizing<String>) -> Result<LessSafeKey, Trouble> {
    let key = digest(&SHA256, secret.as_bytes());
    let key = UnboundKey::new(&CHACHA20_POLY1305, key.as_ref());
    Ok(LessSafeKey::new(key.map_err(|_| Trouble::Failed)?))
}

fn random<const N: usize>() -> Result<[u8; N], Trouble> {
    let mut bytes = [0; N];
    getrandom::fill(&mut bytes).map_err(|_| Trouble::Failed)?;
    Ok(bytes)
}

// ---- the YubiKey ----

/// The first device that knows one of the names. Needs no touch.
fn named(
    all: &[String],
    known: &[String],
    stop: &Stop,
) -> Result<Option<(String, String)>, Trouble> {
    for device in all {
        for id in known {
            let question = question(id, None)?;
            let args = ["-G", "-t", "up=false", device];
            match ask("fido2-assert", &args, &question, stop) {
                Ok(_) => return Ok(Some((device.clone(), id.clone()))),
                Err(e @ (Trouble::Stopped | Trouble::NoPrograms)) => return Err(e),
                Err(_) => {}
            }
        }
    }
    Ok(None)
}

/// Give the key a name of its own here. It is made of what the key gets
/// back every time, so nothing is stored on it.
fn name(device: &str, stop: &Stop) -> Result<String, Trouble> {
    let (challenge, user) = (random::<32>()?, random::<32>()?);
    let question = format!(
        "{}\n{PARTY}\nniwoe\n{}\n",
        BASE64_STANDARD.encode(challenge),
        BASE64_STANDARD.encode(user)
    );
    let said = ask(
        "fido2-cred",
        &["-M", "-h", device, "es256"],
        &question,
        stop,
    )?;
    let id = said.lines().nth(4).filter(|id| !id.is_empty());
    id.map(str::to_owned).ok_or(Trouble::Failed)
}

/// What the key makes of `salt`, after a touch.
fn secret(device: &str, id: &str, salt: &str, stop: &Stop) -> Result<Zeroizing<String>, Trouble> {
    let question = question(id, Some(salt))?;
    let said = ask("fido2-assert", &["-G", "-h", device], &question, stop)?;
    let secret = said.lines().nth(4).filter(|s| s.len() >= 43);
    secret
        .map(|s| Zeroizing::new(s.to_owned()))
        .ok_or(Trouble::Failed)
}

fn question(id: &str, salt: Option<&str>) -> Result<String, Trouble> {
    let challenge = BASE64_STANDARD.encode(random::<32>()?);
    let mut out = format!("{challenge}\n{PARTY}\n{id}\n");
    if let Some(salt) = salt {
        out.push_str(salt);
        out.push('\n');
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sealed(password: &str, key: &str) -> Sealed {
        let nonce = random().unwrap();
        Sealed {
            id: String::new(),
            salt: String::new(),
            nonce,
            closed: close(&Zeroizing::new(key.into()), nonce, password).unwrap(),
        }
    }

    #[test]
    fn only_the_same_secret_opens_it() {
        for password in ["", "käse 1", "a much longer one, with words"] {
            let sealed = sealed(password, "secret");
            let open = |key: &str| sealed.with(&Zeroizing::new(key.into()));
            assert_eq!(open("secret").unwrap().as_str(), password);
            assert_eq!(open("secreT").unwrap_err(), Trouble::Wrong);
        }
    }

    #[test]
    fn what_was_changed_does_not_open() {
        let mut sealed = sealed("abc", "secret");
        sealed.closed[0] ^= 1;
        let key = Zeroizing::new("secret".to_owned());
        assert_eq!(sealed.with(&key).unwrap_err(), Trouble::Wrong);
    }

    /// With a real YubiKey and three touches; nothing is kept on it:
    /// `cargo test -p niwoe-vault with_a_real_key -- --ignored --nocapture`
    #[test]
    #[ignore = "needs a YubiKey and a finger"]
    fn with_a_real_key() {
        let (mut known, stop) = (Vec::new(), Stop::default());
        let sealed = seal("käse", &mut known, &stop).unwrap();
        assert_eq!(known.len(), 1);
        println!("sealed");
        assert_eq!(sealed.open(&stop).unwrap().as_str(), "käse");
        println!("opened");
        let all = plugged_in(&stop).unwrap();
        assert!(named(&all, &known, &stop).unwrap().is_some());
        let other = ["AAAA".repeat(16)];
        assert_eq!(named(&all, &other, &stop).unwrap(), None);
    }
}
