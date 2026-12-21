//! Watching the open folders with inotify while a dialog is open: one
//! watch per window's folder. A change marks the window; a short pause
//! later its folder is read again (many changes at once, one reading).

use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::Path;
use std::time::Duration;

use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode, PostAction};

use super::Ui;

/// Changes within this pause are read together.
const SETTLE: Duration = Duration::from_millis(300);

const MASK: u32 = libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_MOVED_FROM
    | libc::IN_MOVED_TO
    | libc::IN_CLOSE_WRITE
    | libc::IN_ATTRIB
    | libc::IN_DELETE_SELF
    | libc::IN_MOVE_SELF
    | libc::IN_ONLYDIR;

pub struct Watch {
    fd: RawFd,
    /// (watch descriptor, window): several windows may share one.
    watches: Vec<(i32, u32)>,
    pub settling: bool,
}

impl Watch {
    /// An inotify instance in the event loop; `None` when the user has
    /// none left (the dialog then does not follow changes).
    pub fn new(handle: &LoopHandle<'static, Ui>) -> Option<Watch> {
        // SAFETY: inotify_init1 has no preconditions.
        let raw = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if raw < 0 {
            tracing::warn!("inotify: {}", std::io::Error::last_os_error());
            return None;
        }
        // SAFETY: a new descriptor that nothing else owns.
        let owned = unsafe { OwnedFd::from_raw_fd(raw) };
        let fd = owned.as_raw_fd();
        let source = Generic::new(owned, Interest::READ, Mode::Level);
        let inserted = handle.insert_source(source, |_, fd, ui| {
            let mut buf = [0u8; 4096];
            loop {
                // SAFETY: reads into a buffer we own, at most its length.
                let n = unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
                if n <= 0 {
                    break;
                }
                let mut at = 0usize;
                let head = std::mem::size_of::<libc::inotify_event>();
                while at + head <= n as usize {
                    // SAFETY: the kernel wrote a whole event header here.
                    let event: libc::inotify_event =
                        unsafe { std::ptr::read_unaligned(buf.as_ptr().add(at).cast()) };
                    ui.folder_changed(event.wd);
                    at += head + event.len as usize;
                }
            }
            Ok(PostAction::Continue)
        });
        if let Err(e) = inserted {
            tracing::warn!("inotify source: {e}");
            return None;
        }
        Some(Watch {
            fd,
            watches: Vec::new(),
            settling: false,
        })
    }

    /// Window `window` now shows `dir`.
    pub fn set(&mut self, window: u32, dir: &Path) {
        self.remove(window);
        let Ok(c) = std::ffi::CString::new(dir.as_os_str().as_encoded_bytes()) else {
            return;
        };
        // SAFETY: a valid descriptor and C string.
        let wd = unsafe { libc::inotify_add_watch(self.fd, c.as_ptr(), MASK) };
        if wd >= 0 {
            self.watches.push((wd, window));
        }
    }

    pub fn remove(&mut self, window: u32) {
        let Some(i) = self.watches.iter().position(|&(_, w)| w == window) else {
            return;
        };
        let (wd, _) = self.watches.swap_remove(i);
        if !self.watches.iter().any(|&(other, _)| other == wd) {
            // SAFETY: removes a watch of our own instance.
            unsafe { libc::inotify_rm_watch(self.fd, wd) };
        }
    }

    /// The windows a change of `wd` concerns.
    pub fn windows(&self, wd: i32) -> impl Iterator<Item = u32> + '_ {
        self.watches
            .iter()
            .filter(move |&&(w, _)| w == wd)
            .map(|&(_, id)| id)
    }
}

/// Read the changed folders again after a pause.
pub fn settle_later(handle: &LoopHandle<'static, Ui>) -> bool {
    handle
        .insert_source(Timer::from_duration(SETTLE), |_, _, ui| {
            ui.reload_changed();
            TimeoutAction::Drop
        })
        .is_ok()
}
