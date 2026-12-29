//! What a file asks for before it can be opened. How much memory and work
//! the key takes stands at its start, and nothing proves these numbers until
//! that work is done. Whoever can write to the server could stop the
//! computer with them, so they are looked at first.

use crate::Error;

/// Twice what NIWOE offers by hand.
const MOST_MEMORY: u64 = 2 << 30;
/// Memory times rounds: a minute or two.
const MOST_WORK: u64 = 256 << 30;
const MOST_LANES: u64 = 64;
/// Of the old AES derivation; programs suggest a hundredth of it.
const MOST_ROUNDS: u64 = 1_000_000_000;

const KDBX: [u8; 8] = [0x03, 0xd9, 0xa2, 0x9a, 0x67, 0xfb, 0x4b, 0xb5];
const START: usize = 12;
const END: u8 = 0;
const ROUNDS_KDBX3: u8 = 6;
const DERIVATION: u8 = 11;

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn take(&mut self, count: usize) -> Result<&'a [u8], Error> {
        let (taken, rest) = self.0.split_at_checked(count).ok_or(Error::Damaged)?;
        self.0 = rest;
        Ok(taken)
    }
    fn number(&mut self, size: usize) -> Result<usize, Error> {
        self.take(size).map(|b| number(b) as usize)
    }
}

fn number(bytes: &[u8]) -> u64 {
    let bytes = bytes.iter().take(8).rev();
    bytes.fold(0, |all, b| all << 8 | u64::from(*b))
}

/// Refuses files that ask for too much, and what is no KDBX 3 or 4 (KeePass
/// 1 has no protection against changes). Every number counts, also one that
/// stands there twice: which of them is taken is up to the parser.
pub fn check(bytes: &[u8]) -> Result<(), Error> {
    let mut all = Reader(bytes);
    let start = all.take(START)?;
    let old = match (start.starts_with(&KDBX), number(&start[10..])) {
        (true, 3) => true,
        (true, 4) => false,
        _ => return Err(Error::Damaged),
    };
    loop {
        let kind = all.number(1)? as u8;
        let size = all.number(if old { 2 } else { 4 })?;
        let value = all.take(size)?;
        match kind {
            END => return Ok(()),
            ROUNDS_KDBX3 if old => at_most(number(value), MOST_ROUNDS)?,
            DERIVATION if !old => derivation(value)?,
            _ => {}
        }
    }
}

fn at_most(asked: u64, most: u64) -> Result<(), Error> {
    match asked <= most {
        true => Ok(()),
        false => Err(Error::TooMuch),
    }
}

/// The numbers for the key: kind, name and value, each with its length.
fn derivation(bytes: &[u8]) -> Result<(), Error> {
    let mut all = Reader(bytes);
    all.take(2)?;
    let (mut memory, mut rounds) = (0, 0);
    while all.number(1)? as u8 != END {
        let size = all.number(4)?;
        let name = all.take(size)?;
        let size = all.number(4)?;
        let value = number(all.take(size)?);
        match name {
            b"M" => memory = value.max(memory),
            b"I" => rounds = value.max(rounds),
            b"P" => at_most(value, MOST_LANES)?,
            b"R" => at_most(value, MOST_ROUNDS)?,
            _ => {}
        }
    }
    at_most(memory, MOST_MEMORY)?;
    at_most(memory.saturating_mul(rounds), MOST_WORK)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn part(name: &str, value: u64) -> Vec<u8> {
        let mut out = vec![5];
        out.extend((name.len() as u32).to_le_bytes());
        out.extend(name.as_bytes());
        out.extend(8u32.to_le_bytes());
        out.extend(value.to_le_bytes());
        out
    }

    fn file(parts: &[(&str, u64)]) -> Vec<u8> {
        let mut numbers = vec![0, 1];
        numbers.extend(parts.iter().flat_map(|(n, v)| part(n, *v)));
        numbers.push(END);
        let mut out = KDBX.to_vec();
        out.extend([1, 0, 4, 0, DERIVATION]);
        out.extend((numbers.len() as u32).to_le_bytes());
        out.extend(numbers);
        out.extend([END, 0, 0, 0, 0]);
        out
    }

    #[test]
    fn a_file_that_asks_for_too_much_is_refused() {
        const MIB: u64 = 1 << 20;
        let usual = [("M", 64 * MIB), ("I", 30), ("P", 2)];
        assert!(check(&file(&usual)).is_ok());
        assert!(check(&file(&[("M", 1024 * MIB), ("I", 64), ("P", 8)])).is_ok());
        for bad in [
            ("M", 1 << 42),
            ("I", 1 << 32),
            ("I", u64::MAX),
            ("P", 0xff_ffff),
            ("R", 1 << 60),
        ] {
            for at in 0..=usual.len() {
                let mut parts = usual.to_vec();
                parts.insert(at, bad);
                let refused = check(&file(&parts));
                assert!(matches!(refused, Err(Error::TooMuch)), "{bad:?} at {at}");
            }
        }
    }

    #[test]
    fn the_old_format_is_looked_at_too() {
        let file = |rounds: u64| {
            let mut out = KDBX.to_vec();
            out.extend([1, 0, 3, 0, ROUNDS_KDBX3, 8, 0]);
            out.extend(rounds.to_le_bytes());
            out.extend([END, 0, 0]);
            out
        };
        assert!(check(&file(60_000_000)).is_ok());
        assert!(matches!(check(&file(1 << 40)), Err(Error::TooMuch)));
    }

    #[test]
    fn a_cut_off_header_and_keepass_1_are_no_database() {
        let whole = file(&[("M", 1), ("I", 1)]);
        for end in 0..whole.len() {
            assert!(matches!(check(&whole[..end]), Err(Error::Damaged)));
        }
        let mut one = whole.clone();
        one[4] = 0x65;
        assert!(matches!(check(&one), Err(Error::Damaged)));
    }
}
