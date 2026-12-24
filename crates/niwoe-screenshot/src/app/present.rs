//! The surfaces: one overlay per screen showing its frozen picture,
//! drawn in physical pixels (viewporter scales them to the logical size),
//! drawn again only after a change and never faster than the screen.

use std::fmt::Write as _;

use wayland_client::QueueHandle;
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};

use super::App;
use niwoe_screenshot::bar;
use niwoe_screenshot::picture::{self, Scene};
use niwoe_screenshot::session::{Session, Windows};

impl App {
    /// An overlay surface on every screen that has a frozen picture.
    pub fn show_surfaces(&mut self, qh: &QueueHandle<App>) {
        let (Some(compositor), Some(layer_shell)) = (&self.compositor, &self.layer_shell) else {
            return;
        };
        for screen in &mut self.screens {
            if screen.frozen.is_none() {
                continue;
            }
            let surface = compositor.create_surface(qh, ());
            let layer = layer_shell.get_layer_surface(
                &surface,
                Some(&screen.output),
                zwlr_layer_shell_v1::Layer::Overlay,
                "niwoe-screenshot".to_string(),
                qh,
                screen.name,
            );
            use zwlr_layer_surface_v1::{Anchor, KeyboardInteractivity};
            layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
            layer.set_exclusive_zone(-1);
            layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
            layer.set_size(0, 0);
            screen.viewport = self
                .viewporter
                .as_ref()
                .map(|v| v.get_viewport(&surface, qh, ()));
            surface.commit();
            screen.surface = Some(surface);
            screen.layer = Some(layer);
        }
    }

    /// Take every surface away.
    pub fn close_surfaces(&mut self) {
        for screen in &mut self.screens {
            screen.hide();
        }
        self.finished = true;
    }

    /// The screen at `index` gets the bar and a fresh session with the
    /// current settings.
    pub fn activate(&mut self, index: usize) {
        let Some(screen) = self.screens.get(index) else {
            return;
        };
        if screen.frozen.is_none() {
            return;
        }
        let windows = self.placed_windows(index);
        let (list, focused) = niwoe_screenshot::windows::on_screen(
            &windows,
            &self.niri.workspaces,
            &screen.connector,
            screen.bounds(),
        );
        tracing::info!(
            niri = self.niri.windows.len(),
            offered = list.len(),
            ring = ?self.niri.ring,
            gap = self.niri.gap,
            output = %screen.connector,
            "windows on the screen"
        );
        let windows = Windows::new(list, focused);
        let old = self.session.take();
        let start = old.as_ref().map_or(self.start, |s| s.target);
        let mut session = Session::new(start, screen.logical.w, screen.logical.h, windows);
        session.video_available = self.video_available;
        if let Some(old) = old {
            session.set_kind(old.kind);
            session.set_target(old.target);
            session.pointer = old.pointer;
            session.audio = old.audio;
        }
        session.pointer &= screen.frozen.as_ref().is_some_and(|f| f.has_pointer());
        self.screen_label.clear();
        let _ = write!(
            self.screen_label,
            "{} {} · {} × {}",
            niwoe_i18n::t!("Screen"),
            screen.connector,
            screen.logical.w,
            screen.logical.h
        );
        let previous = self.active;
        self.active = index;
        self.session = Some(session);
        self.relayout();
        for i in [previous, index] {
            if let Some(s) = self.screens.get_mut(i) {
                s.needs_render = true;
            }
        }
    }

    /// Whether a window is open on the workspace that screen `index` shows.
    pub fn has_windows(&self, index: usize) -> bool {
        self.screens.get(index).is_some_and(|screen| {
            self.niri.workspaces.iter().any(|ws| {
                ws.is_active
                    && ws.output.as_deref() == Some(screen.connector.as_str())
                    && self
                        .niri
                        .windows
                        .iter()
                        .any(|w| w.workspace_id == Some(ws.id))
            })
        })
    }

    /// niri's windows, the tiled ones of screen `index` placed with the
    /// help of its frozen picture (`tiled`).
    fn placed_windows(&self, index: usize) -> Vec<niwoe_niri::Window> {
        let mut windows = self.niri.windows.clone();
        let (Some(screen), Some(ring)) = (self.screens.get(index), self.niri.ring) else {
            return windows;
        };
        let Some(frozen) = screen.frozen.as_ref() else {
            return windows;
        };
        let picture = frozen.picture(false);
        let scale = screen.scale.max(1.0);
        let near = |a: u8, b: u8| a.abs_diff(b) <= niwoe_screenshot::tiled::RING_TOLERANCE;
        niwoe_screenshot::tiled::place(
            &mut windows,
            &self.niri.workspaces,
            &screen.connector,
            screen.bounds(),
            self.niri.gap,
            |x, y| {
                let (px, py) = ((f64::from(x) * scale) as i64, (f64::from(y) * scale) as i64);
                if px < 0 || py < 0 {
                    return false;
                }
                picture.pixel(px as u32, py as u32).is_some_and(|p| {
                    near(p.red(), ring[0]) && near(p.green(), ring[1]) && near(p.blue(), ring[2])
                })
            },
        );
        windows
    }

