//! Copying the content of a file the quick way: shared blocks where the
//! file system can, else inside the kernel, else by hand. And what belongs
//! to a file beside its content.

use std::ffi::CString;
use std::fs::File;
use std::io::{self, Read, Write};
use std::os::fd::{AsRawFd, IntoRawFd};
use std::os::unix::ffi::OsStrExt;
use std::os::unix::fs::MetadataExt;
use std::path::Path;

/// `FICLONE` of linux/fs.h.
const CLONE: libc::c_ulong = 0x4004_9409;
const CHUNK: usize = 8 * 1024 * 1024;
const BUFFER: usize = 1024 * 1024;

/// Copy all of `from` into the empty `to`. `step` hears how many bytes were
/// added and stops the copy with `false`; the answer says whether it ran to
/// the end.
pub fn content(
    mut from: &File,
    mut to: &File,
    step: &mut dyn FnMut(u64) -> bool,
) -> io::Result<bool> {
    // SAFETY: two open descriptors; the kernel checks everything else.
    if unsafe { libc::ioctl(to.as_raw_fd(), CLONE, from.as_raw_fd()) } == 0 {
        return Ok(step(from.metadata()?.len()));
    }
    loop {
        // SAFETY: open descriptors; null offsets use their own positions.
        let n = unsafe {
            libc::copy_file_range(
                from.as_raw_fd(),
                std::ptr::null_mut(),
                to.as_raw_fd(),
                std::ptr::null_mut(),
                CHUNK,
                0,
            )
        };
        match n {
            // The end, or a file the kernel cannot copy: the loop below
            // reads on from here and finds out.
            0 => break,
            n if n > 0 => {
                if !step(n as u64) {
                    return Ok(false);
                }
            }
            _ => match io::Error::last_os_error() {
                e if e.kind() == io::ErrorKind::Interrupted => {}
                e if e.raw_os_error() == Some(libc::ENOSPC) => return Err(e),
                _ => break,
            },
        }
    }
    let mut buffer = vec![0; BUFFER];
    loop {
        let n = match from.read(&mut buffer) {
            Err(e) if e.kind() == io::ErrorKind::Interrupted => continue,
            n => n?,
        };
        if n == 0 {
            return Ok(true);
        }
        to.write_all(&buffer[..n])?;
        if !step(n as u64) {
            return Ok(false);
        }
    }
}

/// Give `to` the times of `meta`, unfollowed. A file system that keeps none
/// is no failure.
pub fn times(to: &Path, meta: &std::fs::Metadata) {
    let Ok(path) = CString::new(to.as_os_str().as_bytes()) else {
        return;
    };
    let time = |sec, nsec| libc::timespec {
        tv_sec: sec,
        tv_nsec: nsec,
    };
    let times = [
        time(meta.atime(), meta.atime_nsec()),
        time(meta.mtime(), meta.mtime_nsec()),
    ];
    // SAFETY: a C string and two timespecs, both alive during the call.
    unsafe {
        libc::utimensat(
            libc::AT_FDCWD,
            path.as_ptr(),
            times.as_ptr(),
            libc::AT_SYMLINK_NOFOLLOW,
        );
    }
}

/// Copy the user's own attributes (tags, where a download came from).
pub fn attributes(from: &File, to: &File) {
    these(from, to, |name| name.starts_with(b"user."));
}

/// Also who else may use it: for a file that takes the place of `from`.
pub fn attributes_and_access(from: &File, to: &File) {
    const ACCESS: &[u8] = b"system.posix_acl_access";
    these(from, to, |name| {
        name.starts_with(b"user.") || name == ACCESS
    });
}

