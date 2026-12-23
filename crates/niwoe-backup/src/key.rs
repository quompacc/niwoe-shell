//! The key of a backup: without it nobody reads the files, the owner
//! included.

use std::io::Read;
use std::path::Path;

/// No letters that look like a digit or like each other (0/o, 1/l/i).
const LETTERS: &[u8; 31] = b"abcdefghjkmnpqrstuvwxyz23456789";
const GROUPS: usize = 6;
const GROUP: usize = 4;

/// A new key: 24 characters in groups of four, almost 119 random bits.
pub fn generate() -> std::io::Result<String> {
    let mut random = std::fs::File::open("/dev/urandom")?;
    let mut key = String::with_capacity(GROUPS * (GROUP + 1));
    let mut count = 0;
    while count < GROUPS * GROUP {
        let mut byte = [0u8];
        random.read_exact(&mut byte)?;
        let index = usize::from(byte[0]);
        // The rest of 256 would make some letters likelier.
        if index >= 256 / LETTERS.len() * LETTERS.len() {
            continue;
        }
        if count > 0 && count % GROUP == 0 {
            key.push('-');
        }
        key.push(LETTERS[index % LETTERS.len()] as char);
        count += 1;
    }
    Ok(key)
}

pub fn read(path: &Path) -> std::io::Result<String> {
    Ok(std::fs::read_to_string(path)?
        .trim_end_matches(['\n', '\r'])
        .to_string())
}

pub fn write(path: &Path, key: &str) -> std::io::Result<()> {
    crate::settings::write_private(path, format!("{key}\n").as_bytes())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;

    #[test]
    fn keys_differ_and_have_no_letters_to_mix_up() {
        let (a, b) = (generate().unwrap(), generate().unwrap());
        assert_ne!(a, b);
        assert_eq!(a.len(), 29);
        assert_eq!(a.split('-').count(), GROUPS);
        assert!(!a.contains(['0', 'o', '1', 'l', 'i']));
        let mut letters = LETTERS.to_vec();
        letters.sort_unstable();
        letters.dedup();
        assert_eq!(letters.len(), 31);
    }

    #[test]
    fn only_the_owner_can_read_the_file() {
        let dir = std::env::temp_dir().join(format!("niwoe-key-{}", std::process::id()));
        let file = dir.join("key");
        write(&file, "abcd-efgh").unwrap();
        write(&file, "with space ").unwrap();
        assert_eq!(read(&file).unwrap(), "with space ");
        let mode = std::fs::metadata(&file).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
