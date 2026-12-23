//! The window side: one window per open dialog, on the main thread.
//!
//! Event-driven: the loop sleeps until the D-Bus side sends a request,
//! Wayland sends an event, the file worker answers or a watched folder
//! changes; a window draws only when something changed.

mod arrange;
mod chooser;
mod chooser_side;
mod clip;
mod confirm;
mod content;
mod crumbs;
mod dialog;
mod dialog_chooser;
mod dialog_keys;
mod field;
mod hold;
mod host;
mod icons;
mod keyboard;
mod layout;
mod paint;
mod previews;
mod render;
mod render_chooser;
mod render_files;
mod render_preview;
mod render_save;
mod render_search;
mod save;
mod search;
mod sidebar;
mod texts;
mod watch;
mod window;
mod wl;
mod worker_side;

use std::path::PathBuf;
use std::sync::Arc;

use smithay_client_toolkit::reexports::calloop::channel::{channel, Event};
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use wayland_client::protocol::wl_buffer::WlBuffer;

use crate::activity::Activity;
use crate::files::previewer::{Previewer, Request};
use crate::files::worker::{Done, Job, Worker};
use crate::files::{recent, uri};
use crate::portal::{Answer, Ask, ToUi};
use dialog::Action;
use icons::Icons;
use keyboard::Keyboard;
use watch::Watch;
use window::Window;
use wl::Wl;

#[derive(Default)]
struct Pointer {
    window: Option<u32>,
    x: f64,
    y: f64,
}

pub struct Ui {
    pub running: bool,
    handle: LoopHandle<'static, Ui>,
    wl: Option<Wl>,
    windows: Vec<Window>,
    next_id: u32,
    pointer: Pointer,
    keyboard_window: Option<u32>,
    keyboard: Keyboard,
    clipboard: clip::Clipboard,
    font_loaded: bool,
    worker: Option<Worker>,
    previewer: Option<Previewer>,
    icons: Icons,
    watch: Option<Watch>,
    /// Windows whose folder changed, read again after a pause.
    changed: Vec<u32>,
}

impl Ui {
    pub fn new(handle: LoopHandle<'static, Ui>, activity: Arc<Activity>) -> Self {
        Self {
            running: true,
            handle,
            wl: None,
            windows: Vec::new(),
            next_id: 1,
            pointer: Pointer::default(),
            keyboard_window: None,
            keyboard: Keyboard::default(),
            clipboard: clip::Clipboard::new(activity),
            font_loaded: false,
            worker: None,
            previewer: None,
            icons: Icons::default(),
            watch: None,
            changed: Vec::new(),
        }
    }

    pub fn handle(&mut self, message: ToUi) {
        match message {
            ToUi::Ask(ask) => self.open(*ask),
            ToUi::Close(handle) => {
                if let Some(i) = self.windows.iter().position(|w| w.handle == handle) {
                    let id = self.windows[i].id;
                    tracing::info!(id, "withdrawn by the app");
                    self.finish(id, Answer::Cancelled);
                }
            }
            ToUi::UpdateChoices { handle, choices } => self.update_choices(&handle, choices),
            ToUi::Quit => {
                for window in self.windows.drain(..) {
                    window.destroy();
                }
                if let Some(wl) = self.wl.as_ref() {
                    wl.flush();
                }
                self.running = false;
            }
        }
    }