    /// Lay the bar out again for the session.
    pub fn relayout(&mut self) {
        let (Some(session), Some(screen)) = (&self.session, self.screens.get(self.active)) else {
            return;
        };
        let measure = |t: &str, s: f32| niwoe_ui::measure_text(t, s).0;
        self.bar = Some(bar::layout(
            session,
            screen.logical.w,
            screen.logical.h,
            &measure,
        ));
        self.hover = None;
    }

    /// Draw every screen that waits for it and whose last frame is shown.
    pub fn render_dirty(&mut self, qh: &QueueHandle<App>) {
        for i in 0..self.screens.len() {
            let s = &self.screens[i];
            if s.needs_render && s.configured && !s.frame_pending && s.surface.is_some() {
                self.render(i, qh);
            }
        }
    }

    /// Memory for the picture of screen `index`, unless it has some. False
    /// (and the tool closes) when there is none.
    pub fn make_buffer(&mut self, index: usize, qh: &QueueHandle<App>) -> bool {
        let screen = &mut self.screens[index];
        let (Some(shm), Some(frozen)) = (self.shm.as_ref(), screen.frozen.as_ref()) else {
            return false;
        };
        let (w, h) = (frozen.width, frozen.height);
        let size = w as usize * h as usize * 4;
        if screen.shm.as_ref().map(niwoe_sys::shm::Mapping::len) == Some(size) {
            return true;
        }
        match niwoe_sys::shm::create_buffer(shm, c"niwoe-screenshot", w, h, qh) {
            Ok((mapping, buffer)) => {
                screen.shm = Some(mapping);
                screen.buffer = Some(buffer);
                true
            }
            Err(error) => {
                self.fatal = Some(niwoe_i18n::t!("No shared memory: {error}", error = error));
                self.close_surfaces();
                false
            }
        }
    }

    fn render(&mut self, index: usize, qh: &QueueHandle<App>) {
        if self.magnifier.is_some() {
            return self.render_magnified(index, qh);
        }
        let active = index == self.active;
        if !self.make_buffer(index, qh) {
            return;
        }
        let screen = &mut self.screens[index];
        let Some(frozen) = screen.frozen.as_ref() else {
            return;
        };
        let (w, h) = (frozen.width, frozen.height);
        if screen.picture.as_ref().map(|p| (p.width(), p.height())) != Some((w, h)) {
            screen.picture = tiny_skia::Pixmap::new(w, h);
        }
        let (Some(session), Some(picture)) = (self.session.as_ref(), screen.picture.as_mut())
        else {
            return;
        };
        let scene = Scene {
            session,
            bar: if active { self.bar.as_ref() } else { None },
            scale: screen.scale as f32,
            ink: &self.ink,
            cover: screen.cover,
            screen_label: &self.screen_label,
            hover: self.hover,
        };
        picture::render(picture, frozen, &scene, &mut self.scratch);
        let (Some(dst), Some(buffer), Some(surface)) = (
            screen
                .shm
                .as_mut()
                .map(niwoe_sys::shm::Mapping::as_mut_slice),
            screen.buffer.as_ref(),
            screen.surface.as_ref(),
        ) else {
            return;
        };
        to_bgra(dst, picture);
        match &screen.viewport {
            Some(viewport) => viewport.set_destination(screen.logical.w, screen.logical.h),
            // Without viewporter only whole scales come out right.
            None => surface.set_buffer_scale(screen.scale.round().max(1.0) as i32),
        }
        surface.attach(Some(buffer), 0, 0);
        surface.damage_buffer(0, 0, w as i32, h as i32);
        surface.frame(qh, screen.name);
        surface.commit();
        screen.frame_pending = true;
        screen.needs_render = false;
    }
}

/// RGBA → BGRA (wl_shm ARGB8888 is BGRA in memory); opaque.
pub fn to_bgra(dst: &mut [u8], picture: &tiny_skia::Pixmap) {
    for (out, px) in dst
        .as_chunks_mut::<4>()
        .0
        .iter_mut()
        .zip(picture.data().as_chunks::<4>().0)
    {
        *out = [px[2], px[1], px[0], px[3]];
    }
}
