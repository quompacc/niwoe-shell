//! Names nobody can guess: for a mail, for an appointment.

use std::io::Read;

/// 32 random digits: the name says nothing about what has it.
pub fn token() -> std::io::Result<String> {
    let mut bytes = [0u8; 16];
    std::fs::File::open("/dev/urandom")?.read_exact(&mut bytes)?;
    Ok(bytes.iter().map(|b| format!("{b:02x}")).collect())
}
