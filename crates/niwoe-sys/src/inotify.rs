//! Following changes in folders with inotify. The programs put
//! [`Inotify::events`] into their event loop and hand what comes to
//! [`each`].

use std::ffi::{CStr, CString};
use std::io;
use std::os::fd::{AsRawFd, BorrowedFd, FromRawFd, OwnedFd};
use std::path::{Path, PathBuf};

/// Something in a folder came, went or changed, or the folder itself did.
pub const FOLDER: u32 = libc::IN_CREATE
    | libc::IN_DELETE
    | libc::IN_MOVED_FROM
    | libc::IN_MOVED_TO
    | libc::IN_CLOSE_WRITE
    | libc::IN_ATTRIB
    | libc::IN_DELETE_SELF
    | libc::IN_MOVE_SELF
    | libc::IN_ONLYDIR;
/// A file was written or put in place.
pub const WRITTEN: u32 = libc::IN_CLOSE_WRITE | libc::IN_MOVED_TO | libc::IN_ONLYDIR;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Event {
    /// What [`Inotify::add`] gave.
    pub watch: i32,
    /// It is about NIWOE's `config.toml`.
    pub config: bool,
    /// The folder is not where it was any more.
    pub gone: bool,
}

pub struct Inotify(OwnedFd);

impl Inotify {
    pub fn new() -> io::Result<Inotify> {
        // SAFETY: inotify_init1 has no preconditions.
        let raw = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
        if raw < 0 {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: a new descriptor that nothing else owns.
        Ok(Inotify(unsafe { OwnedFd::from_raw_fd(raw) }))
    }

    /// For the event loop: becomes readable with every change.
    pub fn events(&self) -> io::Result<OwnedFd> {
        self.0.try_clone()
    }

    /// Follow `dir`. One folder has one number, however often it is added.
    /// This asks the disk: not for a folder whose server may be gone.
    pub fn add(&self, dir: &Path, what: u32) -> Option<i32> {
        let c = CString::new(dir.as_os_str().as_encoded_bytes()).ok()?;
        let what = what | libc::IN_MASK_ADD;
        // SAFETY: a valid descriptor and C string.
        let watch = unsafe { libc::inotify_add_watch(self.0.as_raw_fd(), c.as_ptr(), what) };
        (watch >= 0).then_some(watch)
    }

    pub fn remove(&self, watch: i32) {
        // SAFETY: a watch of our own instance; one that is gone is refused.
        unsafe { libc::inotify_rm_watch(self.0.as_raw_fd(), watch) };
    }
}

/// Every event that waits at `fd`.
pub fn each(fd: BorrowedFd, mut each: impl FnMut(Event)) {
    let mut buf = [0u8; 4096];
    let head = std::mem::size_of::<libc::inotify_event>();
    loop {
        // SAFETY: reads into a buffer we own, at most its length.
        let n = unsafe { libc::read(fd.as_raw_fd(), buf.as_mut_ptr().cast(), buf.len()) };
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
            let gone = libc::IN_IGNORED | libc::IN_DELETE_SELF | libc::IN_MOVE_SELF;
            each(Event {
                watch: event.wd,
                config: name.is_ok_and(|n| n == c"config.toml"),
                gone: event.mask & (gone | libc::IN_UNMOUNT) != 0,
            });
            at = end;
        }
    }
}

/// What a window with one folder follows: that one and NIWOE's settings.
pub struct Followed {
    inotify: Inotify,
    settings: Option<i32>,
    folder: Option<(PathBuf, i32)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Change {
    Settings,
    Folder,
}

impl Followed {
    pub fn new(settings: Option<&Path>) -> io::Result<Followed> {
        let inotify = Inotify::new()?;
        Ok(Followed {
            settings: settings.and_then(|dir| inotify.add(dir, WRITTEN)),
            inotify,
            folder: None,
        })
    }

    pub fn events(&self) -> io::Result<OwnedFd> {
        self.inotify.events()
    }

