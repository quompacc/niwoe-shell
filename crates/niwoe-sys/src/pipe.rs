//! Reading and writing pipes to other programs (the clipboard) with a time
//! limit, so one that hangs never stops ours. For short threads.

use std::fs::File;
use std::io::{Read, Write};
use std::os::fd::{AsRawFd, OwnedFd};
use std::time::Instant;

/// Waits until `fd` can be read or written; false when the time is up.
fn ready(fd: &impl AsRawFd, events: libc::c_short, until: Instant) -> bool {
    loop {
        let left = until.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return false;
        }
        let mut poll = libc::pollfd {
            fd: fd.as_raw_fd(),
            events,
            revents: 0,
        };
        let wait = left.as_millis().clamp(1, 60_000) as libc::c_int;
        // SAFETY: one valid pollfd that lives through the call.
        match unsafe { libc::poll(&raw mut poll, 1, wait) } {
            0 => return false,
            n if n > 0 => return true,
            _ if std::io::Error::last_os_error().kind() == std::io::ErrorKind::Interrupted => {}
            _ => return false,
        }
    }
}

/// Everything from a pipe; `None` when it is more than `limit` or too slow.
pub fn receive(fd: OwnedFd, limit: usize, until: Instant) -> Option<Vec<u8>> {
    let mut file = File::from(fd);
    let mut out = Vec::new();
    let mut chunk = [0u8; 16 * 1024];
    loop {
        if !ready(&file, libc::POLLIN, until) {
            return None;
        }
        match file.read(&mut chunk) {
            Ok(0) => return Some(out),
            Ok(n) if out.len() + n > limit => return None,
            Ok(n) => out.extend_from_slice(&chunk[..n]),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            Err(_) => return None,
        }
    }
}

/// Writes `data` to a program that may be slow or never read.
pub fn send(fd: OwnedFd, data: &[u8], until: Instant) {
    // Without this one large write could block for good.
    // SAFETY: plain flag calls on a descriptor we own.
    unsafe {
        let flags = libc::fcntl(fd.as_raw_fd(), libc::F_GETFL);
        if flags >= 0 {
            libc::fcntl(fd.as_raw_fd(), libc::F_SETFL, flags | libc::O_NONBLOCK);
        }
    }
    let mut file = File::from(fd);
    let mut left = data;
    while !left.is_empty() && ready(&file, libc::POLLOUT, until) {
        match file.write(left) {
            Ok(0) => return,
            Ok(n) => left = &left[n..],
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::WouldBlock | std::io::ErrorKind::Interrupted
                ) => {}
            Err(_) => return,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    fn pipe() -> (OwnedFd, OwnedFd) {
        let (r, w) = std::io::pipe().unwrap();
        (r.into(), w.into())
    }

    fn soon(ms: u64) -> Instant {
        Instant::now() + Duration::from_millis(ms)
    }

    #[test]
    fn a_large_entry_goes_through_whole() {
        let data: Vec<u8> = (0..500_000u32).map(|i| i as u8).collect();
        let (r, w) = pipe();
        let sent = data.clone();
        let writer = std::thread::spawn(move || send(w, &sent, soon(5000)));
        assert_eq!(receive(r, 1 << 20, soon(5000)), Some(data));
        writer.join().unwrap();
    }

    #[test]
    fn too_much_and_too_slow_are_given_up() {
        let (r, w) = pipe();
        let writer = std::thread::spawn(move || send(w, &[b'x'; 5000], soon(1000)));
        assert_eq!(receive(r, 4000, soon(1000)), None);
        writer.join().unwrap();
        // Nobody writes, nobody closes.
        let (r, _w) = pipe();
        assert_eq!(receive(r, 4000, soon(50)), None);
        // Nobody reads: the pipe fills up, the writer gives up in time.
        let (_r, w) = pipe();
        let start = Instant::now();
        send(w, &vec![0; 1 << 20], soon(100));
        assert!(start.elapsed() < Duration::from_secs(2));
    }
}
