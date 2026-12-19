use std::ffi::CString;
use std::os::raw::{c_int, c_void};
use std::ptr;

use libc::{calloc, free, size_t, strdup};
use zeroize::Zeroizing;

/// Minimal Linux-PAM declarations (`security/_pam_types.h`, `pam_appl.h`).
/// Replaces the `pam-sys` crate, whose bindgen build needs an unversioned
/// `libclang.so` that Void does not ship.
mod ffi {
    use std::os::raw::{c_char, c_int, c_void};

    pub const PAM_SUCCESS: c_int = 0;
    pub const PAM_BUF_ERR: c_int = 5;
    pub const PAM_CONV_ERR: c_int = 19;
    pub const PAM_PROMPT_ECHO_OFF: c_int = 1;
    pub const PAM_PROMPT_ECHO_ON: c_int = 2;
    pub const PAM_ERROR_MSG: c_int = 3;
    pub const PAM_TEXT_INFO: c_int = 4;

    /// Opaque handle owned by libpam.
    #[repr(C)]
    pub struct pam_handle_t {
        _private: [u8; 0],
    }

    #[repr(C)]
    pub struct pam_message {
        pub msg_style: c_int,
        pub msg: *const c_char,
    }

    #[repr(C)]
    pub struct pam_response {
        pub resp: *mut c_char,
        pub resp_retcode: c_int,
    }

    pub type ConvFn = unsafe extern "C" fn(
        num_msg: c_int,
        msg: *mut *const pam_message,
        resp: *mut *mut pam_response,
        appdata_ptr: *mut c_void,
    ) -> c_int;

    #[repr(C)]
    pub struct pam_conv {
        pub conv: Option<ConvFn>,
        pub appdata_ptr: *mut c_void,
    }

    #[link(name = "pam")]
    extern "C" {
        pub fn pam_start(
            service_name: *const c_char,
            user: *const c_char,
            pam_conversation: *const pam_conv,
            pamh: *mut *mut pam_handle_t,
        ) -> c_int;
        pub fn pam_authenticate(pamh: *mut pam_handle_t, flags: c_int) -> c_int;
        pub fn pam_end(pamh: *mut pam_handle_t, pam_status: c_int) -> c_int;
    }
}
use ffi::{
    pam_authenticate, pam_conv, pam_end, pam_handle_t, pam_message, pam_response, pam_start,
    PAM_BUF_ERR, PAM_CONV_ERR, PAM_ERROR_MSG, PAM_PROMPT_ECHO_OFF, PAM_PROMPT_ECHO_ON, PAM_SUCCESS,
    PAM_TEXT_INFO,
};

const PAM_SERVICE: &str = "niwoe-lock";

struct ConvData {
    user: CString,
    pass: CString,
}

impl Drop for ConvData {
    fn drop(&mut self) {
        // Zeroize our password copy
        let pass = std::mem::replace(&mut self.pass, CString::new("x").unwrap());
        let raw = pass.into_raw();
        unsafe {
            zero_c_string(raw);
            drop(CString::from_raw(raw));
        }
    }
}

/// Overwrite a NUL-terminated string with zeros, the NUL included.
unsafe fn zero_c_string(raw: *mut std::os::raw::c_char) {
    let len = libc::strlen(raw) + 1;
    for i in 0..len {
        std::ptr::write_volatile(raw.add(i) as *mut u8, 0);
    }
}

/// Free the first `filled` answers of a failed conversation, zeroed (one
/// may be the password), and the array itself.
unsafe fn free_responses(resp: *mut pam_response, filled: usize) {
    for i in 0..filled {
        let answer = (*resp.add(i)).resp;
        if !answer.is_null() {
            zero_c_string(answer);
            free(answer as *mut c_void);
        }
    }
    free(resp as *mut c_void);
}

/// The password as a C string, built in a buffer that already has room for
/// the NUL, so no reallocation leaves an unzeroed copy behind.
fn password_c_string(password: &str) -> Option<CString> {
    if password.contains('\0') {
        return None;
    }
    let mut bytes = Vec::with_capacity(password.len() + 1);
    bytes.extend_from_slice(password.as_bytes());
    CString::new(bytes).ok()
}

unsafe extern "C" fn conv_cb(
    num_msg: c_int,
    msg: *mut *const pam_message,
    out_resp: *mut *mut pam_response,
    appdata: *mut c_void,
) -> c_int {
    if num_msg <= 0 || appdata.is_null() || msg.is_null() || out_resp.is_null() {
        return PAM_CONV_ERR;
    }
    let resp = calloc(
        num_msg as usize,
        std::mem::size_of::<pam_response>() as size_t,
    ) as *mut pam_response;
    if resp.is_null() {
        return PAM_BUF_ERR;
    }
    let data = &*(appdata as *const ConvData);
    for i in 0..num_msg as isize {
        let m_ptr = *msg.offset(i);
        if m_ptr.is_null() {
            free_responses(resp, i as usize);
            return PAM_CONV_ERR;
        }
        let m = &*m_ptr;
        let r = &mut *resp.offset(i);
        match m.msg_style {
            x if x == PAM_PROMPT_ECHO_ON => {
                r.resp = strdup(data.user.as_ptr());
            }
            x if x == PAM_PROMPT_ECHO_OFF => {
                r.resp = strdup(data.pass.as_ptr());
            }
            x if x == PAM_TEXT_INFO || x == PAM_ERROR_MSG => {}
            _ => {
                free_responses(resp, i as usize);
                return PAM_CONV_ERR;
            }
        }
    }
    *out_resp = resp;
    PAM_SUCCESS
}

