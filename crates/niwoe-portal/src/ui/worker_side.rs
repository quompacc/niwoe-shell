//! The window side's answers from the worker and the folder watch: the
//! jobs a listing needs, the results coming back, changed folders.

use super::watch;
use super::window::Window;
use super::Ui;
use crate::files::browser::View;
use crate::files::worker::{self, Done, Job};

impl Ui {
    pub(super) fn list(&self, window: &Window, generation: u64) {
        let b = &window.dialog.browser;
        let Some(worker) = self.worker.as_ref() else {
            return;
        };
        let (latest, filters) = (b.latest.clone(), b.filters.clone());
        let home = window.dialog.home.clone();
        worker.send(match &b.view {
            View::Folder => Job::List {
                window: window.id,
                generation,
                latest,
                dir: b.dir.clone(),
                filters,
            },
            View::Search { text, root } => Job::Search {
                window: window.id,
                generation,
                latest,
                root: root.clone(),
                text: text.clone(),
                hidden: b.show_hidden,
                filters,
                home,
            },
            View::Trash => Job::Trash {
                window: window.id,
                generation,
                latest,
                home,
            },
            View::Recent => Job::Recent {
                window: window.id,
                generation,
                latest,
                filters,
                home,
            },
        });
    }

    pub(super) fn worker_done(&mut self, done: Done) {
        match done {
            Done::Listed {
                window,
                generation,
                entries,
                last,
                error,
                seen,
            } => {
                let (Some(w), Some(worker)) = (
                    self.windows.iter_mut().find(|w| w.id == window),
                    self.worker.as_ref(),
                ) else {
                    return;
                };
                let mimes: Vec<_> = entries.iter().map(|e| e.mime.clone()).collect();
                if !w.dialog.browser.receive(generation, entries, last, error) {
                    return;
                }
                let d = niwoe_tokens::FileDialog::DEFAULT;
                let scale = w.dialog.scale;
                self.icons
                    .want(worker, mimes.iter(), scale.len(d.list_icon));
                self.icons
                    .want(worker, mimes.iter(), scale.len(d.grid_icon));
                w.dialog.relayout();
                w.dialog.reveal_focus();
                if last {
                    if let Some(watch) = self.watch.as_mut() {
                        let dir = &w.dialog.browser.dir;
                        let new = seen.is_some() && watch.set(window, dir);
                        // Something came while it was read.
                        if new && worker::stamp(dir) != seen {
                            self.changed.push(window);
                            watch.settling |= watch::settle_later(&self.handle);
                        }
                    }
                }
                w.dirty = true;
            }
            Done::Counted {
                window,
                generation,
                counts,
            } => {
                let Some(w) = self.windows.iter_mut().find(|w| w.id == window) else {
                    return;
                };
                if w.dialog.browser.counted(generation, counts) {
                    w.dialog.relayout();
                    w.dirty = true;
                }
            }
            Done::Icon { mime, size, image } => {
                let found = image.is_some();
                self.icons.arrived(mime, size, image);
                if found {
                    for w in &mut self.windows {
                        w.dirty = true;
                    }
                }
            }
            Done::Setup {
                window,
                places,
                app,
            } => {
                let Some(w) = self.windows.iter_mut().find(|w| w.id == window) else {
                    return;
                };
                w.dialog.places = places;
                w.dialog.app = app;
                w.dialog.relayout();
                w.dirty = true;
            }
            Done::Apps { window, choices } => self.apps_done(window, *choices),
            Done::Install { window, step } => self.install_step(window, step),
            Done::Places { places } => {
                for w in &mut self.windows {
                    w.dialog.places = places.clone();
                    w.dialog.relayout();
                    w.dirty = true;
                }
            }
            Done::Preview {
                window,
                key,
                px,
                preview,
            } => {
                let Some(w) = self.windows.iter_mut().find(|w| w.id == window) else {
                    return;
                };
                w.dialog.previews.arrived(key, px, preview);
                w.dialog.refresh_texts();
                w.dirty = true;
            }
        }
        self.draw_dirty();
    }

    /// inotify: watch `wd` saw a change.
    pub(super) fn folder_changed(&mut self, wd: i32) {
        let Some(watch) = self.watch.as_mut() else {
            return;
        };
        for id in watch.windows(wd) {
            if !self.changed.contains(&id) {
                self.changed.push(id);
            }
        }
        if !self.changed.is_empty() && !watch.settling {
            watch.settling = watch::settle_later(&self.handle);
        }
    }

    pub(super) fn reload_changed(&mut self) {
        if let Some(watch) = self.watch.as_mut() {
            watch.settling = false;
        }
        for id in std::mem::take(&mut self.changed) {
            if let Some(i) = self.windows.iter().position(|w| w.id == id) {
                let generation = self.windows[i].dialog.browser.reload();
                self.list(&self.windows[i], generation);
            }
        }
    }
}
