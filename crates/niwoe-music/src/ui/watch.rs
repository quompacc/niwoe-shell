//! Following changes with inotify: the music folders on this computer (a
//! share reports only what this computer does), and NIWOE's settings, so
//! light and dark change while the window is open.

use std::collections::{HashMap, HashSet};
use std::ffi::{CStr, CString};
use std::os::fd::{AsRawFd, FromRawFd, OwnedFd, RawFd};
use std::path::{Path, PathBuf};
use std::time::Duration;

use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode, PostAction};

use super::Ui;
use crate::library::Library;

/// Changes within this pause are read together.
const SETTLE: Duration = Duration::from_secs(2);
const MASK: u32 = libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_MOVED_FROM
    | libc::IN_MOVED_TO
    | libc::IN_CLOSE_WRITE
    | libc::IN_ONLYDIR;

pub struct Watch {
    fd: RawFd,
    settings: i32,
    folders: HashMap<PathBuf, i32>,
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
            folders: HashMap::new(),
            settling: false,
        };
        if let Some(dir) = Some(niwoe_config::config_directory()) {
            watch.settings = watch.add(&dir);
        }
        Some(watch)
    }

    fn add(&self, dir: &Path) -> i32 {
        let Ok(c) = CString::new(dir.as_os_str().as_encoded_bytes()) else {
            return -1;
        };
        // SAFETY: a valid descriptor and C string.
        unsafe { libc::inotify_add_watch(self.fd, c.as_ptr(), MASK) }
    }

    /// Watch every folder of the collection. Whether one was added: what
    /// came into it before is not read yet.
    pub fn follow(&mut self, library: &Library, roots: &[PathBuf]) -> bool {
        let roots: Vec<&PathBuf> = roots
            .iter()
            .filter(|r| !r.to_string_lossy().contains("/gvfs/"))
            .collect();
        let mut want: HashSet<&Path> = roots.iter().map(|r| r.as_path()).collect();
        for song in &library.songs {
            let Some(root) = roots.iter().find(|r| song.path.starts_with(r)) else {
                continue;
            };
            for dir in song.path.ancestors().skip(1) {
                if !want.insert(dir) || dir == root.as_path() {
                    break;
                }
            }
        }
        let gone: Vec<PathBuf> = self
            .folders
            .keys()
            .filter(|dir| !want.contains(dir.as_path()))
            .cloned()
            .collect();
        for dir in gone {
            if let Some(watch) = self.folders.remove(&dir) {
                // SAFETY: removes a watch of our own instance.
                unsafe { libc::inotify_rm_watch(self.fd, watch) };
            }
        }
        let mut new = false;
        for dir in want {
            if self.folders.contains_key(dir) {
                continue;
            }
            let watch = self.add(dir);
            if watch >= 0 {
                self.folders.insert(dir.to_owned(), watch);
                new = true;
            }
        }
        new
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

impl Ui {
    fn changed(&mut self, watch: i32, config: bool) {
        let Some(w) = self.watch.as_mut() else { return };
        if watch == w.settings {
            if config {
                self.restyle();
            }
            return;
        }
        if w.folders.values().any(|&f| f == watch) {
            self.read_soon();
        }
    }

    pub(super) fn read_soon(&mut self) {
        let Some(w) = self.watch.as_mut().filter(|w| !w.settling) else {
            return;
        };
        w.settling = self
            .handle
            .insert_source(Timer::from_duration(SETTLE), |_, _, ui| {
                if let Some(w) = ui.watch.as_mut() {
                    w.settling = false;
                }
                ui.scanner.read(&ui.app.settings.folders);
                TimeoutAction::Drop
            })
            .is_ok();
    }
}
