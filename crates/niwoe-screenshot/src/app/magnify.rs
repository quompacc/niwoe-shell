//! The magnifier (`--magnify`): the frozen picture without anything drawn
//! on it. Each screen's picture goes to the compositor once; after that
//! only the part it shows changes (`wp_viewport`), so following the pointer
//! costs next to nothing.

use wayland_client::QueueHandle;

use super::App;
use niwoe_screenshot::session::Key;

impl App {
    pub fn magnify_key(&mut self, key: Key) {
        let focused = self.active;
        let Some(magnifier) = self.magnifier.as_mut() else {
            return;
        };
        match key {
            Key::Escape | Key::Enter => return self.cancel(),
            Key::Char('+' | '=') => magnifier.resize(true),
            Key::Char('-') => magnifier.resize(false),
            Key::Arrow { dx, dy, .. } => magnifier.step(focused, dx, dy),
            Key::Char(_) | Key::Copy | Key::Tab { .. } => return,
        }
        self.redraw_magnified();
    }

    pub fn magnify_at(&mut self, screen: usize, x: f64, y: f64) {
        let Some(magnifier) = self.magnifier.as_mut() else {
            return;
        };
        let size = &self.screens[screen].logical;
        let before = magnifier.screen();
        magnifier.point(screen, (x, y), (size.w, size.h));
        if let Some(left) = before.filter(|before| *before != screen) {
            if let Some(left) = self.screens.get_mut(left) {
                left.needs_render = true;
            }
        }
        self.redraw_magnified();
    }

    pub fn magnify_scroll(&mut self, value: f64) {
        if self.magnifier.as_mut().is_some_and(|m| m.scroll(value)) {
            self.redraw_magnified();
        }
    }

    fn redraw_magnified(&mut self) {
        let at = self.magnifier.as_ref().and_then(|m| m.screen());
        if let Some(screen) = at.and_then(|at| self.screens.get_mut(at)) {
            screen.needs_render = true;
        }
    }

    pub fn render_magnified(&mut self, index: usize, qh: &QueueHandle<App>) {
        let first = self.screens[index].buffer.is_none();
        if first && !self.make_buffer(index, qh) {
            return;
        }
        let (Some(magnifier), Some(screen)) = (&self.magnifier, self.screens.get_mut(index)) else {
            return;
        };
        let (Some(frozen), Some(buffer), Some(surface), Some(viewport)) = (
            screen.frozen.as_ref(),
            screen.buffer.as_ref(),
            screen.surface.as_ref(),
            screen.viewport.as_ref(),
        ) else {
            return;
        };
        let part = magnifier.part(index, frozen.width, frozen.height);
        if first {
            if let Some(shm) = screen.shm.as_mut() {
                super::present::to_bgra(shm.as_mut_slice(), frozen.picture(false));
            }
            viewport.set_destination(screen.logical.w, screen.logical.h);
            surface.attach(Some(buffer), 0, 0);
            surface.damage_buffer(0, 0, i32::MAX, i32::MAX);
        }
        viewport.set_source(part.x, part.y, part.w, part.h);
        surface.frame(qh, screen.name);
        surface.commit();
        screen.frame_pending = true;
        screen.needs_render = false;
    }
}
