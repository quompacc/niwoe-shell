//! Reading a text and writing it back so that nothing changes but what
//! was typed: encoding, byte order mark and line ends stay as they were.

use std::fs::{File, Metadata, OpenOptions};
use std::io::{self, Read, Write};
use std::os::fd::AsRawFd;
use std::os::unix::fs::{MetadataExt, OpenOptionsExt};
use std::path::Path;

use niwoe_i18n::t;
use niwoe_sys::atomic_file;

/// Larger files are not opened.
pub const MAX_BYTES: u64 = 64 << 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Encoding {
    #[default]
    Utf8,
    Utf16Le,
    Utf16Be,
    /// Texts of old Windows programs.
    Windows,
}

/// How the file is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Format {
    pub encoding: Encoding,
    /// It begins with a byte order mark.
    pub mark: bool,
    /// Every line ends with CR LF.
    pub crlf: bool,
}

/// Which state of the file this is: another one after someone wrote it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stamp {
    inode: u64,
    size: u64,
    time: (i64, i64),
}

impl Stamp {
    fn new(meta: &Metadata) -> Stamp {
        Stamp {
            inode: meta.ino(),
            size: meta.len(),
            time: (meta.mtime(), meta.mtime_nsec()),
        }
    }

    pub fn of(path: &Path) -> Option<Stamp> {
        std::fs::metadata(path).ok().map(|m| Stamp::new(&m))
    }
}

#[derive(Debug)]
pub struct Loaded {
    pub text: String,
    pub format: Format,
    /// `None`: there is no such file yet.
    pub stamp: Option<Stamp>,
}

#[derive(Debug)]
pub struct Saved {
    pub stamp: Option<Stamp>,
    /// The old encoding could not hold the text: now it is UTF-8.
    pub format: Format,
}

/// The text of `path`; a file that is not there is an empty one.
pub fn load(path: &Path) -> Result<Loaded, String> {
    // A pipe or device of that name must not hold up the program.
    let opened = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_NOCTTY)
        .open(path);
    let file = match opened {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            return Ok(Loaded {
                text: String::new(),
                format: Format::default(),
                stamp: None,
            })
        }
        Err(e) => return Err(said(&e)),
    };
    let meta = file.metadata().map_err(|e| said(&e))?;
    if !meta.is_file() {
        return Err(t!("This is not a file.").into());
    }
    if meta.len() > MAX_BYTES {
        return Err(t!("This file is too large to show.").into());
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(MAX_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| said(&e))?;
    if bytes.len() as u64 > MAX_BYTES {
        return Err(t!("This file is too large to show.").into());
    }
    let (text, format) = decode(bytes).ok_or_else(|| t!("This file is not a text.").to_owned())?;
    Ok(Loaded {
        text,
        format,
        stamp: Some(Stamp::new(&meta)),
    })
}

fn said(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::PermissionDenied => t!("You are not allowed to open this file.").into(),
        _ => e.to_string(),
    }
}

/// `None` for bytes that are no text.
pub fn decode(bytes: Vec<u8>) -> Option<(String, Format)> {
    let mut format = Format::default();
    let text = match bytes.as_slice() {
        [0xff, 0xfe, rest @ ..] => {
            format.encoding = Encoding::Utf16Le;
            wide(rest, u16::from_le_bytes)?
        }
        [0xfe, 0xff, rest @ ..] => {
            format.encoding = Encoding::Utf16Be;
            wide(rest, u16::from_be_bytes)?
        }
        all if all.contains(&0) => return None,
        [0xef, 0xbb, 0xbf, rest @ ..] => {
            format.mark = true;
            String::from_utf8(rest.to_vec()).ok()?
        }
        _ => match String::from_utf8(bytes) {
            Ok(text) => text,
            Err(e) => {
                format.encoding = Encoding::Windows;
                e.as_bytes().iter().map(|b| of_windows(*b)).collect()
            }
        },
    };
    format.mark |= matches!(format.encoding, Encoding::Utf16Le | Encoding::Utf16Be);
    // Mixed line ends are left alone: then a CR is a character.
    let ends = text.matches('\n').count();
    format.crlf =
        ends > 0 && text.matches("\r\n").count() == ends && text.matches('\r').count() == ends;
    let text = match format.crlf {
        true => text.replace("\r\n", "\n"),
        false => text,
    };
    Some((text, format))
}

