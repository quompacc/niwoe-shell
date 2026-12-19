//! How glibc's allocator hands memory back to the system.
//!
//! By default glibc raises its mmap threshold (up to 32 MiB) and its trim
//! threshold (up to 64 MiB) after the first large buffer is freed. From
//! then on a decoded wallpaper, its scaled copy and the frames come from
//! the heaps of the worker threads' arenas, and what is freed there stays
//! resident: `malloc_trim` does not shrink the top of a thread's heap.
//! Measured in the shell, every wallpaper change left tens of MB behind.
//!
//! [`release_large_frees`] fixes both thresholds once at start: buffers of
//! [`MMAP_THRESHOLD`] and more are mapped on their own and unmapped when
//! freed, and heaps give back free memory above the default trim threshold
//! again. The programs pool their per-frame buffers, so this adds no
//! system calls to drawing.

/// Allocations of this size and larger get their own mapping. Matches the
/// shell's scratch pool, which keeps buffers up to this size.
pub const MMAP_THRESHOLD: usize = 1024 * 1024;

/// Fix glibc's thresholds so freed large buffers go back to the system.
/// Call once at the start of `main`, before threads are spawned. Returns
/// false if glibc refused, for the caller to log.
#[must_use]
pub fn release_large_frees() -> bool {
    // SAFETY: mallopt only changes glibc's own allocator parameters; it
    // takes no pointers. Setting M_MMAP_THRESHOLD also turns off the
    // dynamic adjustment of both thresholds.
    unsafe { libc::mallopt(libc::M_MMAP_THRESHOLD, MMAP_THRESHOLD as libc::c_int) == 1 }
}

/// Hand free heap pages of every arena back to the system. Call after a
/// large surface or picture was dropped, never per frame.
pub fn trim() {
    // SAFETY: malloc_trim only walks glibc's own arenas; it takes no
    // pointers and is safe to call at any time from any thread.
    unsafe {
        libc::malloc_trim(0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_threshold_is_accepted() {
        assert!(release_large_frees());
        trim();
    }
}
