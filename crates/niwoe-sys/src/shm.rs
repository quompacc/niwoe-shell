//! Anonymous shared memory for Wayland `wl_shm` buffers: a `memfd`
//! of a fixed size, mapped read-write into this process.
//!
//! The descriptor is handed to the compositor (`wl_shm.create_pool`) and can
//! be dropped afterwards; the mapping stays valid until [`Mapping`] is
//! dropped, which unmaps it.

use std::ffi::CStr;
use std::io;
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd};
use std::ptr::NonNull;

/// A shared, read-write mapping of a memfd; unmapped on drop.
pub struct Mapping {
    ptr: NonNull<u8>,
    len: usize,
}

// SAFETY: the mapping is owned by exactly one `Mapping`; nothing else in this
// process holds its pointer, so moving it to another thread is sound.
unsafe impl Send for Mapping {}

impl Mapping {
    pub fn len(&self) -> usize {
        self.len
    }

    pub fn is_empty(&self) -> bool {
        self.len == 0
    }

    pub fn as_mut_slice(&mut self) -> &mut [u8] {
        // SAFETY: `ptr` points to `len` mapped, writable bytes that live
        // until `self` is dropped, and `&mut self` makes this the only view.
        unsafe { std::slice::from_raw_parts_mut(self.ptr.as_ptr(), self.len) }
    }
}

impl Drop for Mapping {
    fn drop(&mut self) {
        // SAFETY: `ptr`/`len` are exactly what `mmap` returned in `create`,
        // and no slice into the mapping outlives `self`.
        unsafe { libc::munmap(self.ptr.as_ptr().cast(), self.len) };
    }
}

/// A new memfd called `name`, `len` bytes long (`len` > 0), and its mapping.
pub fn create(name: &CStr, len: usize) -> io::Result<(OwnedFd, Mapping)> {
    // SAFETY: `name` is a NUL-terminated C string.
    let raw_fd = unsafe { libc::memfd_create(name.as_ptr(), libc::MFD_CLOEXEC) };
    if raw_fd < 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: memfd_create returned a new descriptor owned by this call.
    let fd = unsafe { OwnedFd::from_raw_fd(raw_fd) };
    let size =
        libc::off_t::try_from(len).map_err(|_| io::Error::from(io::ErrorKind::InvalidInput))?;
    // SAFETY: `fd` is a valid, open memfd.
    if unsafe { libc::ftruncate(fd.as_raw_fd(), size) } != 0 {
        return Err(io::Error::last_os_error());
    }
    // SAFETY: a fresh shared mapping of `len` bytes of a file that is `len`
    // bytes long; the kernel picks the address.
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            len,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            fd.as_raw_fd(),
            0,
        )
    };
    if ptr == libc::MAP_FAILED {
        return Err(io::Error::last_os_error());
    }
    let ptr = NonNull::new(ptr.cast()).ok_or_else(|| io::Error::other("mmap returned null"))?;
    Ok((fd, Mapping { ptr, len }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_mapping_is_shared_with_the_file() {
        let (fd, mut map) = create(c"niwoe-sys-test", 4096).expect("memfd");
        assert_eq!(map.len(), 4096);
        assert!(map.as_mut_slice().iter().all(|&b| b == 0));
        map.as_mut_slice()[100] = 0xab;
        let mut byte = [0u8; 1];
        // SAFETY: reads one byte into a local buffer from a valid descriptor.
        let n = unsafe { libc::pread(fd.as_raw_fd(), byte.as_mut_ptr().cast(), 1, 100) };
        assert_eq!(n, 1);
        assert_eq!(byte[0], 0xab);
        // The mapping outlives the descriptor.
        drop(fd);
        map.as_mut_slice()[4095] = 1;
        assert_eq!(map.as_mut_slice()[100], 0xab);
    }

    #[test]
    fn a_zero_length_mapping_is_refused() {
        assert!(create(c"niwoe-sys-test", 0).is_err());
    }
}

#[cfg(feature = "wayland")]
pub use buffer::create_buffer;

#[cfg(feature = "wayland")]
mod buffer {
    use std::os::fd::AsFd;

    use wayland_client::protocol::{wl_buffer, wl_shm, wl_shm_pool};
    use wayland_client::{Dispatch, QueueHandle};

    /// A new ARGB8888 `wl_buffer` of `width` × `height` over its own memfd
    /// called `name`; the pool and the descriptor are released at once.
    pub fn create_buffer<D>(
        shm: &wl_shm::WlShm,
        name: &std::ffi::CStr,
        width: u32,
        height: u32,
        qh: &QueueHandle<D>,
    ) -> std::io::Result<(super::Mapping, wl_buffer::WlBuffer)>
    where
        D: Dispatch<wl_shm_pool::WlShmPool, ()> + Dispatch<wl_buffer::WlBuffer, ()> + 'static,
    {
        let stride = width * 4;
        let size = stride as usize * height as usize;
        let (fd, mapping) = super::create(name, size)?;
        let pool = shm.create_pool(fd.as_fd(), size as i32, qh, ());
        let buffer = pool.create_buffer(
            0,
            width as i32,
            height as i32,
            stride as i32,
            wl_shm::Format::Argb8888,
            qh,
            (),
        );
        pool.destroy();
        Ok((mapping, buffer))
    }
}
