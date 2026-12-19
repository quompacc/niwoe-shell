//! The typed password, kept in one fixed buffer.
//!
//! Copy of `niwoe-lock/src/password.rs`; there is no shared crate both
//! depend on that already has `zeroize`.
//!
//! The buffer is reserved once with [`CAPACITY`] bytes and never grows, so
//! no reallocation leaves an old copy behind; input beyond it is refused.
//! Removed characters are zeroed before they are cut off, and the whole
//! buffer is zeroed when it is cleared or dropped (`Zeroizing`).

use zeroize::{Zeroize, Zeroizing};

/// Bytes of UTF-8 the password field takes.
pub(crate) const CAPACITY: usize = 256;

pub(crate) fn new() -> Zeroizing<String> {
    Zeroizing::new(String::with_capacity(CAPACITY))
}

/// Append `ch`; false when it does not fit.
pub(crate) fn push(password: &mut Zeroizing<String>, ch: char) -> bool {
    if password.len() + ch.len_utf8() > CAPACITY.min(password.capacity()) {
        return false;
    }
    password.push(ch);
    true
}

/// Remove the last character.
pub(crate) fn backspace(password: &mut Zeroizing<String>) {
    let Some((i, _)) = password.char_indices().next_back() else {
        return;
    };
    // Safety: the bytes from `i` on are one whole character; they are
    // zeroed and cut off, so the string stays valid UTF-8.
    let bytes = unsafe { password.as_mut_vec() };
    bytes[i..].zeroize();
    bytes.truncate(i);
}

/// Empty it, zeroing every byte; the buffer is kept.
pub(crate) fn clear(password: &mut Zeroizing<String>) {
    password.zeroize();
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn input_beyond_the_capacity_is_refused_and_the_buffer_never_moves() {
        let mut password = new();
        let start = password.as_ptr();
        while push(&mut password, 'a') {}
        assert_eq!(password.len(), CAPACITY);
        assert!(!push(&mut password, 'é'));
        assert_eq!(password.as_ptr(), start);
        clear(&mut password);
        assert!(password.is_empty());
        assert!(password.capacity() >= CAPACITY);
        assert!(push(&mut password, 'b'));
        assert_eq!(password.as_ptr(), start);
    }

    #[test]
    fn backspace_zeroes_the_removed_character() {
        let mut password = new();
        for ch in "aé".chars() {
            push(&mut password, ch);
        }
        backspace(&mut password);
        assert_eq!(password.as_str(), "a");
        // The two bytes of 'é' behind the end are zero now.
        let behind = unsafe { std::slice::from_raw_parts(password.as_ptr().add(1), 2) };
        assert_eq!(behind, [0, 0]);
        backspace(&mut password);
        backspace(&mut password);
        assert!(password.is_empty());
    }
}
