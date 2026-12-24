//! What the login shows of a user: the mode (dark or light), the corners
//! (round or square, as the user's layout has them) and a small,
//! already blurred copy of the user's own wallpaper. The shell writes them
//! for its user, the login (as `_greeter`, without access to any home)
//! reads them for the user chosen on its card.
//!
//! `/var/lib/niwoe/appearance` is world-writable with the sticky bit
//! (1777 root:root, set up by the package). Each user has a directory
//! named after the uid, made by the user (0755), with `mode` (`dark` or
//! `light`), `corners` (`round` or `square`) and `wallpaper.png` (the blurred quarter-size picture, 0644).
//! Everyone may write there, so the login trusts a file only when it and
//! its directory belong to the uid it is read for, are no links, are a
//! regular file and directory, and stay within a few bytes or megabytes.
//! Anything else is ignored: the login then shows the system's look.

use std::fs::{self, File, OpenOptions};
use std::io::{self, Read};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use crate::blur::Small;

/// The shared directory.
pub const STORE: &str = "/var/lib/niwoe/appearance";
const MODE_FILE: &str = "mode";
const CORNERS_FILE: &str = "corners";
const PICTURE_FILE: &str = "wallpaper.png";
/// Largest mode or corners file read.
const MAX_MODE_BYTES: u64 = 16;
/// Largest picture file read.
pub const MAX_PICTURE_BYTES: u64 = 4 << 20;
/// Largest side of the picture (a quarter of an 8K screen).
pub const MAX_PICTURE_SIDE: u32 = 2048;

/// The two modes of the one design language.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Dark,
    Light,
}

impl Mode {
    /// The theme of this name, if it is one of the two modes.
    pub fn from_theme(name: &str) -> Option<Mode> {
        match name {
            "dark" => Some(Mode::Dark),
            "light" => Some(Mode::Light),
            _ => None,
        }
    }

    pub fn theme(self) -> &'static str {
        match self {
            Mode::Dark => "dark",
            Mode::Light => "light",
        }
    }

    /// Exactly `dark` or `light`, with at most one line end.
    fn parse(bytes: &[u8]) -> Option<Mode> {
        let text = std::str::from_utf8(bytes).ok()?;
        Mode::from_theme(text.strip_suffix('\n').unwrap_or(text))
    }
}

/// A user's directory in `store`.
pub fn user_dir(store: &Path, uid: u32) -> PathBuf {
    store.join(uid.to_string())
}

/// The mode the user `uid` left for the login.
pub fn read_mode(store: &Path, uid: u32) -> Option<Mode> {
    let bytes = read_owned(&user_dir(store, uid), MODE_FILE, uid, MAX_MODE_BYTES)?;
    let mode = Mode::parse(&bytes);
    if mode.is_none() {
        tracing::warn!(uid, "login look: mode file ignored");
    }
    mode
}

/// Whether the user `uid` has square corners, if a file says so.
pub fn read_square(store: &Path, uid: u32) -> Option<bool> {
    let bytes = read_owned(&user_dir(store, uid), CORNERS_FILE, uid, MAX_MODE_BYTES)?;
    let square = parse_square(&bytes);
    if square.is_none() {
        tracing::warn!(uid, "login look: corners file ignored");
    }
    square
}

/// Exactly `round` or `square`, with at most one line end.
fn parse_square(bytes: &[u8]) -> Option<bool> {
    match bytes.strip_suffix(b"\n").unwrap_or(bytes) {
        b"square" => Some(true),
        b"round" => Some(false),
        _ => None,
    }
}

/// The blurred picture the user `uid` left for the login.
pub fn read_picture(store: &Path, uid: u32) -> Option<Small> {
    let bytes = read_owned(&user_dir(store, uid), PICTURE_FILE, uid, MAX_PICTURE_BYTES)?;
    let decoded = std::panic::catch_unwind(|| decode(&bytes)).unwrap_or_else(|_| {
        Err(image::ImageError::IoError(io::Error::other(
            "decoder panicked",
        )))
    });
    match decoded {
        Ok(small) => small,
        Err(error) => {
            tracing::warn!(uid, %error, "login look: picture not readable");
            None
        }
    }
}

fn decode(bytes: &[u8]) -> image::ImageResult<Option<Small>> {
    let mut reader =
        image::ImageReader::with_format(io::Cursor::new(bytes), image::ImageFormat::Png);
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(MAX_PICTURE_SIDE);
    limits.max_image_height = Some(MAX_PICTURE_SIDE);
    limits.max_alloc = Some(64 << 20);
    reader.limits(limits);
    let rgb = reader.decode()?.into_rgb8();
    let (w, h) = (rgb.width() as usize, rgb.height() as usize);
    Ok(Small::from_rgb8(w, h, rgb.as_raw()))
}

