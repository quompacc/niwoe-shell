//! Following changes with inotify: the file's folder, for another program
//! that writes the file, and NIWOE's settings.

use std::os::fd::AsFd;
use std::time::Duration;

use niwoe_sys::inotify::{self, Change, Followed};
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
        let followed = Followed::new(Some(&niwoe_config::config_directory()));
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

impl Ui {
    fn changed(&mut self, event: inotify::Event) {
        let Some(w) = self.watch.as_mut() else { return };
        match w.followed.change(event) {
            Some(Change::Settings) => return self.restyle(),
            Some(Change::Folder) if !w.settling => {}
            _ => return,
        }
        w.settling = self
            .handle
            .insert_source(Timer::from_duration(SETTLE), |_, _, ui| {
                if let Some(w) = ui.watch.as_mut() {
                    w.settling = false;
                }
                // It may have gone and come again as another one.
                ui.follow();
                let action = ui.app.looked();
                ui.apply(action, None);
                TimeoutAction::Drop
            })
            .is_ok();
    }
}
