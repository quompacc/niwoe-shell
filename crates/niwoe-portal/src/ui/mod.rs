//! The window side: one window per open dialog, on the main thread.
//!
//! Event-driven: the loop sleeps until the D-Bus side sends a request or
//! Wayland sends an event; a window draws only when something changed.

mod render;
mod window;
mod wl;

use smithay_client_toolkit::reexports::calloop::LoopHandle;
use smithay_client_toolkit::reexports::calloop_wayland_source::WaylandSource;
use wayland_client::protocol::wl_buffer::WlBuffer;

use crate::portal::{Answer, Ask, ToUi};
use render::Target;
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
    font_loaded: bool,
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
            font_loaded: false,
        }
    }

    pub fn handle(&mut self, message: ToUi) {
        match message {
            ToUi::Ask(ask) => self.open(*ask),
            ToUi::Close(handle) => {
                if let Some(i) = self.windows.iter().position(|w| w.handle == handle) {
                    let id = self.windows[i].id;
                    tracing::info!(id, "withdrawn by the app");
                    self.cancel(id);
                }
            }
            ToUi::UpdateChoices { handle, choices } => {
                // The placeholder shows no programs yet (plan, step 8).
                tracing::info!(%handle, ?choices, "choices updated");
            }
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
        if let Err(e) = self.ensure_wayland() {
            tracing::error!("no window possible: {e}");
            let _ = ask.reply.send(Answer::Failed);
            return;
        }
        // The mode may have changed since the last dialog.
        let theme = niwoe_config::NiwoeConfig::load().general.theme;
        let (style, font) = niwoe_scene::Style::load_with_font(&theme);
        if !self.font_loaded {
            self.font_loaded = niwoe_scene::fonts::load(&font);
            if !self.font_loaded {
                tracing::warn!(%font, "UI font not found; using the built-in face");
            }
        }
        let Some(wl) = self.wl.as_ref() else { return };
        let id = self.next_id;
        self.next_id = self.next_id.wrapping_add(1).max(1);
        let window = Window::open(ask, id, wl, style, &wl.qh);
        wl.flush();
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

    /// Run `f` on window `id` with the connection.
    fn with_window(&mut self, id: Option<u32>, f: impl FnOnce(&mut Window, &Wl)) {
        let (Some(id), Some(wl)) = (id, self.wl.as_ref()) else {
            return;
        };
        if let Some(window) = self.windows.iter_mut().find(|w| w.id == id) {
            f(window, wl);
        }
    }

    /// Close window `id` and answer its call "cancelled".
    fn cancel(&mut self, id: u32) {
        let Some(i) = self.windows.iter().position(|w| w.id == id) else {
            return;
        };
        let mut window = self.windows.swap_remove(i);
        window.answer(Answer::Cancelled);
        window.destroy();
        if self.pointer.window == Some(id) {
            self.pointer.window = None;
        }
        if self.keyboard_window == Some(id) {
            self.keyboard_window = None;
        }
        if let Some(wl) = self.wl.as_ref() {
            wl.flush();
        }
    }

    fn pointer_moved(&mut self, x: f64, y: f64) {
        self.pointer.x = x;
        self.pointer.y = y;
        self.with_window(self.pointer.window, |w, wl| {
            let target = w.hit(x, y);
            w.set_hover(target, wl, &wl.qh);
        });
    }

    fn pointer_button(&mut self, serial: u32, pressed: bool) {
        let Some(id) = self.pointer.window else {
            return;
        };
        let (x, y) = (self.pointer.x, self.pointer.y);
        let mut activated = false;
        self.with_window(Some(id), |w, wl| {
            let target = w.hit(x, y);
            if pressed {
                match target {
                    Target::TitleBar => {
                        if let Some(seat) = wl.seat.as_ref() {
                            w.toplevel._move(seat, serial);
                        }
                    }
                    Target::Close | Target::Cancel => w.set_pressed(target, wl, &wl.qh),
                    Target::None => {}
                }
            } else {
                activated = w.pressed != Target::None && w.pressed == target;
                w.set_pressed(Target::None, wl, &wl.qh);
            }
        });
        if activated {
            tracing::info!(id, "cancelled by the user");
            self.cancel(id);
        }
    }

    fn buffer_released(&mut self, buffer: &WlBuffer) {
        let Some(wl) = self.wl.as_ref() else { return };
        // A buffer of a window that is gone was destroyed with it.
        let _ = self
            .windows
            .iter_mut()
            .any(|w| w.released(buffer, wl, &wl.qh));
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
