//! One-time codes (TOTP) that count down.

use keepass::db::{Entry, TOTP};
use zeroize::Zeroizing;

pub struct Code {
    pub digits: Zeroizing<String>,
    /// Seconds it is still good for, out of `period`.
    pub left: u64,
    pub period: u64,
}

/// The code of `entry` at `time` (seconds since 1970). None without one, or
/// when what is stored cannot be read.
pub fn code(entry: &Entry, time: u64) -> Option<Code> {
    let stored = entry.get_raw_otp_value()?;
    let mut address = Zeroizing::new(stored.to_owned());
    // The standard says six digits when none are named; keepass takes eight
    // (its issue 412).
    if !address.contains("digits=") {
        let more = match address.contains('?') {
            true => "&digits=6",
            false => "?digits=6",
        };
        address.push_str(more);
    }
    let totp: TOTP = address.parse().ok()?;
    if totp.period == 0 || !(6..=8).contains(&totp.digits) {
        return None;
    }
    let made = totp.value_at(time);
    Some(Code {
        digits: Zeroizing::new(made.code),
        left: totp.period - time % totp.period,
        period: totp.period,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use keepass::Database;

    fn at(address: &str, time: u64) -> Option<(String, u64)> {
        let mut db = Database::new();
        let mut root = db.root_mut();
        let mut entry = root.add_entry();
        entry.set_protected("otp", address);
        code(&entry, time).map(|c| (c.digits.to_string(), c.left))
    }

    // The secret and the times of RFC 6238, appendix B.
    const SECRET: &str = "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ";

    #[test]
    fn codes_are_those_of_the_standard() {
        let eight = format!("otpauth://totp/x?secret={SECRET}&period=30&digits=8");
        assert_eq!(at(&eight, 59), Some(("94287082".into(), 1)));
        assert_eq!(at(&eight, 1_111_111_109), Some(("07081804".into(), 1)));
    }

    #[test]
    fn six_digits_when_none_are_named() {
        let plain = format!("otpauth://totp/x?secret={SECRET}");
        assert_eq!(at(&plain, 59), Some(("287082".into(), 1)));
    }

    #[test]
    fn what_cannot_be_read_gives_no_code() {
        assert_eq!(at("nonsense", 59), None);
        let never = format!("otpauth://totp/x?secret={SECRET}&period=0");
        assert_eq!(at(&never, 59), None);
    }
}