/// `name` in `dir`, if both belong to `uid`, neither is a link, the file
/// is regular and at most `max` bytes long.
fn read_owned(dir: &Path, name: &str, uid: u32, max: u64) -> Option<Vec<u8>> {
    let dir_meta = fs::symlink_metadata(dir).ok()?;
    if !dir_meta.is_dir() || dir_meta.uid() != uid {
        if dir_meta.uid() != uid {
            tracing::warn!(uid, ?dir, "login look: directory of another owner ignored");
        }
        return None;
    }
    let mut file = match open_no_follow(&dir.join(name)) {
        Ok(file) => file,
        Err(error) if error.kind() == io::ErrorKind::NotFound => return None,
        Err(error) => {
            tracing::warn!(uid, name, %error, "login look: file ignored");
            return None;
        }
    };
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.uid() != uid || meta.len() > max {
        tracing::warn!(
            uid,
            name,
            "login look: file of another owner, kind or size ignored"
        );
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.by_ref().take(max + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= max).then_some(bytes)
}

/// Open for reading without following a final link and without waiting
/// on a FIFO someone put there.
fn open_no_follow(path: &Path) -> io::Result<File> {
    OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
}

/// The writing side, for the shell of the user `uid` (the caller's own).
pub struct Writer {
    dir: PathBuf,
    uid: u32,
}

impl Writer {
    /// The calling user's place in `store`, made if needed. `None` when
    /// the store is missing (not installed) or the place is not the
    /// user's own (someone else made it first).
    pub fn new(store: &Path) -> Option<Writer> {
        // SAFETY: getuid cannot fail.
        let uid = unsafe { libc::getuid() };
        let dir = user_dir(store, uid);
        if !store.is_dir() {
            tracing::info!(?store, "login look: no store, nothing written");
            return None;
        }
        match fs::DirBuilder::new().mode(0o755).create(&dir) {
            Ok(()) => {}
            Err(error) if error.kind() == io::ErrorKind::AlreadyExists => {}
            Err(error) => {
                tracing::warn!(?dir, %error, "login look: directory not made");
                return None;
            }
        }
        let meta = fs::symlink_metadata(&dir).ok()?;
        if !meta.is_dir() || meta.uid() != uid {
            tracing::warn!(?dir, "login look: directory is not ours, nothing written");
            return None;
        }
        Some(Writer { dir, uid })
    }

    /// Write the mode unless it is already there.
    pub fn mode(&self, mode: Mode) -> io::Result<()> {
        let path = self.dir.join(MODE_FILE);
        if read_owned(&self.dir, MODE_FILE, self.uid, MAX_MODE_BYTES)
            .is_some_and(|bytes| Mode::parse(&bytes) == Some(mode))
        {
            return Ok(());
        }
        write_shared(&path, format!("{}\n", mode.theme()).as_bytes())
    }

    /// Write the form of the corners unless it is already there.
    pub fn square(&self, square: bool) -> io::Result<()> {
        if read_owned(&self.dir, CORNERS_FILE, self.uid, MAX_MODE_BYTES)
            .is_some_and(|bytes| parse_square(&bytes) == Some(square))
        {
            return Ok(());
        }
        let word: &[u8] = if square { b"square\n" } else { b"round\n" };
        write_shared(&self.dir.join(CORNERS_FILE), word)
    }

    /// Store `small` as the login's picture.
    pub fn picture(&self, small: &Small) -> io::Result<()> {
        let rgb =
            image::RgbImage::from_raw(small.width as u32, small.height as u32, small.to_rgb8())
                .ok_or_else(|| io::Error::other("picture size"))?;
        let mut png = Vec::new();
        rgb.write_to(&mut io::Cursor::new(&mut png), image::ImageFormat::Png)
            .map_err(io::Error::other)?;
        write_shared(&self.dir.join(PICTURE_FILE), &png)
    }

    /// No own picture: the login shows the mode's.
    pub fn remove_picture(&self) -> io::Result<()> {
        match fs::remove_file(self.dir.join(PICTURE_FILE)) {
            Err(error) if error.kind() != io::ErrorKind::NotFound => Err(error),
            _ => Ok(()),
        }
    }

    pub fn has_picture(&self) -> bool {
        fs::symlink_metadata(self.dir.join(PICTURE_FILE)).is_ok_and(|m| m.is_file())
    }
}

/// Replace the file atomically, readable by the login (0644), never
/// following a link someone put in its place.
fn write_shared(path: &Path, bytes: &[u8]) -> io::Result<()> {
    niwoe_sys::atomic_file::write_atomic_in_place(path, bytes, niwoe_sys::atomic_file::MODE_SHARED)
}

#[cfg(test)]
#[path = "login_look_tests.rs"]
mod tests;