    /// Follow `dir` from now on. Whether that is new.
    pub fn follow(&mut self, dir: &Path) -> bool {
        if self.folder.as_ref().is_some_and(|(d, _)| d == dir) {
            return false;
        }
        self.leave();
        let watch = self.inotify.add(dir, FOLDER);
        self.folder = watch.map(|watch| (dir.to_owned(), watch));
        self.folder.is_some()
    }

    /// Follow no folder but `dir`, if that is the one.
    pub fn only(&mut self, dir: &Path) {
        if self.folder.as_ref().is_some_and(|(d, _)| d != dir) {
            self.leave();
        }
    }

    /// Follow no folder any more.
    pub fn none(&mut self) {
        self.leave();
    }

    /// For a program without an event loop: sleeps until something happens.
    /// Whether it is still wanted, that is, somebody reads what it writes.
    pub fn wait(&self) -> bool {
        let ask = |fd, events| libc::pollfd {
            fd,
            events,
            revents: 0,
        };
        let mut all = [
            ask(self.inotify.0.as_raw_fd(), libc::POLLIN),
            ask(libc::STDOUT_FILENO, 0),
        ];
        // SAFETY: two valid entries.
        let n = unsafe { libc::poll(all.as_mut_ptr(), 2, -1) };
        let again = n < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted;
        again || n > 0 && all[1].revents == 0
    }

    fn leave(&mut self) {
        // The folder of the settings stays followed.
        let own = self.folder.take().filter(|f| Some(f.1) != self.settings);
        if let Some((_, watch)) = own {
            self.inotify.remove(watch);
        }
    }

    /// What `event` means here.
    pub fn change(&mut self, event: Event) -> Option<Change> {
        let watch = Some(event.watch);
        if watch == self.settings && event.config {
            return Some(Change::Settings);
        }
        if self.folder.as_ref().map(|f| f.1) != watch {
            return None;
        }
        if event.gone {
            // Another one can come to its place: that is a new one.
            self.leave();
        }
        Some(Change::Folder)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::fd::AsFd;

    #[test]
    fn a_folder_that_was_replaced_is_followed_again() {
        let base = crate::scrap::Scrap::new("inotify");
        let (dir, conf) = (base.join("ordner"), base.join("conf"));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::create_dir_all(&conf).unwrap();
        let mut followed = Followed::new(Some(&conf)).unwrap();
        let fd = followed.events().unwrap();
        let changes = |followed: &mut Followed| {
            let mut out = Vec::new();
            each(fd.as_fd(), |e| out.extend(followed.change(e)));
            out.dedup();
            out
        };
        assert!(followed.follow(&dir));
        assert!(!followed.follow(&dir));
        std::fs::write(dir.join("a"), "a").unwrap();
        assert_eq!(changes(&mut followed), [Change::Folder]);
        std::fs::write(conf.join("config.toml"), "a").unwrap();
        std::fs::write(conf.join("anderes"), "a").unwrap();
        // Told when nobody has the file open any more. A program that another
        // test starts at this moment holds it until its exec.
        let since = std::time::Instant::now();
        while !changes(&mut followed).contains(&Change::Settings) {
            assert!(since.elapsed().as_secs() < 10, "the settings changed");
            std::thread::sleep(std::time::Duration::from_millis(5));
        }

        for moved in [false, true] {
            if moved {
                std::fs::rename(&dir, base.join("weg")).unwrap();
            } else {
                std::fs::remove_dir_all(&dir).unwrap();
            }
            std::fs::create_dir(&dir).unwrap();
            assert_eq!(changes(&mut followed), [Change::Folder]);
            // The end of the old one can be told a little later.
            let since = std::time::Instant::now();
            while !followed.follow(&dir) {
                assert!(since.elapsed().as_secs() < 10, "it is another folder");
                std::thread::sleep(std::time::Duration::from_millis(5));
                changes(&mut followed);
            }
            changes(&mut followed);
            std::fs::write(dir.join("b"), "b").unwrap();
            assert_eq!(changes(&mut followed), [Change::Folder]);
        }
        followed.only(&base);
        changes(&mut followed);
        std::fs::write(dir.join("c"), "c").unwrap();
        assert_eq!(changes(&mut followed), []);
    }
}
