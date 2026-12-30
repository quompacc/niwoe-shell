//! What is said to a YubiKey: reports of eight bytes, seven of a message and
//! one that says which part it is and what the key is doing. As Yubico
//! describes it for the keyboard side of its keys.

use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use zeroize::Zeroizing;

use crate::error::ChallengeResponseError as Error;
use crate::{Result, Slots};

pub type Report = [u8; 8];

/// Something that takes and gives reports: a key, or one made up for tests.
pub trait Reports {
    fn read(&mut self) -> Result<Report>;
    fn write(&mut self, report: &Report) -> Result<()>;
}

/// The commands sent. Only the first two change the key (`setup.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum Command {
    SetUp1 = 0x01,
    SetUp2 = 0x03,
    Serial = 0x10,
    Hmac1 = 0x30,
    Hmac2 = 0x38,
}

/// In the last byte of a report. The key has not taken the last part yet:
const WRITING: u8 = 0x80;
/// a part of the answer is in this report,
const ANSWER: u8 = 0x40;
/// it waits to be touched.
const TOUCH: u8 = 0x20;
/// The number of the part.
const PART: u8 = 0x1f;
/// Written alone it ends whatever the key is doing.
const STOP: Report = [0, 0, 0, 0, 0, 0, 0, 0x8f];

const QUESTION: usize = 64;
/// Question, command, checksum, three empty bytes.
const FRAME: usize = QUESTION + 6;
/// What the checksum of a message with its own checksum comes to.
const WHOLE: u16 = 0xf0b8;

/// How long a key may take that waits for nobody.
pub(crate) const PATIENCE: Duration = Duration::from_millis(1200);
/// A key gives up on a touch by itself after 15 seconds.
const TOUCH_PATIENCE: Duration = Duration::from_secs(30);
pub(crate) const PAUSE: Duration = Duration::from_millis(5);

/// Always 64 bytes, which suits either setting of a key. A key takes the
/// last byte, and all before it that are the same, for padding. KeePassXC
/// fills up with the number of bytes missing, so this must as well: a file
/// would else not open there whenever the question ends in that number.
pub fn padded(question: &[u8]) -> Result<Zeroizing<[u8; QUESTION]>> {
    let missing = QUESTION.checked_sub(question.len()).ok_or(Error::TooLong)?;
    let mut out = Zeroizing::new([missing as u8; QUESTION]);
    out[..question.len()].copy_from_slice(question);
    Ok(out)
}

pub(crate) fn checksum(bytes: &[u8]) -> u16 {
    bytes.iter().fold(0xffff, |sum, byte| {
        (0..8).fold(sum ^ u16::from(*byte), |s, _| match s & 1 {
            1 => (s >> 1) ^ 0x8408,
            _ => s >> 1,
        })
    })
}

pub struct Status(Report);

impl Status {
    pub fn read(key: &mut impl Reports) -> Result<Status> {
        Ok(Status(key.read()?))
    }

    pub fn slots(&self) -> Slots {
        let r = self.0;
        Slots {
            version: (r[1], r[2], r[3]),
            used: [r[5] & 1 != 0, r[5] & 2 != 0],
        }
    }

    /// How often something was stored, from 255 on from the start again.
    pub fn count(&self) -> u8 {
        self.0[4]
    }

    /// It is busy with nothing.
    pub fn rests(&self) -> bool {
        self.0[7] == 0
    }
}

/// Ask, and give the first `len` bytes of the answer. `touch` is set while
/// the key waits for a finger.
pub fn ask(
    key: &mut impl Reports,
    command: Command,
    question: &[u8],
    len: usize,
    touch: &AtomicBool,
) -> Result<Zeroizing<Vec<u8>>> {
    send(key, command, question)?;
    let answer = receive(key, len + 2, touch);
    touch.store(false, Ordering::Relaxed);
    if answer.is_err() {
        // Not to leave it blinking.
        let _ = key.write(&STOP);
    }
    let mut answer = answer?;
    if checksum(&answer) != WHOLE {
        return Err(Error::Broken);
    }
    answer.truncate(len);
    Ok(answer)
}

/// Whether the slot answers questions. No finger is needed: a key that
/// begins to wait for one would answer.
pub fn answers(key: &mut impl Reports, command: Command) -> Result<bool> {
    send(key, command, &padded(b"?")?[..])?;
    let start = Instant::now();
    let mut found = Ok(false);
    while matches!(found, Ok(false)) && start.elapsed() < PATIENCE {
        found = key.read().map(|r| r[7] & (ANSWER | TOUCH) != 0);
        std::thread::sleep(PAUSE);
    }
    key.write(&STOP)?;
    found
}

pub(crate) fn send(key: &mut impl Reports, command: Command, question: &[u8]) -> Result<()> {
    let mut frame = Zeroizing::new([0u8; FRAME]);
    frame
        .get_mut(..question.len())
        .filter(|_| question.len() <= QUESTION)
        .ok_or(Error::TooLong)?
        .copy_from_slice(question);
    let sum = checksum(&frame[..QUESTION]).to_le_bytes();
    frame[QUESTION] = command as u8;
    frame[QUESTION + 1..QUESTION + 3].copy_from_slice(&sum);
    let parts = FRAME / 7;
    for (i, part) in frame.chunks(7).enumerate() {
        // The key takes parts left out for zeros, but needs the ends.
        if i != 0 && i != parts - 1 && part.iter().all(|b| *b == 0) {
            continue;
        }
        until_taken(key)?;
        let mut report: Report = [0; 8];
        report[..7].copy_from_slice(part);
        report[7] = i as u8 | WRITING;
        key.write(&report)?;
    }
    // Not asked whether it took the last one: that could already be the
    // first part of the answer, and it is given only once.
    Ok(())
}

fn until_taken(key: &mut impl Reports) -> Result<()> {
    let start = Instant::now();
    while key.read()?[7] & WRITING != 0 {
        if start.elapsed() > PATIENCE {
            return Err(Error::Broken);
        }
        std::thread::sleep(PAUSE);
    }
    Ok(())
}

fn receive(key: &mut impl Reports, len: usize, touch: &AtomicBool) -> Result<Zeroizing<Vec<u8>>> {
    let mut answer = Zeroizing::new(Vec::with_capacity(len + 7));
    let start = Instant::now();
    let mut waited = false;
    // Since when it neither answers nor waits for a finger.
    let mut silent = start;
    while answer.len() < len {
        // Every report read is gone: the next holds the next part.
        let report = Zeroizing::new(key.read()?);
        let state = report[7];
        if state & ANSWER != 0 {
            if usize::from(state & PART) != answer.len() / 7 {
                return Err(Error::Broken);
            }
            answer.extend_from_slice(&report[..7]);
            continue;
        }
        if !answer.is_empty() {
            return Err(Error::Broken);
        }
        let waits = state & TOUCH != 0;
        touch.store(waits, Ordering::Relaxed);
        if waits {
            (waited, silent) = (true, Instant::now());
        }
        if silent.elapsed() > PATIENCE || start.elapsed() > TOUCH_PATIENCE {
            return Err(if waited {
                Error::NotTouched
            } else {
                Error::NoAnswer
            });
        }
        std::thread::sleep(PAUSE);
    }
    answer.truncate(len);
    // Ready for the next question.
    key.write(&STOP)?;
    Ok(answer)
}

#[cfg(test)]
#[path = "talk_tests.rs"]
mod tests;
