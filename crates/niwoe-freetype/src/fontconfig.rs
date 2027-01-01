//! Finding a font file by family through fontconfig and reading it with a
//! size limit. Nothing is drawn here; the bytes are then opened as a
//! [`crate::Font`]. Used by the shell for the theme's UI font, by the lock
//! screen and the login for their text, the clock and the wordmark.
#![allow(non_camel_case_types, non_upper_case_globals)]

use std::{
    ffi::{c_char, c_int, c_uchar, CStr, CString},
    fs::File,
    io::Read,
    os::unix::fs::OpenOptionsExt,
    path::{Path, PathBuf},
    ptr,
};

type FcChar8 = c_uchar;
type FcBool = c_int;
enum FcConfig {}
enum FcPattern {}
type FcResult = c_int;
const FcMatchPattern: c_int = 0;
const FcResultMatch: FcResult = 0;
const FcResultNoMatch: FcResult = 1;

#[link(name = "fontconfig")]
extern "C" {
    fn FcInit() -> FcBool;
    fn FcNameParse(name: *const FcChar8) -> *mut FcPattern;
    fn FcConfigSubstitute(config: *mut FcConfig, pattern: *mut FcPattern, kind: c_int) -> FcBool;
    fn FcDefaultSubstitute(pattern: *mut FcPattern);
    fn FcFontMatch(
        config: *mut FcConfig,
        pattern: *mut FcPattern,
        result: *mut FcResult,
    ) -> *mut FcPattern;
    fn FcPatternGetString(
        pattern: *const FcPattern,
        object: *const c_char,
        n: c_int,
        s: *mut *mut FcChar8,
    ) -> FcResult;
    fn FcPatternGetInteger(
        pattern: *const FcPattern,
        object: *const c_char,
        n: c_int,
        i: *mut c_int,
    ) -> FcResult;
    fn FcPatternDestroy(pattern: *mut FcPattern);
}

/// The largest font file read. Inter's static faces are about 400 KiB, a
/// large CJK face some 20 MiB.
pub const MAX_FONT_BYTES: u64 = 32 << 20;

/// The bytes of the font for `pattern` (`"Inter"`, `"Inter:weight=light"`),
/// but only when fontconfig found that family itself, not a substitute
/// for it. `None` when it is missing, not a regular file, larger than
/// [`MAX_FONT_BYTES`] or unreadable; the caller then keeps its built-in
/// face. Of a collection (`Inter.ttc`) only the face fontconfig chose is
/// returned, see [`crate::collection`].
pub fn load(pattern: &str) -> Option<Vec<u8>> {
    let family = family_of(pattern);
    if family.is_empty() {
        return None;
    }
    let found = resolve_match(pattern)?;
    if !found
        .families
        .iter()
        .any(|name| name.trim().eq_ignore_ascii_case(family))
    {
        return None;
    }
    found.read()
}

/// [`load`], but whatever fontconfig picks will do.
pub fn load_any(pattern: &str) -> Option<Vec<u8>> {
    resolve_match(pattern)?.read()
}

/// The family of a fontconfig pattern: what stands before `:` or `,`.
fn family_of(pattern: &str) -> &str {
    pattern.split([':', ',']).next().unwrap_or("").trim()
}

/// A regular file of at most `max` bytes, read whole. Opening does not
/// block on a FIFO, and a file that grows while it is read is refused.
pub fn read_bounded(path: &Path, max: u64) -> Option<Vec<u8>> {
    let file = File::options()
        .read(true)
        .custom_flags(O_NONBLOCK | O_CLOEXEC)
        .open(path)
        .ok()?;
    let meta = file.metadata().ok()?;
    if !meta.is_file() || meta.len() > max {
        return None;
    }
    let mut bytes = Vec::with_capacity(meta.len() as usize);
    file.take(max + 1).read_to_end(&mut bytes).ok()?;
    (bytes.len() as u64 <= max).then_some(bytes)
}

// Open flags of Linux x86_64, without a dependency on `libc`.
const O_NONBLOCK: i32 = 0o4000;
const O_CLOEXEC: i32 = 0o2000000;

struct Match {
    path: PathBuf,
    /// Which face of the file.
    index: usize,
    families: Vec<String>,
}

