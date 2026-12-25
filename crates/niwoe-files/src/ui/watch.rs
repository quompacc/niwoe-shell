//! Following changes: the open folder and NIWOE's settings with inotify,
//! and the mount table, so sticks and shares come and go at the left.

use std::ffi::{CStr, CString};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};
use std::time::Duration;

use smithay_client_toolkit::reexports::calloop::channel::Sender;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode, PostAction};

use super::Ui;

/// Changes within this pause are read together.
const SETTLE: Duration = Duration::from_millis(300);
const FOLDER: u32 = libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_MOVED_FROM
    | libc::IN_MOVED_TO
    | libc::IN_CLOSE_WRITE
    | libc::IN_ATTRIB
    | libc::IN_DELETE_SELF
    | libc::IN_MOVE_SELF
    | libc::IN_ONLYDIR;
const SETTINGS: u32 = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_ONLYDIR;

pub struct Watch {
    fd: RawFd,
    settings: i32,
    folder: Option<(PathBuf, i32)>,
    settling: bool,
}

impl Watch {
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
            read(fd.as_raw_fd(), |watch, config| ui.changed(watch, config));
            Ok(PostAction::Continue)
        });
        if let Err(e) = inserted {
            tracing::warn!("inotify source: {e}");
            return None;
        }
        let mut watch = Watch {
            fd,
            settings: -1,
            folder: None,
            settling: false,
        };
        watch.settings = watch.add(&niwoe_config::config_directory(), SETTINGS);
        Some(watch)
    }

    fn add(&self, dir: &Path, what: u32) -> i32 {
        let Ok(c) = CString::new(dir.as_os_str().as_encoded_bytes()) else {
            return -1;
        };
        // SAFETY: a valid descriptor and C string.
        unsafe { libc::inotify_add_watch(self.fd, c.as_ptr(), what) }
    }

    /// Follow `dir` from now on.
    pub fn follow(&mut self, dir: &Path) {
        if self.folder.as_ref().is_some_and(|(d, _)| d == dir) {
            return;
        }
        // One descriptor stands for one folder, however often it is
        // watched: the settings' own stays.
        if let Some((_, old)) = self.folder.take().filter(|(_, w)| *w != self.settings) {
            // SAFETY: removes a watch of our own instance.
            unsafe { libc::inotify_rm_watch(self.fd, old) };
        }
        let watch = self.add(dir, FOLDER | libc::IN_MASK_ADD);
        if watch >= 0 {
            self.folder = Some((dir.to_owned(), watch));
        }
    }
}

/// Every event waiting: its watch, and whether it is about `config.toml`.
fn read(fd: RawFd, mut each: impl FnMut(i32, bool)) {
    let mut buf = [0u8; 4096];
    let head = std::mem::size_of::<libc::inotify_event>();
    loop {
        // SAFETY: reads into a buffer we own, at most its length.
        let n = unsafe { libc::read(fd, buf.as_mut_ptr().cast(), buf.len()) };
        if n <= 0 {
            return;
        }
        let mut at = 0usize;
        while at + head <= n as usize {
            // SAFETY: the kernel wrote a whole event header here.
            let event: libc::inotify_event =
                unsafe { std::ptr::read_unaligned(buf.as_ptr().add(at).cast()) };
            let end = (at + head + event.len as usize).min(buf.len());
            let name = CStr::from_bytes_until_nul(&buf[at + head..end]);
            each(event.wd, name.is_ok_and(|n| n == c"config.toml"));
            at = end;
        }
    }
}

/// Say when something was mounted or unmounted: the kernel wakes a poll on
/// the mount table with an error state (proc(5)).
pub fn mounts(changed: Sender<()>) {
    let wait = move || {
        let Ok(table) = std::fs::File::open("/proc/self/mountinfo") else {
            return;
        };
        let mut poll = libc::pollfd {
            fd: table.as_raw_fd(),
            events: libc::POLLPRI,
            revents: 0,
        };
        loop {
            // SAFETY: one valid pollfd, for as long as it takes.
            let n = unsafe { libc::poll(&mut poll, 1, -1) };
            if n < 0 {
                let e = std::io::Error::last_os_error();
                if e.kind() != std::io::ErrorKind::Interrupted {
                    return;
                }
            } else if poll.revents & (libc::POLLPRI | libc::POLLERR) == 0
                || changed.send(()).is_err()
            {
                return;
            }
        }
    };
    if let Err(e) = std::thread::Builder::new()
        .name("mounts".into())
        .spawn(wait)
    {
        tracing::warn!("mounts: {e}");
    }
}

impl Ui {
    fn changed(&mut self, watch: i32, config: bool) {
        let Some(w) = self.watch.as_mut() else { return };
        if watch == w.settings && config {
            self.restyle();
            return;
        }
        if w.settling || w.folder.as_ref().is_none_or(|(_, f)| *f != watch) {
            return;
        }
        w.settling = self
            .handle
            .insert_source(Timer::from_duration(SETTLE), |_, _, ui| {
                if let Some(w) = ui.watch.as_mut() {
                    w.settling = false;
                }
                ui.read_again();
                TimeoutAction::Drop
            })
            .is_ok();
    }
}