    fn open(&mut self, ask: Ask) {
        if let Err(e) = self.ensure_wayland().and_then(|_| self.ensure_worker()) {
            tracing::error!("no window possible: {e}");
            let _ = ask.reply.send(Answer::Failed);
            return;
        }
        if self.watch.is_none() {
            self.watch = Watch::new(&self.handle);
        }
        // Mode and language may have changed since the last dialog.
        let config = niwoe_config::NiwoeConfig::load();
        config.apply_language();
        let mut manager = niwoe_config::ThemeManager::new().for_access(config.general.access);
        let name = config.general.theme;
        let name = if name.trim().is_empty() {
            "dark"
        } else {
            name.trim()
        };
        if let Err(e) = manager.set_theme(name) {
            tracing::warn!(theme = name, error = %e, "theme load failed; using default");
        }
        let theme = &manager.current().config;
        let style = niwoe_scene::Style::from_theme(theme);
        let text_percent = theme.fonts.text_percent;
        self.icons.set_theme(&theme.icons.theme);
        if !self.font_loaded {
            self.font_loaded = niwoe_scene::fonts::load(&theme.fonts.ui);
            if !self.font_loaded {
                tracing::warn!(font = %theme.fonts.ui, "UI font not found; using the built-in face");
            }
        }
        let Some(wl) = self.wl.as_ref() else { return };
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let home = std::env::var_os("HOME")
            .map(PathBuf::from)
            .unwrap_or_else(|| "/".into());
        let host = host::find(&ask.app_id);
        // Without a parent window the caller may have no window at all;
        // the focused one would then name the wrong program.
        let has_parent = !matches!(ask.parent, crate::portal::Parent::None);
        let app = if ask.app_id.is_empty() && has_parent {
            host.as_ref()
                .and_then(|h| h.app_id.clone())
                .unwrap_or_default()
        } else {
            ask.app_id.clone()
        };
        let start = recent::file()
            .filter(|_| !app.is_empty())
            .and_then(|f| recent::load(&f, &app));
        let mut window = Window::open(
            ask,
            id,
            wl,
            (style, text_percent),
            &wl.qh,
            home,
            host.as_ref(),
            start,
        );
        window.app_id = app;
        wl.flush();
        self.ask_setup(&window);
        if window.dialog.chooser.is_some() {
            self.ask_apps(&window);
        } else {
            let generation = window.dialog.browser.start();
            self.list(&window, generation);
        }
        self.windows.push(window);
    }

    fn ensure_wayland(&mut self) -> Result<(), String> {
        if self.wl.is_some() {
            return Ok(());
        }
        let (wl, mut queue) = Wl::connect()?;
        let conn = wl.conn.clone();
        self.wl = Some(wl);
        self.listen_clipboard();
        // Seat capabilities and the blur capability arrive now.
        if let Err(e) = queue.roundtrip(self) {
            self.wl = None;
            return Err(format!("roundtrip: {e}"));
        }
        if let Err(e) = WaylandSource::new(conn, queue).insert(self.handle.clone()) {
            self.wl = None;
            return Err(format!("event source: {e}"));
        }
        Ok(())
    }

    fn ensure_worker(&mut self) -> Result<(), String> {
        if self.worker.is_some() {
            return Ok(());
        }
        let (tx, rx) = channel::<Done>();
        self.handle
            .insert_source(rx, |event, _, ui| {
                if let Event::Msg(done) = event {
                    ui.worker_done(done);
                }
            })
            .map_err(|e| format!("worker channel: {e}"))?;
        let previewer = Previewer::spawn(tx.clone()).map_err(|e| format!("previews: {e}"))?;
        self.previewer = Some(previewer);
        self.worker = Some(Worker::spawn(tx).map_err(|e| format!("worker: {e}"))?);
        Ok(())
    }

    /// Ask the worker for window's folder in listing `generation`.
    fn draw_dirty(&mut self) {
        let Some(wl) = self.wl.as_ref() else { return };
        for w in self.windows.iter_mut().filter(|w| w.dirty) {
            let Some(previewer) = self.previewer.as_ref() else {
                break;
            };
            let b = &w.dialog.browser;
            let (generation, latest) = (b.generation, b.latest.clone());
            for want in w.dialog.wanted() {
                previewer.send(Request {
                    window: w.id,
                    generation,
                    latest: latest.clone(),
                    key: want.key,
                    path: want.path,
                    mime: want.mime,
                    mtime: want.mtime,
                    size: want.size,
                    px: want.px,
                });
            }
        }
        for w in &mut self.windows {
            w.draw(wl, &wl.qh, &self.icons);
        }
        wl.flush();
    }

    /// Run `f` on window `id` with the connection.
    fn with_window(&mut self, id: Option<u32>, f: impl FnOnce(&mut Window, &Wl, &Icons)) {
        let (Some(id), Some(wl)) = (id, self.wl.as_ref()) else {
            return;
        };
        if let Some(window) = self.windows.iter_mut().find(|w| w.id == id) {
            f(window, wl, &self.icons);
        }
    }

