//! Watching the open folders with inotify while a dialog is open: one
//! watch per window's folder. A change marks the window; a short pause
//! later its folder is read again (many changes at once, one reading).

use std::os::fd::AsFd;
use std::path::Path;
use std::time::Duration;

use niwoe_sys::inotify::{self, Inotify};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode, PostAction};

use super::Ui;

/// Changes within this pause are read together.
const SETTLE: Duration = Duration::from_millis(300);

pub struct Watch {
    inotify: Inotify,
    /// (watch descriptor, window): several windows may share one.
    watches: Vec<(i32, u32)>,
    pub settling: bool,
}

impl Watch {
    /// An inotify instance in the event loop; `None` when the user has
    /// none left (the dialog then does not follow changes).
    pub fn new(handle: &LoopHandle<'static, Ui>) -> Option<Watch> {
        let made = || -> Result<Watch, String> {
            let inotify = Inotify::new().map_err(|e| e.to_string())?;
            let fd = inotify.events().map_err(|e| e.to_string())?;
            let source = Generic::new(fd, Interest::READ, Mode::Level);
            let inserted = handle.insert_source(source, |_, fd, ui| {
                inotify::each(fd.as_fd(), |event| ui.folder_changed(event.watch));
                Ok(PostAction::Continue)
            });
            inserted.map_err(|e| e.to_string())?;
            Ok(Watch {
                inotify,
                watches: Vec::new(),
                settling: false,
            })
        };
        made().inspect_err(|e| tracing::warn!("inotify: {e}")).ok()
    }

    /// Window `window` now shows `dir`. Whether it did not before.
    pub fn set(&mut self, window: u32, dir: &Path) -> bool {
        let before = self.watches.iter().find(|w| w.1 == window).map(|w| w.0);
        let now = self.inotify.add(dir, inotify::FOLDER);
        if now == before {
            return false;
        }
        self.remove(window);
        self.watches.extend(now.map(|watch| (watch, window)));
        now.is_some()
    }

    pub fn remove(&mut self, window: u32) {
        let Some(i) = self.watches.iter().position(|&(_, w)| w == window) else {
            return;
        };
        let (wd, _) = self.watches.swap_remove(i);
        if !self.watches.iter().any(|&(other, _)| other == wd) {
            self.inotify.remove(wd);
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
            // A slow folder that always changes is still read to its end.
            let changed = &ui.changed;
            let mut open = ui.windows.iter().filter(|w| changed.contains(&w.id));
            if open.any(|w| w.dialog.browser.loading) {
                return TimeoutAction::ToDuration(SETTLE);
            }
            ui.reload_changed();
            TimeoutAction::Drop
        })
        .is_ok()
}
