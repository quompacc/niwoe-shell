//! The password of the lock screen, checked by PAM.

use zeroize::Zeroizing;

/// `assets/pam.d/niwoe-lock`.
const SERVICE: &str = "niwoe-lock";

/// Returns `true` on success. Blocking.
pub fn authenticate(username: &str, password: &Zeroizing<String>) -> bool {
    niwoe_sys::pam::authenticate(SERVICE, username, password)
        .inspect_err(|code| tracing::debug!(code, "the password was not taken"))
        .is_ok()
}