    /// Do what an event in window `id` asks for.
    fn apply(&mut self, id: u32, action: Action, serial: Option<u32>) {
        match action {
            Action::None => {}
            Action::Redraw => {
                self.with_window(Some(id), |w, _, _| w.dirty = true);
                self.draw_dirty();
            }
            Action::List(generation) => {
                if let Some(i) = self.windows.iter().position(|w| w.id == id) {
                    self.list(&self.windows[i], generation);
                    self.windows[i].dirty = true;
                }
                self.draw_dirty();
            }
            Action::Move => {
                let seat = self.wl.as_ref().and_then(|wl| wl.seat.clone());
                if let (Some(seat), Some(serial)) = (seat, serial) {
                    self.with_window(Some(id), |w, _, _| w.toplevel._move(&seat, serial));
                }
            }
            Action::Bookmark(path) => {
                if let Some(worker) = self.worker.as_ref() {
                    worker.send(Job::Bookmark { path });
                }
                self.with_window(Some(id), |w, _, _| w.dirty = true);
                self.draw_dirty();
            }
            Action::Paste => self.ask_clipboard(id),
            Action::Copy(copied, then) => {
                self.copy(copied);
                self.apply(id, *then, serial);
            }
            Action::Install(_) | Action::Store(_) => self.chooser_action(id, action),
            Action::Answer(answer) => {
                match &answer {
                    Answer::Files { uris } => tracing::info!(id, files = uris.len(), "chosen"),
                    _ => tracing::info!(id, "cancelled by the user"),
                }
                self.finish(id, answer);
            }
        }
    }

    /// Close window `id` with `answer` to its call.
    fn finish(&mut self, id: u32, answer: Answer) {
        let Some(i) = self.windows.iter().position(|w| w.id == id) else {
            return;
        };
        let mut window = self.windows.swap_remove(i);
        self.chosen_app(&window, &answer);
        if let (Answer::Files { uris }, Some(worker)) = (&answer, self.worker.as_ref()) {
            // "Zuletzt verwendet", as GTK's own dialog notes it.
            let paths = uris.iter().filter_map(|u| uri::to_path(u)).collect();
            let app = window.app_id.clone();
            worker.send(Job::Used { paths, app });
        }
        if matches!(answer, Answer::Files { .. }) && !window.app_id.is_empty() {
            // The next dialog of this program opens here.
            let dir = &window.dialog.browser.dir;
            if let Some(Err(e)) = recent::file().map(|f| recent::store(&f, &window.app_id, dir)) {
                tracing::warn!("last folder not kept: {e}");
            }
        }
        window.answer(answer);
        window.destroy();
        if let Some(watch) = self.watch.as_mut() {
            watch.remove(id);
        }
        if self.pointer.window == Some(id) {
            self.pointer.window = None;
        }
        if self.keyboard_window == Some(id) {
            self.keyboard_window = None;
            self.keyboard.stop_repeat(&self.handle);
        }
        if let Some(wl) = self.wl.as_ref() {
            wl.flush();
        }
    }

    fn pointer_moved(&mut self, x: f64, y: f64) {
        // From the compositor's pixels to the dialog's own.
        let mut at = (x, y);
        self.with_window(self.pointer.window, |w, _, _| at = w.zoom.point(at));
        let (x, y) = at;
        self.pointer.x = x;
        self.pointer.y = y;
        let mut redraw = false;
        self.with_window(self.pointer.window, |w, _, _| {
            redraw = w.dialog.pointer_moved(x, y)
        });
        if redraw {
            if let Some(id) = self.pointer.window {
                self.apply(id, Action::Redraw, None);
            }
        }
    }

    fn pointer_left(&mut self) {
        if let Some(id) = self.pointer.window.take() {
            let mut redraw = false;
            self.with_window(Some(id), |w, _, _| redraw = w.dialog.pointer_left());
            if redraw {
                self.apply(id, Action::Redraw, None);
            }
        }
    }

