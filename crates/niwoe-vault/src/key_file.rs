//! Making a key file, as KeePass does since 2.47 (`.keyx`, version 2.0):
//! KeePassXC and the phones read it.

use std::fmt::Write;
use std::io;
use std::path::Path;

use keepass::PasswordComponent;
use zeroize::Zeroizing;

/// Make a new key file at `path`. Never replaces a file.
pub fn make(path: &Path) -> io::Result<()> {
    let mut key = Zeroizing::new([0u8; 32]);
    getrandom::fill(&mut *key).map_err(|e| io::Error::other(e.to_string()))?;
    // Seven bits of each byte, 224 in all, far more than anybody can try.
    // So the bytes are text, and keepass, which hashes nothing but text
    // for others, can make the sum that stands beside them.
    for byte in key.iter_mut() {
        *byte &= 0x7f;
    }
    super::vault::write_new(path, text(&key)?.as_bytes())
}

/// The file. Its sum lets programs tell a damaged one.
fn text(key: &[u8; 32]) -> io::Result<Zeroizing<String>> {
    let ascii = std::str::from_utf8(key).map_err(io::Error::other)?;
    let sum = PasswordComponent::from_password(ascii);
    // With room for all of it: growing would leave copies behind.
    let mut out = Zeroizing::new(String::with_capacity(512));
    out.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<KeyFile>\n\t<Meta>\n");
    out.push_str("\t\t<Version>2.0</Version>\n\t</Meta>\n\t<Key>\n\t\t<Data Hash=\"");
    for byte in &sum.as_bytes()[..4] {
        let _ = write!(out, "{byte:02X}");
    }
    out.push_str("\">");
    for (i, byte) in key.iter().enumerate() {
        match i % 16 {
            0 => out.push_str("\n\t\t\t"),
            4 | 8 | 12 => out.push(' '),
            _ => {}
        }
        let _ = write!(out, "{byte:02X}");
    }
    out.push_str("\n\t\t</Data>\n\t</Key>\n</KeyFile>\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_is_what_keepass_writes() {
        let made = text(b"abcdefghijklmnopqrstuvwxyz012345").unwrap();
        // printf abcdefghijklmnopqrstuvwxyz012345 | sha256sum
        assert!(
            made.contains("<Data Hash=\"653BB124\">\n\t\t\t61626364 65666768 696A6B6C 6D6E6F70\n")
        );
        assert!(made.contains("\t71727374 75767778 797A3031 32333435\n"));
        assert!(made.len() < 512, "never grew");
    }
}
