//! Following changes: the open folder and NIWOE's settings with inotify,
//! and the mount table, so sticks and shares come and go at the left.

use std::os::fd::{AsFd, AsRawFd};
use std::time::Duration;

use niwoe_sys::inotify::{self, Change, Followed};
use smithay_client_toolkit::reexports::calloop::channel::Sender;
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode, PostAction};

use super::Ui;

/// Changes within this pause are read together.
const SETTLE: Duration = Duration::from_millis(300);

pub struct Watch {
    pub followed: Followed,
    settling: bool,
}

/// `None` when the user has none left: the window then does not follow.
pub fn new(handle: &LoopHandle<'static, Ui>) -> Option<Watch> {
    let made = || -> Result<Watch, String> {
        let followed = Followed::new(&niwoe_config::config_directory());
        let followed = followed.map_err(|e| e.to_string())?;
        let fd = followed.events().map_err(|e| e.to_string())?;
        let source = Generic::new(fd, Interest::READ, Mode::Level);
        let inserted = handle.insert_source(source, |_, fd, ui| {
            inotify::each(fd.as_fd(), |event| ui.changed(event));
            Ok(PostAction::Continue)
        });
        inserted.map_err(|e| e.to_string())?;
        Ok(Watch {
            followed,
            settling: false,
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
    fn changed(&mut self, event: inotify::Event) {
        let Some(w) = self.watch.as_mut() else { return };
        match w.followed.change(event) {
            Some(Change::Settings) => self.restyle(),
            Some(Change::Folder) => self.read_soon(),
            None => {}
        }
    }

    pub(super) fn read_soon(&mut self) {
        let Some(w) = self.watch.as_mut().filter(|w| !w.settling) else {
            return;
        };
        w.settling = self
            .handle
            .insert_source(Timer::from_duration(SETTLE), |_, _, ui| {
                // A slow folder that always changes is still read to its
                // end each time.
                if ui.app.browser.loading {
                    return TimeoutAction::ToDuration(SETTLE);
                }
                if let Some(w) = ui.watch.as_mut() {
                    w.settling = false;
                }
                ui.read_again();
                TimeoutAction::Drop
            })
            .is_ok();
    }
}