    fn pointer_button(&mut self, serial: u32, time: u32, pressed: bool) {
        let Some(id) = self.pointer.window else {
            return;
        };
        let (x, y) = (self.pointer.x, self.pointer.y);
        let mods = self.keyboard.mods();
        let mut action = Action::None;
        self.with_window(Some(id), |w, _, _| {
            action = if !w.accepts_input() {
                Action::None
            } else if pressed {
                w.dialog.press(x, y, time, mods.ctrl, mods.shift)
            } else {
                w.dialog.release(x, y)
            };
        });
        self.apply(id, action, Some(serial));
    }

    fn pointer_context(&mut self) {
        let Some(id) = self.pointer.window else {
            return;
        };
        let (x, y) = (self.pointer.x, self.pointer.y);
        let mut action = Action::None;
        self.with_window(Some(id), |w, _, _| action = w.dialog.context_at(x, y));
        self.apply(id, action, None);
    }

    fn pointer_wheel(&mut self, dy: f64) {
        let Some(id) = self.pointer.window else {
            return;
        };
        let (x, y) = (self.pointer.x, self.pointer.y);
        let mut redraw = false;
        self.with_window(Some(id), |w, _, _| {
            redraw = w.dialog.wheel(dy);
            // What lies under the pointer changed with the scroll.
            redraw |= w.dialog.pointer_moved(x, y);
        });
        if redraw {
            self.apply(id, Action::Redraw, None);
        }
    }

    fn key_pressed(&mut self, key: u32) {
        let Some(id) = self.keyboard_window else {
            return;
        };
        let (k, text) = self.keyboard.translate(key);
        if Keyboard::repeats(k) {
            self.keyboard.start_repeat(&self.handle, key);
        } else {
            self.keyboard.stop_repeat(&self.handle);
        }
        self.dispatch_key(id, k, &text);
    }

    fn key_released(&mut self, key: u32) {
        self.keyboard.stop_repeat_of(&self.handle, Some(key));
    }

    fn repeat_key(&mut self, key: u32) {
        let Some(id) = self.keyboard_window else {
            self.keyboard.stop_repeat(&self.handle);
            return;
        };
        let (k, text) = self.keyboard.translate(key);
        self.dispatch_key(id, k, &text);
    }

    fn dispatch_key(&mut self, id: u32, key: dialog_keys::Key, text: &str) {
        let mods = self.keyboard.mods();
        let mut action = Action::None;
        self.with_window(Some(id), |w, _, _| {
            if w.accepts_input() {
                action = w.dialog.key(key, mods, text);
            }
        });
        if let Action::Answer(Answer::Cancelled) = action {
            tracing::info!(id, "Escape: cancelled");
        }
        self.apply(id, action, None);
    }

    fn buffer_released(&mut self, buffer: &WlBuffer) {
        let Some(wl) = self.wl.as_ref() else { return };
        // A buffer of a window that is gone was destroyed with it.
        let icons = &self.icons;
        let _ = self
            .windows
            .iter_mut()
            .any(|w| w.released(buffer, wl, icons));
    }
}

/// The rectangles of a `w`×`h` shape with corners of radius `r`: the
/// straight middle plus a one-pixel row per corner line (as the shell's
/// glass does it).
fn shape_rects(w: i32, h: i32, r: i32) -> impl Iterator<Item = (i32, i32, i32, i32)> {
    let r = r.clamp(0, w.min(h) / 2);
    let middle = std::iter::once((0, r, w, h - 2 * r));
    let corners = (0..r).flat_map(move |i| {
        let dy = r as f32 - i as f32 - 0.5;
        let inset = r - ((r * r) as f32 - dy * dy).max(0.0).sqrt().round() as i32;
        [
            (inset, i, w - 2 * inset, 1),
            (inset, h - 1 - i, w - 2 * inset, 1),
        ]
    });
    middle.chain(corners).filter(|&(_, _, w, h)| w > 0 && h > 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_rounded_shape_steps_inwards_at_the_corners() {
        let rects: Vec<_> = shape_rects(40, 30, 8).collect();
        assert_eq!(rects[0], (0, 8, 40, 14));
        assert_eq!(rects.len(), 1 + 2 * 8);
        assert!(rects[1].0 > rects[rects.len() - 2].0);
        assert_eq!(shape_rects(10, 8, 0).collect::<Vec<_>>(), [(0, 0, 10, 8)]);
    }
}