fn these(from: &File, to: &File, wanted: impl Fn(&[u8]) -> bool) {
    let mut names = vec![0u8; 64 * 1024];
    // SAFETY: the buffer is as long as it is said to be.
    let n = unsafe { libc::flistxattr(from.as_raw_fd(), names.as_mut_ptr().cast(), names.len()) };
    let Ok(n) = usize::try_from(n) else {
        return;
    };
    for name in names[..n].split(|b| *b == 0) {
        if !wanted(name) {
            continue;
        }
        let Ok(name) = CString::new(name) else {
            continue;
        };
        let mut value = vec![0u8; 64 * 1024];
        // SAFETY: as above, with a C string for the name.
        let n = unsafe {
            libc::fgetxattr(
                from.as_raw_fd(),
                name.as_ptr(),
                value.as_mut_ptr().cast(),
                value.len(),
            )
        };
        if let Ok(n) = usize::try_from(n) {
            // SAFETY: `n` bytes of the buffer were just written.
            unsafe {
                libc::fsetxattr(
                    to.as_raw_fd(),
                    name.as_ptr(),
                    value.as_ptr().cast(),
                    n.min(value.len()),
                    0,
                );
            }
        }
    }
}

/// Close a file that was written, and hear whether all of it arrived: a
/// drive in the network may keep an error until then. For one reached
/// through a program (FUSE: gvfs) [`settle`] does nothing, so its server is
/// waited for here.
pub fn close(file: File) -> io::Result<()> {
    const FUSE: i64 = 0x6573_5546;
    // SAFETY: plain numbers, filled by the call.
    let mut about: libc::statfs = unsafe { std::mem::zeroed() };
    // SAFETY: an open descriptor and a valid place for the answer.
    let known = unsafe { libc::fstatfs(file.as_raw_fd(), &mut about) } == 0;
    #[allow(clippy::unnecessary_cast)]
    if known && about.f_type as i64 == FUSE {
        match file.sync_all() {
            // It cannot be asked for.
            Err(e)
                if matches!(
                    e.raw_os_error(),
                    Some(libc::EINVAL | libc::ENOSYS | libc::ENOTSUP)
                ) => {}
            done => done?,
        }
    }
    // SAFETY: the descriptor is given up here and closed once.
    if unsafe { libc::close(file.into_raw_fd()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

/// Wait until everything written to the drive of `path` really is on it.
pub fn settle(path: &Path) -> io::Result<()> {
    let dir = File::open(path)?;
    // SAFETY: an open descriptor.
    if unsafe { libc::syncfs(dir.as_raw_fd()) } != 0 {
        return Err(io::Error::last_os_error());
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_attributes_and_times_arrive_and_a_copy_can_be_stopped() {
        let dir = std::env::temp_dir().join(format!("niwoe-copy-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (a, b) = (dir.join("a"), dir.join("b"));
        let text: Vec<u8> = (0..20_000_000u32).map(|n| n as u8).collect();
        std::fs::write(&a, &text).unwrap();
        let from = File::open(&a).unwrap();
        let to = File::create(&b).unwrap();
        let mut sum = 0;
        let whole = content(&from, &to, &mut |n| {
            sum += n;
            true
        });
        assert!(whole.unwrap());
        assert_eq!(sum, text.len() as u64);
        assert!(std::fs::read(&b).unwrap() == text);
        attributes(&from, &to);
        let old = std::fs::metadata("/etc/passwd").unwrap();
        times(&b, &old);
        assert_eq!(std::fs::metadata(&b).unwrap().mtime(), old.mtime());
        let from = File::open(&a).unwrap();
        let to = File::create(&b).unwrap();
        assert!(!content(&from, &to, &mut |_| false).unwrap());
        settle(&dir).unwrap();
        let _ = std::fs::remove_dir_all(dir);
    }

    #[test]
    fn a_file_without_a_known_length_is_read_to_its_end() {
        let to = std::env::temp_dir().join(format!("niwoe-proc-{}", std::process::id()));
        let from = File::open("/proc/self/mountinfo").unwrap();
        content(&from, &File::create(&to).unwrap(), &mut |_| true).unwrap();
        assert!(std::fs::metadata(&to).unwrap().len() > 0);
        let _ = std::fs::remove_file(to);
    }
}