impl Match {
    fn read(&self) -> Option<Vec<u8>> {
        crate::collection::single(read_bounded(&self.path, MAX_FONT_BYTES)?, self.index)
    }
}

/// The file of the font fontconfig picks for `pattern`, such as `"Inter"`
/// or `"Inter:weight=semibold"`. fontconfig always picks something; the
/// caller decides whether a substitute will do ([`load`] does not take
/// one).
pub fn resolve(pattern: &str) -> Option<PathBuf> {
    resolve_match(pattern).map(|found| found.path)
}

fn resolve_match(pattern: &str) -> Option<Match> {
    // SAFETY: every fontconfig pointer is created and checked here and
    // destroyed on every exit path.
    unsafe {
        if FcInit() == 0 {
            return None;
        }
        let pattern = CString::new(pattern).ok()?;
        let fc_pattern = FcNameParse(pattern.as_ptr() as *const FcChar8);
        if fc_pattern.is_null() {
            return None;
        }
        FcConfigSubstitute(ptr::null_mut(), fc_pattern, FcMatchPattern);
        FcDefaultSubstitute(fc_pattern);
        let mut result = FcResultNoMatch;
        let match_pattern = FcFontMatch(ptr::null_mut(), fc_pattern, &mut result);
        FcPatternDestroy(fc_pattern);
        if match_pattern.is_null() || result != FcResultMatch {
            if !match_pattern.is_null() {
                FcPatternDestroy(match_pattern);
            }
            return None;
        }
        let path = pattern_string(match_pattern, c"file", 0).map(PathBuf::from);
        let mut index = 0;
        if FcPatternGetInteger(match_pattern, c"index".as_ptr(), 0, &mut index) != FcResultMatch {
            index = 0;
        }
        // A face has a handful of family names (`Inter`, `Inter Light`).
        let families = (0..8)
            .map_while(|n| pattern_string(match_pattern, c"family", n))
            .collect();
        FcPatternDestroy(match_pattern);
        Some(Match {
            path: path?,
            // The upper half names an instance of a variable font.
            index: (index & 0xffff) as usize,
            families,
        })
    }
}

/// Value `n` of the string property `key`, copied out of the pattern.
///
/// # Safety
/// `pattern` is a live fontconfig pattern.
unsafe fn pattern_string(pattern: *const FcPattern, key: &CStr, n: c_int) -> Option<String> {
    let mut value: *mut FcChar8 = ptr::null_mut();
    if FcPatternGetString(pattern, key.as_ptr(), n, &mut value) != FcResultMatch || value.is_null()
    {
        return None;
    }
    CStr::from_ptr(value as *const c_char)
        .to_str()
        .ok()
        .map(str::to_owned)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_family_is_what_stands_before_the_properties() {
        assert_eq!(family_of("Inter"), "Inter");
        assert_eq!(family_of("Inter:weight=light"), "Inter");
        assert_eq!(family_of(" Adwaita Sans , Sans"), "Adwaita Sans");
        assert_eq!(family_of(":weight=light"), "");
    }

    #[test]
    fn a_family_that_is_not_installed_is_not_substituted() {
        assert!(load("NoSuchFamilyNiwoe:weight=light").is_none());
        assert!(load("").is_none());
    }

    /// Arch ships Inter as one collection: every cut looked like the first.
    #[test]
    fn a_heavier_cut_is_another_face() {
        let Some(regular) = load("Inter") else {
            return; // Not installed here.
        };
        let width = |bytes: Vec<u8>| {
            let mut font = crate::Font::from_bytes(bytes).expect("opens");
            font.measure_text("Notizen", 64.0).expect("measures").0
        };
        let (regular, bold) = (width(regular), width(load("Inter:weight=bold").unwrap()));
        assert!(bold > regular, "{bold} > {regular}");
    }

    #[test]
    fn reading_is_bounded() {
        let dir = std::env::temp_dir().join(format!("niwoe-ft-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("font.ttf");
        std::fs::write(&file, [7u8; 100]).unwrap();
        assert_eq!(read_bounded(&file, 100).map(|b| b.len()), Some(100));
        assert!(read_bounded(&file, 99).is_none());
        // A directory and a missing file are no font.
        assert!(read_bounded(&dir, MAX_FONT_BYTES).is_none());
        assert!(read_bounded(&dir.join("missing"), MAX_FONT_BYTES).is_none());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