struct PamGuard {
    pamh: *mut pam_handle_t,
    status: c_int,
}

impl Drop for PamGuard {
    fn drop(&mut self) {
        if !self.pamh.is_null() {
            unsafe { pam_end(self.pamh, self.status) };
            self.pamh = ptr::null_mut();
        }
    }
}

/// Authenticate `username` with `password` against the system PAM service.
/// Returns `true` on success. Blocking.
pub fn authenticate(username: &str, password: &Zeroizing<String>) -> bool {
    if username.is_empty() {
        return false;
    }
    let user_c = match CString::new(username) {
        Ok(s) => s,
        Err(_) => return false,
    };
    let Some(pass_c) = password_c_string(password) else {
        return false;
    };
    let service_c = CString::new(PAM_SERVICE).unwrap();

    let conv_data = Box::new(ConvData {
        user: user_c.clone(),
        pass: pass_c,
    });
    let conv_data_ptr = Box::into_raw(conv_data);

    let conversation = pam_conv {
        conv: Some(conv_cb),
        appdata_ptr: conv_data_ptr as *mut c_void,
    };

    let mut pamh: *mut pam_handle_t = ptr::null_mut();
    let rc = unsafe {
        pam_start(
            service_c.as_ptr(),
            user_c.as_ptr(),
            &conversation,
            &mut pamh,
        )
    };
    if rc != PAM_SUCCESS || pamh.is_null() {
        tracing::warn!("pam_start failed: rc={}", rc);
        unsafe { drop(Box::from_raw(conv_data_ptr)) };
        return false;
    }

    let mut guard = PamGuard {
        pamh,
        status: PAM_SUCCESS,
    };
    let rc = unsafe { pam_authenticate(guard.pamh, 0) };
    guard.status = rc;
    let ok = rc == PAM_SUCCESS;
    if !ok {
        tracing::debug!("pam_authenticate failed: rc={}", rc);
    }
    drop(guard);
    unsafe { drop(Box::from_raw(conv_data_ptr)) };
    ok
}

#[cfg(test)]
mod tests {
    use super::ffi::*;
    use std::mem::{align_of, size_of};
    use std::os::raw::{c_char, c_int};

    #[test]
    fn the_password_c_string_needs_no_reallocation() {
        let c = super::password_c_string("geheim").unwrap();
        assert_eq!(c.as_bytes(), b"geheim");
        assert!(super::password_c_string("a\0b").is_none());
    }

    #[test]
    fn struct_layout_matches_linux_pam() {
        // struct pam_message { int msg_style; const char *msg; }
        assert_eq!(size_of::<pam_message>(), 2 * size_of::<*const c_char>());
        // struct pam_response { char *resp; int resp_retcode; }
        assert_eq!(size_of::<pam_response>(), 2 * size_of::<*const c_char>());
        // struct pam_conv { conv fn pointer; void *appdata_ptr; }
        assert_eq!(size_of::<pam_conv>(), 2 * size_of::<*const c_char>());
        assert_eq!(align_of::<pam_conv>(), align_of::<*const c_char>());
        assert_eq!(size_of::<Option<ConvFn>>(), size_of::<*const c_char>());
    }

    /// Compares our constants with the installed Linux-PAM header when it is
    /// present (pam-devel is a build dependency on Void, Fedora and in CI).
    #[test]
    fn constants_match_installed_header() {
        let Ok(header) = std::fs::read_to_string("/usr/include/security/_pam_types.h") else {
            return;
        };
        let value = |name: &str| -> Option<c_int> {
            header.lines().find_map(|line| {
                let mut parts = line.split_whitespace();
                (parts.next() == Some("#define") && parts.next() == Some(name))
                    .then(|| parts.next()?.parse().ok())
                    .flatten()
            })
        };
        for (name, ours) in [
            ("PAM_SUCCESS", PAM_SUCCESS),
            ("PAM_BUF_ERR", PAM_BUF_ERR),
            ("PAM_CONV_ERR", PAM_CONV_ERR),
            ("PAM_PROMPT_ECHO_OFF", PAM_PROMPT_ECHO_OFF),
            ("PAM_PROMPT_ECHO_ON", PAM_PROMPT_ECHO_ON),
            ("PAM_ERROR_MSG", PAM_ERROR_MSG),
            ("PAM_TEXT_INFO", PAM_TEXT_INFO),
        ] {
            assert_eq!(value(name), Some(ours), "{name}");
        }
    }

    #[test]
    fn pam_start_with_unknown_service_does_not_crash() {
        // Exercises the real libpam link. An unknown service still yields a
        // handle (it falls back to "other"), so only the call path is checked.
        let service = std::ffi::CString::new("niwoe-lock-test-nonexistent").unwrap();
        let user = std::ffi::CString::new("nobody").unwrap();
        let conv = pam_conv {
            conv: None,
            appdata_ptr: std::ptr::null_mut(),
        };
        let mut pamh: *mut pam_handle_t = std::ptr::null_mut();
        let rc = unsafe { pam_start(service.as_ptr(), user.as_ptr(), &conv, &mut pamh) };
        if !pamh.is_null() {
            unsafe { pam_end(pamh, rc) };
        }
    }
}