fn wide(bytes: &[u8], of: fn([u8; 2]) -> u16) -> Option<String> {
    let (pairs, rest) = bytes.as_chunks::<2>();
    let units = pairs.iter().map(|p| of(*p));
    let text: Option<String> = char::decode_utf16(units).map(Result::ok).collect();
    text.filter(|t| rest.is_empty() && !t.contains('\0'))
}

/// 0x80 to 0x9f of Windows-1252; the five it leaves open stay as they are.
const WINDOWS: [char; 32] = [
    '€', '\u{81}', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '\u{8d}', 'Ž', '\u{8f}',
    '\u{90}', '‘', '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '\u{9d}', 'ž', 'Ÿ',
];

fn of_windows(b: u8) -> char {
    match b {
        0x80..=0x9f => WINDOWS[usize::from(b - 0x80)],
        _ => char::from(b),
    }
}

fn to_windows(c: char) -> Option<u8> {
    if let Some(i) = WINDOWS.iter().position(|w| *w == c) {
        return Some(0x80 + i as u8);
    }
    u8::try_from(u32::from(c))
        .ok()
        .filter(|b| !(0x80..=0x9f).contains(b))
}

/// The bytes of `text`, and how it is written now.
pub fn encode(text: &str, mut format: Format) -> (Vec<u8>, Format) {
    let ends;
    let text = match format.crlf {
        true => {
            ends = text.replace('\n', "\r\n");
            ends.as_str()
        }
        false => text,
    };
    if format.encoding == Encoding::Windows {
        let bytes: Option<Vec<u8>> = text.chars().map(to_windows).collect();
        if let Some(bytes) = bytes {
            return (bytes, format);
        }
        format.encoding = Encoding::Utf8;
    }
    let wide = |of: fn(u16) -> [u8; 2]| {
        let units = std::iter::once(0xfeff).chain(text.encode_utf16());
        units.flat_map(of).collect()
    };
    let bytes = match format.encoding {
        Encoding::Utf16Le => wide(u16::to_le_bytes),
        Encoding::Utf16Be => wide(u16::to_be_bytes),
        _ if format.mark => [b"\xef\xbb\xbf", text.as_bytes()].concat(),
        _ => text.as_bytes().to_vec(),
    };
    (bytes, format)
}

/// Write `text` to `path`: the old file stays whole until the new one is.
pub fn save(path: &Path, text: &str, format: Format) -> Result<Saved, String> {
    let (bytes, format) = encode(text, format);
    write(path, &bytes).map_err(|e| match e.kind() {
        io::ErrorKind::PermissionDenied | io::ErrorKind::ReadOnlyFilesystem => {
            t!("You are not allowed to change this file.").into()
        }
        io::ErrorKind::StorageFull | io::ErrorKind::QuotaExceeded => {
            t!("There is no room left on the drive.").to_owned()
        }
        io::ErrorKind::NotFound => t!("The folder of this file is gone.").into(),
        _ => e.to_string(),
    })?;
    Ok(Saved {
        stamp: Stamp::of(path),
        format,
    })
}

fn write(path: &Path, bytes: &[u8]) -> io::Result<()> {
    let old = match std::fs::metadata(path) {
        Ok(meta) => meta,
        Err(e) if e.kind() == io::ErrorKind::NotFound => {
            let mut file = OpenOptions::new().write(true).create_new(true).open(path)?;
            file.write_all(bytes)?;
            return file.sync_all();
        }
        Err(e) => return Err(e),
    };
    if !old.is_file() {
        return Err(io::ErrorKind::PermissionDenied.into());
    }
    // One may not write a file that says so, even if the folder would let
    // it be replaced.
    let mut file = OpenOptions::new()
        .write(true)
        .custom_flags(libc::O_NONBLOCK)
        .open(path)?;
    // SAFETY: geteuid has no preconditions and cannot fail.
    let own = old.uid() == unsafe { libc::geteuid() };
    if own && old.nlink() == 1 {
        match atomic_file::write_atomic(path, bytes, atomic_file::MODE_SHARED) {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {}
            done => return done,
        }
    }
    // Another owner, further names or a folder that takes no new file:
    // only writing into the file itself keeps them.
    over(&mut file, bytes)
}

