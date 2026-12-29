//! New passwords from the system's random numbers.

use zeroize::Zeroizing;

/// Without those that look alike (0 O, 1 l I).
const UPPER: &[u8] = b"ABCDEFGHJKLMNPQRSTUVWXYZ";
const LOWER: &[u8] = b"abcdefghijkmnopqrstuvwxyz";
const DIGITS: &[u8] = b"23456789";
const SIGNS: &[u8] = b"!#$%&*+-=?@_";

pub const SHORTEST: usize = 8;
pub const LONGEST: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Letters {
    pub upper: bool,
    pub lower: bool,
    pub digits: bool,
    pub signs: bool,
}

impl Default for Letters {
    fn default() -> Self {
        Letters {
            upper: true,
            lower: true,
            digits: true,
            signs: true,
        }
    }
}

impl Letters {
    fn sets(self) -> Vec<&'static [u8]> {
        let all = [
            (self.upper, UPPER),
            (self.lower, LOWER),
            (self.digits, DIGITS),
            (self.signs, SIGNS),
        ];
        all.into_iter().filter(|s| s.0).map(|s| s.1).collect()
    }
}

/// A password with at least one letter of every chosen kind. None without a
/// kind, or when the system has no random numbers.
pub fn password(length: usize, letters: Letters) -> Option<Zeroizing<String>> {
    let sets = letters.sets();
    if sets.is_empty() {
        return None;
    }
    let all = sets.concat();
    let length = length.clamp(SHORTEST, LONGEST);
    // Drawn anew until every kind is in it: that favours no place in it.
    loop {
        let mut made = Zeroizing::new(String::with_capacity(length));
        for _ in 0..length {
            made.push(char::from(all[below(all.len())?]));
        }
        let has = |set: &&[u8]| made.bytes().any(|b| set.contains(&b));
        if sets.iter().all(has) {
            return Some(made);
        }
    }
}

/// How many bits of chance are in such a password.
pub fn bits(length: usize, letters: Letters) -> f64 {
    let count: usize = letters.sets().iter().map(|s| s.len()).sum();
    if count == 0 {
        return 0.0;
    }
    length as f64 * (count as f64).log2()
}

/// A number below `end` (at most 256), each as likely as the others: bytes
/// from the uneven rest are thrown away.
fn below(end: usize) -> Option<usize> {
    let fair = 256 - 256 % end;
    loop {
        let mut byte = [0u8];
        getrandom::fill(&mut byte).ok()?;
        if usize::from(byte[0]) < fair {
            return Some(usize::from(byte[0]) % end);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_chosen_kind_is_in_it_and_no_other() {
        let letters = Letters {
            signs: false,
            ..Letters::default()
        };
        for _ in 0..200 {
            let made = password(8, letters).unwrap();
            assert_eq!(made.len(), 8);
            for set in [UPPER, LOWER, DIGITS] {
                assert!(made.bytes().any(|b| set.contains(&b)));
            }
            assert!(!made.bytes().any(|b| SIGNS.contains(&b)));
        }
    }

    #[test]
    fn nothing_chosen_makes_nothing_and_lengths_have_limits() {
        let none = Letters {
            upper: false,
            lower: false,
            digits: false,
            signs: false,
        };
        assert!(password(20, none).is_none());
        assert_eq!(password(1, Letters::default()).unwrap().len(), SHORTEST);
        assert_eq!(password(999, Letters::default()).unwrap().len(), LONGEST);
    }

    #[test]
    fn the_numbers_are_even() {
        let mut seen = [0u32; 3];
        for _ in 0..30_000 {
            seen[below(3).unwrap()] += 1;
        }
        assert!(seen.iter().all(|n| (9_400..10_600).contains(n)), "{seen:?}");
    }

    #[test]
    fn a_usual_password_has_more_than_a_hundred_bits() {
        assert!(bits(20, Letters::default()) > 100.0);
    }
}
