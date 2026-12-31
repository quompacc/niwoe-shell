//! The window side: one window per open dialog, on the main thread.
//!
//! Event-driven: the loop sleeps until the D-Bus side sends a request,
//! Wayland sends an event or the worker answers; a window draws only when something changed.

mod chooser;
mod chooser_side;
mod dialog;
mod host;
mod layout;
mod paint;
mod render;
mod window;
mod wl;

use smithay_client_toolkit::reexports::calloop::channel::{channel, Event};
use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use wayland_client::protocol::wl_buffer::WlBuffer;

use crate::icons::Icons;
use crate::portal::{Answer, Ask, ToUi};
use crate::worker::{Done, Worker};
use dialog::Action;
use niwoe_client::keyboard::Keyboard;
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
    font_loaded: bool,
    worker: Option<Worker>,
    icons: Icons,
}

impl Ui {
    pub fn new(handle: LoopHandle<'static, Ui>) -> Self {
        Self {
            running: true,
            handle,
            wl: None,
            windows: Vec::new(),
            next_id: 1,
            pointer: Pointer::default(),
            keyboard_window: None,
            keyboard: Keyboard::default(),
            font_loaded: false,
            worker: None,
            icons: Icons::default(),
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
        // Mode and language may have changed since the last dialog.
        let config = niwoe_config::NiwoeConfig::load();
        config.apply();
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
        let mut window = Window::open(ask, id, wl, (style, text_percent), &wl.qh, host.as_ref());
        window.app_id = app;
        wl.flush();
        self.ask_setup(&window);
        self.ask_apps(&window);
        self.windows.push(window);
    }

    fn ensure_wayland(&mut self) -> Result<(), String> {
        if self.wl.is_some() {
            return Ok(());
        }
        let (wl, mut queue) = Wl::connect()?;
        let conn = wl.conn.clone();
        self.wl = Some(wl);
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
        self.worker = Some(Worker::spawn(tx).map_err(|e| format!("worker: {e}"))?);
        Ok(())
    }

    fn draw_dirty(&mut self) {
        let Some(wl) = self.wl.as_ref() else { return };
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
            Action::Move => {
                let seat = self.wl.as_ref().and_then(|wl| wl.seat.clone());
                if let (Some(seat), Some(serial)) = (seat, serial) {
                    self.with_window(Some(id), |w, _, _| w.toplevel._move(&seat, serial));
                }
            }
            Action::Install(_) | Action::Store(_) => self.chooser_action(id, action),
            Action::Answer(answer) => {
                if answer == Answer::Cancelled {
                    tracing::info!(id, "cancelled by the user");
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
        window.answer(answer);
        window.destroy();
        if self.pointer.window == Some(id) {
            self.pointer.window = None;
        }
        if self.keyboard_window == Some(id) {
            self.keyboard_window = None;
            self.keyboard.stop_repeat(&self.handle, None);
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
        let mut action = Action::None;
        self.with_window(Some(id), |w, _, _| {
            action = if !w.accepts_input() {
                Action::None
            } else if pressed {
                w.dialog.press(x, y, time)
            } else {
                w.dialog.release(x, y)
            };
        });
        self.apply(id, action, Some(serial));
    }

    fn pointer_wheel(&mut self, dy: f64) {
        let Some(id) = self.pointer.window else {
            return;
        };
        let (x, y) = (self.pointer.x, self.pointer.y);
        let mut redraw = false;
        self.with_window(Some(id), |w, _, _| {
            redraw = w.dialog.chooser.wheel(dy);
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
        let Some((k, _)) = self.keyboard.press(key) else {
            return;
        };
        if niwoe_scene::keys::repeats(k) {
            self.keyboard
                .start_repeat(&self.handle, key, Ui::repeat_key);
        } else {
            self.keyboard.stop_repeat(&self.handle, None);
        }
        self.dispatch_key(id, k);
    }

    fn key_released(&mut self, key: u32) {
        self.keyboard.stop_repeat(&self.handle, Some(key));
    }

    fn repeat_key(&mut self, key: u32) {
        let Some(id) = self.keyboard_window else {
            self.keyboard.stop_repeat(&self.handle, None);
            return;
        };
        let (k, _) = self.keyboard.translate(key);
        self.dispatch_key(id, k);
    }

    fn dispatch_key(&mut self, id: u32, key: dialog::Key) {
        let mut action = Action::None;
        self.with_window(Some(id), |w, _, _| {
            if w.accepts_input() {
                action = w.dialog.chooser.key(key);
            }
        });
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
