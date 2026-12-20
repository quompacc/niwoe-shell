//! Finding a font file by family through fontconfig. Nothing is drawn
//! here; the file is then opened as a [`crate::Font`]. Used by the shell for
//! the theme's UI font and by the login for the wordmark.
#![allow(non_camel_case_types, non_upper_case_globals)]

use std::{
    ffi::{c_char, c_int, c_uchar, CStr, CString},
    path::PathBuf,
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
    fn FcPatternDestroy(pattern: *mut FcPattern);
}

/// The file of the font fontconfig picks for `pattern`, such as `"Inter"`
/// or `"Inter:weight=semibold"`. fontconfig always picks something; the
/// caller decides whether a substitute will do.
pub fn resolve(pattern: &str) -> Option<PathBuf> {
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
        let mut file: *mut FcChar8 = ptr::null_mut();
        let key = CString::new("file").ok()?;
        let get_result = FcPatternGetString(match_pattern, key.as_ptr(), 0, &mut file);
        let path = if get_result == FcResultMatch && !file.is_null() {
            CStr::from_ptr(file as *const c_char)
                .to_str()
                .ok()
                .map(PathBuf::from)
        } else {
            None
        };
        FcPatternDestroy(match_pattern);
        path
    }
}
