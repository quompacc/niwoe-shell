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