fn over(file: &mut File, bytes: &[u8]) -> io::Result<()> {
    // Room first: half a file would be worse than none written.
    let len = libc::off_t::try_from(bytes.len()).map_err(io::Error::other)?;
    // SAFETY: an open file of ours; its content and length stay.
    let room = unsafe { libc::fallocate(file.as_raw_fd(), libc::FALLOC_FL_KEEP_SIZE, 0, len) };
    if room != 0 {
        let e = io::Error::last_os_error();
        let full = [io::ErrorKind::StorageFull, io::ErrorKind::QuotaExceeded];
        if full.contains(&e.kind()) {
            return Err(e);
        }
    }
    file.write_all(bytes)?;
    file.set_len(bytes.len() as u64)?;
    file.sync_all()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::PermissionsExt;
    use std::path::PathBuf;

    fn dir(tag: &str) -> PathBuf {
        let d = std::env::temp_dir().join(format!("niwoe-preview-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        d
    }

    #[test]
    fn what_was_read_is_written_back_byte_for_byte() {
        let mut utf16 = vec![0xff, 0xfe];
        utf16.extend("Grüße\r\n🙂".encode_utf16().flat_map(u16::to_le_bytes));
        let all: [&[u8]; 9] = [
            b"",
            "Grüße\nzwei\n".as_bytes(),
            b"ohne Ende",
            b"a\r\nb\r\n",
            b"gemischt\r\nx\ny\r",
            b"\xef\xbb\xbfmit Marke\n",
            b"Gr\xfc\xdfe \x80 \x81\r\n",
            &utf16,
            b"\xfe\xff\0a\0\n",
        ];
        for bytes in all {
            let (text, format) = decode(bytes.to_vec()).unwrap();
            assert_eq!(encode(&text, format), (bytes.to_vec(), format), "{text:?}");
        }
        assert_eq!(decode(b"Gr\xfc\xdfe".to_vec()).unwrap().0, "Grüße");
    }

    #[test]
    fn bytes_are_no_text_and_new_letters_need_utf8() {
        assert!(decode(b"\x7fELF\0\0".to_vec()).is_none());
        assert!(decode(vec![0xff, 0xfe, 0]).is_none());
        let old = Format {
            encoding: Encoding::Windows,
            ..Format::default()
        };
        let (bytes, format) = encode("Łódź", old);
        assert_eq!(bytes, "Łódź".as_bytes());
        assert_eq!(format.encoding, Encoding::Utf8);
    }

    #[test]
    fn saving_keeps_links_modes_and_further_names() {
        let d = dir("save");
        let (path, link, twin) = (d.join("a.sh"), d.join("link"), d.join("twin"));
        std::fs::write(&path, "alt, und viel länger").unwrap();
        std::fs::set_permissions(&path, PermissionsExt::from_mode(0o750)).unwrap();
        std::os::unix::fs::symlink(&path, &link).unwrap();
        save(&link, "neu", Format::default()).unwrap();
        assert!(std::fs::symlink_metadata(&link).unwrap().is_symlink());
        let mode = std::fs::metadata(&path).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o750);
        std::fs::hard_link(&path, &twin).unwrap();
        let saved = save(&path, "x", Format::default()).unwrap();
        assert_eq!(std::fs::read(&twin).unwrap(), b"x");
        assert_eq!(saved.stamp, Stamp::of(&path));
        save(&d.join("neu.txt"), "da", Format::default()).unwrap();
        assert_eq!(load(&d.join("neu.txt")).unwrap().text, "da");
        assert!(save(&d.join("fort/x"), "", Format::default()).is_err());
        assert!(load(&d).is_err());
        assert!(load(&d.join("nichts")).unwrap().stamp.is_none());
        std::fs::remove_dir_all(&d).unwrap();
    }

    #[test]
    fn a_file_that_may_only_be_read_stays_as_it_is() {
        let d = dir("readonly");
        let path = d.join("a.txt");
        std::fs::write(&path, "alt").unwrap();
        std::fs::set_permissions(&path, PermissionsExt::from_mode(0o444)).unwrap();
        // SAFETY: geteuid has no preconditions; root may write everything.
        if unsafe { libc::geteuid() } != 0 {
            assert!(save(&path, "neu", Format::default()).is_err());
            assert_eq!(std::fs::read(&path).unwrap(), b"alt");
        }
        std::fs::remove_dir_all(&d).unwrap();
    }
}
