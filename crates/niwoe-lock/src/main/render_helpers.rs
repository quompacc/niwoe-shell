fn create_anonymous_shm() -> Option<libc::c_int> {
    let name = b"niwoe-lock-shm\0";
    // SAFETY: name is a static NUL-terminated C string.
    let fd = unsafe { libc::memfd_create(name.as_ptr().cast(), libc::MFD_CLOEXEC) };
    (fd >= 0).then_some(fd)
}

fn create_shm_buffer(
    shm: &wl_shm::WlShm,
    width: u32,
    height: u32,
    qh: &QueueHandle<AppState>,
) -> Option<(*mut u8, usize, wl_buffer::WlBuffer)> {
    let stride = width * 4;
    let size = (stride * height) as usize;

    let raw_fd = create_anonymous_shm()?;
    if unsafe { libc::ftruncate(raw_fd, size as libc::off_t) } != 0 {
        tracing::error!(
            error = %std::io::Error::last_os_error(),
            "failed to size lock shared memory"
        );
        unsafe { libc::close(raw_fd) };
        return None;
    }
    let ptr = unsafe {
        libc::mmap(
            std::ptr::null_mut(),
            size,
            libc::PROT_READ | libc::PROT_WRITE,
            libc::MAP_SHARED,
            raw_fd,
            0,
        )
    };
    if ptr == libc::MAP_FAILED {
        tracing::error!(
            error = %std::io::Error::last_os_error(),
            "failed to map lock shared memory"
        );
        unsafe { libc::close(raw_fd) };
        return None;
    }

    let borrowed = unsafe { BorrowedFd::borrow_raw(raw_fd) };
    let pool = shm.create_pool(borrowed, size as i32, qh, ());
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
    unsafe { libc::close(raw_fd) };

    Some((ptr as *mut u8, size, buffer))
}
