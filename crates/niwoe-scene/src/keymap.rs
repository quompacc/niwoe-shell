//! The keymap the compositor sends (`wl_keyboard.keymap`): an xkb text
//! keymap in a file descriptor, mapped read-only for the moment it takes
//! to compile it.

use std::os::fd::{AsRawFd, OwnedFd};

use xkbcommon::xkb;

/// Compile the xkb text keymap of `size` bytes in `fd`; `None` when it
/// cannot be mapped or is not a valid keymap.
pub fn from_fd(ctx: &xkb::Context, fd: &OwnedFd, size: u32) -> Option<xkb::Keymap> {
    let size = size as usize;
    if size == 0 {
        return None;
    }
    // SAFETY: a private read-only mapping of the descriptor the compositor
    // sent; it is unmapped below before the function returns.
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            size,
            libc::PROT_READ,
            libc::MAP_PRIVATE,
            fd.as_raw_fd(),
            0,
        )
    };
    if ptr == libc::MAP_FAILED {
        return None;
    }
    // SAFETY: the mapping above is `size` bytes long and lives until munmap.
    let bytes = unsafe { std::slice::from_raw_parts(ptr as *const u8, size) };
    let len = size.saturating_sub(1); // strip trailing NUL
    let keymap = std::str::from_utf8(&bytes[..len]).ok().and_then(|s| {
        xkb::Keymap::new_from_string(ctx, s.to_string(), xkb::KEYMAP_FORMAT_TEXT_V1, 0)
    });
    // SAFETY: unmaps exactly the mapping made above; `bytes` is not used after.
    unsafe { libc::munmap(ptr, size) };
    keymap
}

/// Whether a shortcut modifier is held: Ctrl, Alt or Super (Logo). A key
/// pressed with one of them (Super+T, Ctrl+Alt+Del, …) is no input: it
/// neither types into a password nor sends it. AltGr is the third level,
/// not Alt, and still types (`@`, `€`, `{` on a German keyboard).
pub fn is_shortcut(state: &xkb::State) -> bool {
    [xkb::MOD_NAME_CTRL, xkb::MOD_NAME_ALT, xkb::MOD_NAME_LOGO]
        .into_iter()
        .any(|name| state.mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE))
}

#[cfg(test)]
mod tests {
    use super::*;

    // evdev codes; xkb adds 8.
    const KEY_Q: u32 = 16;
    const KEY_E: u32 = 18;
    const KEY_LEFTCTRL: u32 = 29;
    const KEY_LEFTALT: u32 = 56;
    const KEY_RIGHTALT: u32 = 100;
    const KEY_LEFTMETA: u32 = 125;

    fn german() -> xkb::State {
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap =
            xkb::Keymap::new_from_names(&ctx, "", "", "de", "", None, xkb::KEYMAP_COMPILE_NO_FLAGS)
                .expect("compile de keymap (needs xkb data installed)");
        xkb::State::new(&keymap)
    }

    fn hold(state: &mut xkb::State, key: u32) {
        state.update_key(xkb::Keycode::new(key + 8), xkb::KeyDirection::Down);
    }

    #[test]
    fn plain_keys_are_no_shortcut() {
        let state = german();
        assert!(!is_shortcut(&state));
        assert_eq!(state.key_get_utf8(xkb::Keycode::new(KEY_Q + 8)), "q");
    }

    #[test]
    fn ctrl_alt_and_super_make_a_shortcut() {
        for modifier in [KEY_LEFTCTRL, KEY_LEFTALT, KEY_LEFTMETA] {
            let mut state = german();
            hold(&mut state, modifier);
            assert!(is_shortcut(&state), "modifier {modifier}");
        }
    }

    #[test]
    fn altgr_still_types_the_third_level() {
        let mut state = german();
        hold(&mut state, KEY_RIGHTALT);
        assert!(!is_shortcut(&state));
        assert_eq!(state.key_get_utf8(xkb::Keycode::new(KEY_Q + 8)), "@");
        assert_eq!(state.key_get_utf8(xkb::Keycode::new(KEY_E + 8)), "€");
    }
}
