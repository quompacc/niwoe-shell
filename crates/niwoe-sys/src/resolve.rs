//! Questions to the name server beyond addresses (MX, SRV), asked by the C
//! library's resolver, so with the system's own settings.

use std::ffi::CString;
use std::os::raw::{c_char, c_int, c_uchar};

extern "C" {
    fn res_query(
        name: *const c_char,
        class: c_int,
        kind: c_int,
        answer: *mut c_uchar,
        length: c_int,
    ) -> c_int;
}

/// The answer to `name` as it came, unread. Waits some seconds at worst.
pub fn query(name: &str, kind: u16) -> Option<Vec<u8>> {
    let name = CString::new(name).ok()?;
    let mut answer = vec![0u8; 16 * 1024];
    let room = answer.len() as c_int;
    // SAFETY: a C string and a buffer of the length told, both alive over
    // the call; glibc keeps the resolver's state per thread.
    let length = unsafe { res_query(name.as_ptr(), 1, kind.into(), answer.as_mut_ptr(), room) };
    // The length can be more than what fitted.
    let length = usize::try_from(length)
        .ok()
        .filter(|n| *n <= answer.len())?;
    answer.truncate(length);
    Some(answer)
}
