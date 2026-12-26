//! Reading a whole file someone else may have put there.

use std::fs::{File, OpenOptions};
use std::io::Read;
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

/// Reads a regular file of at most `max_bytes`. The file is opened
/// non-blocking (so a FIFO cannot stall the thread), the type is checked
/// on the opened handle (so there is no check/use race), and the read itself
/// is bounded. Returns `None` for anything else.
pub fn read(path: &Path, max_bytes: u64) -> Option<Vec<u8>> {
    let file = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
        .ok()?;
    bounded(file, max_bytes)
}

fn bounded(file: File, max_bytes: u64) -> Option<Vec<u8>> {
    let meta = file.metadata().ok()?;
    if !meta.file_type().is_file() || meta.len() > max_bytes {
        return None;
    }
    let mut data = Vec::with_capacity(meta.len() as usize);
    file.take(max_bytes + 1).read_to_end(&mut data).ok()?;
    if data.len() as u64 > max_bytes {
        return None;
    }
    Some(data)
}
