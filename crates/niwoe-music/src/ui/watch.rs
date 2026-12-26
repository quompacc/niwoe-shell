//! Following changes with inotify: the music folders on this computer (a
//! share reports only what this computer does), and NIWOE's settings, so
//! light and dark change while the window is open.

use std::collections::{HashMap, HashSet};
use std::os::fd::AsFd;
use std::path::{Path, PathBuf};
use std::time::Duration;

use niwoe_sys::inotify::{self, Inotify};
use smithay_client_toolkit::reexports::calloop::generic::Generic;
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{Interest, LoopHandle, Mode, PostAction};

use super::Ui;
use crate::library::Library;

/// Changes within this pause are read together.
const SETTLE: Duration = Duration::from_secs(2);
const MASK: u32 = libc::IN_CREATE | libc::IN_DELETE | libc::IN_MOVED_FROM | inotify::WRITTEN;

pub struct Watch {
    inotify: Inotify,
    settings: Option<i32>,
    folders: HashMap<PathBuf, i32>,
    settling: bool,
}

impl Watch {
    pub fn new(handle: &LoopHandle<'static, Ui>) -> Option<Watch> {
        let made = || -> Result<Watch, String> {
            let inotify = Inotify::new().map_err(|e| e.to_string())?;
            let fd = inotify.events().map_err(|e| e.to_string())?;
            let source = Generic::new(fd, Interest::READ, Mode::Level);
            let inserted = handle.insert_source(source, |_, fd, ui| {
                inotify::each(fd.as_fd(), |event| ui.changed(event));
                Ok(PostAction::Continue)
            });
            inserted.map_err(|e| e.to_string())?;
            let settings = inotify.add(&niwoe_config::config_directory(), inotify::WRITTEN);
            Ok(Watch {
                inotify,
                settings,
                folders: HashMap::new(),
                settling: false,
            })
        };
        made().inspect_err(|e| tracing::warn!("inotify: {e}")).ok()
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
                self.inotify.remove(watch);
            }
        }
        let mut new = false;
        for dir in want {
            if self.folders.contains_key(dir) {
                continue;
            }
            if let Some(watch) = self.inotify.add(dir, MASK) {
                self.folders.insert(dir.to_owned(), watch);
                new = true;
            }
        }
        new
    }
}

impl Ui {
    fn changed(&mut self, event: inotify::Event) {
        let Some(w) = self.watch.as_mut() else { return };
        if Some(event.watch) == w.settings {
            if event.config {
                self.restyle();
            }
            return;
        }
        if w.folders.values().any(|&f| f == event.watch) {
            if event.gone {
                // One that comes to its place is followed anew.
                w.folders.retain(|_, f| *f != event.watch);
            }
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
