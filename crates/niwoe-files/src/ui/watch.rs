//! Following changes: the open folder and NIWOE's settings with inotify,
//! and the mount table, so sticks and shares come and go at the left.

use std::os::fd::{AsFd, AsRawFd};
use std::time::Duration;

use niwoe_sys::inotify::{self, Change, Followed};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{
    Interest, LoopHandle, Mode, PostAction, RegistrationToken,
};

use super::Ui;

/// Changes within this pause are read together.
const SETTLE: Duration = Duration::from_millis(300);

pub struct Watch {
    pub followed: Followed,
    settling: bool,
    source: RegistrationToken,
}

/// `None` when the user has none left: the window then does not follow.
/// Those of a second half leave the settings to the first.
fn new(handle: &LoopHandle<'static, Ui>, id: u32, first: bool) -> Option<Watch> {
    let made = || -> Result<Watch, String> {
        let settings = first.then(niwoe_config::config_directory);
        let followed = Followed::new(settings.as_deref());
        let followed = followed.map_err(|e| e.to_string())?;
        let fd = followed.events().map_err(|e| e.to_string())?;
        let source = Generic::new(fd, Interest::READ, Mode::Level);
        let inserted = handle.insert_source(source, move |_, fd, ui| {
            inotify::each(fd.as_fd(), |event| ui.changed(id, event));
            Ok(PostAction::Continue)
        });
        let source = inserted.map_err(|e| e.to_string())?;
        Ok(Watch {
            followed,
            settling: false,
            source,
        })
    };
    made().inspect_err(|e| tracing::warn!("inotify: {e}")).ok()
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
    /// One for each half that is there.
    pub(super) fn keep_watches(&mut self) {
        let other = self.app.other.as_ref().map(|o| o.id);
        let there = |id: u32| id == self.app.id || Some(id) == other;
        let handle = &self.handle;
        // The settings are followed as long as the window is there.
        self.watches.retain_mut(|(id, watch)| {
            if there(*id) {
                return true;
            }
            if watch.followed.has_settings() {
                watch.followed.none();
                return true;
            }
            handle.remove(watch.source);
            false
        });
        for id in [Some(self.app.id), other].into_iter().flatten() {
            if self.watches.iter().all(|w| w.0 != id) {
                let first = self.watches.is_empty();
                self.watches.extend(new(handle, id, first).map(|w| (id, w)));
            }
        }
    }

    fn changed(&mut self, id: u32, event: inotify::Event) {
        let Some((_, w)) = self.watches.iter_mut().find(|w| w.0 == id) else {
            return;
        };
        match w.followed.change(event) {
            Some(Change::Settings) => self.restyle(),
            Some(Change::Folder) => self.read_soon(id),
            None => {}
        }
    }

    pub(super) fn read_soon(&mut self, id: u32) {
        let watch = self.watches.iter_mut().find(|w| w.0 == id);
        let Some((_, w)) = watch.filter(|w| !w.1.settling) else {
            return;
        };
        w.settling = self
            .handle
            .insert_source(Timer::from_duration(SETTLE), move |_, _, ui| {
                let mut again = false;
                ui.in_half(id, |ui| {
                    // A slow folder that always changes is still read to
                    // its end each time.
                    again = ui.app.browser.loading;
                    if !again {
                        ui.read_again();
                    }
                });
                if again {
                    return TimeoutAction::ToDuration(SETTLE);
                }
                if let Some((_, w)) = ui.watches.iter_mut().find(|w| w.0 == id) {
                    w.settling = false;
                }
                TimeoutAction::Drop
            })
            .is_ok();
    }
}
