//! A program's one window: its size, its text size, its buffers, the blur
//! behind its glass and the edges it is resized by.

use std::ffi::CStr;

use niwoe_scene::window::Frame;
use niwoe_scene::window::{Button, Buttons};
use niwoe_scene::Style;
use niwoe_sys::hidpi::SurfaceScale;
use niwoe_tokens::{Color, FileDialog, Palette, Viewer, WindowBar};
use niwoe_ui::{Scale, Zoom};
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_surface::WlSurface};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;
use wayland_protocols::xdg::shell::client::xdg_surface::XdgSurface;
use wayland_protocols::xdg::shell::client::xdg_toplevel::{ResizeEdge, XdgToplevel};

use crate::look::Look;
use crate::program::Wired;
use crate::window::{ask, Presses};
use crate::wl::Wl;

/// What tells one program's window from another's.
#[derive(Debug, Clone, Copy)]
pub struct Kind {
    pub app_id: &'static str,
    /// The name of its shared memory.
    pub memory: &'static CStr,
    /// The size it opens with, and the least.
    pub size: (i32, i32),
    pub min: (i32, i32),
    /// Glass, with the desktop blurred behind it.
    pub glass: bool,
}

/// What a picture is drawn on.
pub struct Canvas<'a> {
    pub pixels: &'a mut [u8],
    pub width: u32,
    pub height: u32,
    pub scale: Scale,
    pub style: &'a Style,
    /// The window's ground.
    pub ground: Color,
}

struct Buffer {
    mapping: niwoe_sys::shm::Mapping,
    buffer: WlBuffer,
    size: (u32, u32),
    /// Shows what is to be forgotten: wiped once it is free.
    stale: bool,
    /// Held by the compositor until it sends `release`.
    busy: bool,
}

pub struct Pane {
    kind: Kind,
    title: String,
    pub surface: WlSurface,
    surface_scale: SurfaceScale,
    /// The user's text size (`niwoe_ui::zoom`).
    pub zoom: Zoom,
    text_percent: u32,
    xdg_surface: XdgSurface,
    toplevel: XdgToplevel,
    effect: Option<ExtBackgroundEffectSurfaceV1>,
    style: Style,
    size: (i32, i32),
    /// From the last configure (0 = ours to choose), and niri's bounds.
    pub(crate) pending: (i32, i32),
    pub(crate) bounds: (i32, i32),
    configured: bool,
    blurred: (i32, i32),
    buffers: Vec<Buffer>,
    dirty: bool,
    /// The compositor has not asked for the next picture yet.
    hidden: bool,
    waiting: bool,
    /// The edge under the pointer.
    edge: Option<(ResizeEdge, Shape)>,
    presses: Presses,
}

impl Pane {
    pub fn open<U: Wired>(wl: &Wl<U>, kind: Kind, look: &Look) -> Pane {
        let surface = wl.compositor.create_surface(&wl.qh, ());
        let xdg_surface = wl.wm_base.get_xdg_surface(&surface, &wl.qh, ());
        let toplevel = xdg_surface.get_toplevel(&wl.qh, ());
        toplevel.set_app_id(kind.app_id.into());
        let surface_scale = wl.scales.surface(&surface, &wl.qh);
        let effect = wl
            .effects
            .as_ref()
            .filter(|_| kind.glass)
            .map(|e| e.get_background_effect(&surface, &wl.qh, ()));
        let mut pane = Pane {
            kind,
            title: String::new(),
            surface,
            surface_scale,
            zoom: Zoom::NONE,
            text_percent: look.text_percent,
            xdg_surface,
            toplevel,
            effect,
            style: look.style,
            size: (0, 0),
            pending: (0, 0),
            bounds: (0, 0),
            configured: false,
            blurred: (0, 0),
            buffers: Vec::new(),
            dirty: true,
            hidden: false,
            waiting: false,
            edge: None,
            presses: Presses::default(),
        };
        pane.fit_zoom();
        pane.surface.commit();
        pane
    }

    pub fn set_look(&mut self, look: &Look) {
        self.style = look.style;
        self.text_percent = look.text_percent;
        self.dirty = true;
    }

    /// The largest text size the smallest window still fits niri's bounds
    /// with.
    fn fit_zoom(&mut self) {
        if !self.surface_scale.free_size() {
            return;
        }
        let bounds = (self.bounds.0.max(0) as u32, self.bounds.1.max(0) as u32);
        self.zoom = Zoom::fitting(
            self.text_percent,
            &niwoe_config::Access::TEXT_SIZES,
            (self.kind.min.0 as u32, self.kind.min.1 as u32),
            Some(bounds).filter(|b| b.0 > 0 && b.1 > 0).into_iter(),
        );
        let min = |v| self.zoom.outward(v);
        self.toplevel
            .set_min_size(min(self.kind.min.0), min(self.kind.min.1));
    }

    fn output_scale(&self) -> Scale {
        Scale::from_steps(self.surface_scale.steps())
    }

    /// Before the first configure: another size to open with.
    pub fn open_with(&mut self, size: (i32, i32)) {
        self.kind.size = size;
    }

    /// After `xdg_surface.configure`: take the size, if it is a new one.
    pub(crate) fn configure(&mut self, serial: u32) -> Option<(i32, i32)> {
        self.xdg_surface.ack_configure(serial);
        self.fit_zoom();
        self.measure();
        let own = |v: i32| self.zoom.inward(v.max(0) as u32) as i32;
        let margin = FileDialog::DEFAULT.screen_margin;
        let pick = |pending: i32, bound: i32, want: i32, min: i32| match (own(pending), own(bound))
        {
            (0, 0) => want,
            (0, bound) => want.min(bound - 2 * margin).max(min),
            (size, _) => size,
        };
        let size = (
            pick(
                self.pending.0,
                self.bounds.0,
                self.kind.size.0,
                self.kind.min.0,
            ),
            pick(
                self.pending.1,
                self.bounds.1,
                self.kind.size.1,
                self.kind.min.1,
            ),
        );
        // A configure has to be answered with a picture.
        self.waiting = false;
        self.configured = true;
        let new = size != self.size;
        self.size = size;
        new.then_some(size)
    }

    pub fn palette(&self) -> Palette {
        self.style.palette
    }

    /// The compositor wants the next picture.
    pub(crate) fn frame(&mut self) {
        self.waiting = false;
    }

    pub(crate) fn released(&mut self, buffer: &WlBuffer) {
        if let Some(b) = self.buffers.iter_mut().find(|b| b.buffer == *buffer) {
            b.busy = false;
            if std::mem::take(&mut b.stale) {
                b.mapping.as_mut_slice().fill(0);
            }
        }
    }

    /// Something changed: the next picture is another one.
    pub fn changed(&mut self) {
        self.dirty = true;
    }

    /// Pictures of secrets go: the buffers as soon as the compositor has
    /// the next one.
    pub fn forget(&mut self) {
        for b in &mut self.buffers {
            if b.busy {
                b.stale = true;
            } else {
                b.mapping.as_mut_slice().fill(0);
            }
        }
        self.dirty = true;
        // Behind the lock screen, or on another workspace, no picture is
        // asked for: the old one would still be there when it comes back.
        self.waiting = false;
    }

    /// A picture is ready to be drawn but nobody looks: on another
    /// workspace niri asks for none.
    pub fn unseen(&self) -> bool {
        self.waiting && self.dirty
    }

    /// The scale the next picture is drawn at.
    pub fn scale(&self) -> Scale {
        self.zoom.drawing(self.output_scale())
    }

    /// Text is measured with the scale it is drawn at from now on.
    pub fn measure(&self) {
        niwoe_ui::scale::stay(self.scale());
    }

    pub fn set_title(&mut self, title: &str) {
        self.title = title.to_owned();
        self.toplevel.set_title(title.to_owned());
    }

    /// Draw when something changed, the compositor wants a picture and a
    /// buffer is free.
    pub fn draw<U: Wired>(&mut self, wl: &Wl<U>, paint: impl FnOnce(Canvas)) {
        if !self.configured || !self.dirty || self.waiting || self.hidden {
            return;
        }
        self.measure();
        let scale = self.scale();
        let (width, height) = (self.size.0 as u32, self.size.1 as u32);
        let size = (scale.len(width), scale.len(height));
        let Some(slot) = self.buffer(wl, size) else {
            return;
        };
        let buffer = &mut self.buffers[slot];
        paint(Canvas {
            pixels: buffer.mapping.as_mut_slice(),
            width,
            height,
            scale,
            style: &self.style,
            ground: WindowBar::ground(self.style.palette, self.kind.glass && wl.blur),
        });
        buffer.busy = true;
        let wl_buffer = buffer.buffer.clone();
        self.set_blur(wl);
        let shown = self.zoom.shown(self.output_scale(), width, height);
        self.surface_scale.apply_part(shown.size, shown.part);
        self.surface.attach(Some(&wl_buffer), 0, 0);
        self.surface
            .damage_buffer(0, 0, size.0 as i32, size.1 as i32);
        self.surface.frame(&wl.qh, ());
        self.surface.commit();
        self.dirty = false;
        self.waiting = true;
    }

    /// The same for a program that keeps canvases between two pictures.
    pub fn picture<U: Wired, S>(
        &mut self,
        wl: &Wl<U>,
        scratch: &mut S,
        paint: impl FnOnce(&mut [u8], u32, u32, &mut Frame<S>),
    ) {
        self.draw(wl, |on| {
            let mut frame = Frame {
                style: on.style,
                ground: on.ground,
                scratch,
            };
            paint(on.pixels, on.width, on.height, &mut frame);
        });
        wl.flush();
    }

    pub fn is_shown(&self) -> bool {
        !self.hidden
    }

    /// Take the window away; the program goes on ([`crate::background`]).
    /// Its pictures go with it.
    pub fn put_away(&mut self) {
        if self.hidden {
            return;
        }
        self.hidden = true;
        for mut b in self.buffers.drain(..) {
            b.mapping.as_mut_slice().fill(0);
            b.buffer.destroy();
        }
        if let Some(effect) = &self.effect {
            effect.destroy();
        }
        self.toplevel.destroy();
        self.xdg_surface.destroy();
        self.surface.destroy();
    }

    /// Show the window. One that is there already comes to the front.
    pub fn show<U: Wired>(&mut self, wl: &Wl<U>, look: &Look, token: Option<String>) {
        if let (false, Some(token)) = (self.hidden, &token) {
            if wl.activation.activate(token.clone(), &self.surface) {
                return wl.flush();
            }
        }
        // Without a leave only a new window comes to the front.
        self.put_away();
        let (title, size) = (std::mem::take(&mut self.title), self.size);
        let mut kind = self.kind;
        if size.0 > 0 && size.1 > 0 {
            kind.size = size;
        }
        *self = Pane::open(wl, kind, look);
        self.set_title(&title);
        if let Some(token) = token {
            wl.activation.activate(token, &self.surface);
        }
        wl.flush();
    }

    /// Gone for the user, while the last of its work comes to an end.
    pub fn hide(&mut self) {
        self.hidden = true;
        self.surface.attach(None, 0, 0);
        self.surface.commit();
    }

    /// A free buffer of `size`; two at most.
    fn buffer<U: Wired>(&mut self, wl: &Wl<U>, size: (u32, u32)) -> Option<usize> {
        self.buffers.retain(|b| {
            let keep = b.busy || b.size == size;
            if !keep {
                b.buffer.destroy();
            }
            keep
        });
        let free = self.buffers.iter().position(|b| !b.busy && b.size == size);
        if free.is_some() || self.buffers.len() >= 3 {
            return free;
        }
        match niwoe_sys::shm::create_buffer(&wl.shm, self.kind.memory, size.0, size.1, &wl.qh) {
            Ok((mapping, buffer)) => {
                self.buffers.push(Buffer {
                    mapping,
                    buffer,
                    size,
                    stale: false,
                    busy: false,
                });
                Some(self.buffers.len() - 1)
            }
            Err(e) => {
                tracing::warn!("shared-memory buffer: {e}");
                None
            }
        }
    }

    fn set_blur<U: Wired>(&mut self, wl: &Wl<U>) {
        let (Some(effect), true) = (self.effect.as_ref(), wl.blur) else {
            return;
        };
        if self.blurred == self.size {
            return;
        }
        self.blurred = self.size;
        let region = wl.compositor.create_region(&wl.qh, ());
        let (_, w) = self.zoom.span(0, self.size.0);
        let (_, h) = self.zoom.span(0, self.size.1);
        region.add(0, 0, w, h);
        effect.set_blur_region(Some(&region));
        region.destroy();
    }

    /// The pointer is at (x, y) of the surface: over an edge it can resize
    /// while it is `free`.
    pub(crate) fn point(&mut self, free: bool, x: f64, y: f64) {
        let (w, h) = (
            self.zoom.outward(self.size.0),
            self.zoom.outward(self.size.1),
        );
        let near = f64::from(Viewer::DEFAULT.edge) / 2.0;
        let side = |v: f64, end: i32| match () {
            _ if v < near => -1,
            _ if v >= f64::from(end) - near => 1,
            _ => 0,
        };
        use ResizeEdge as E;
        self.edge = match (side(x, w), side(y, h)) {
            _ if !free => None,
            (0, 0) => None,
            (0, -1) => Some((E::Top, Shape::NsResize)),
            (0, _) => Some((E::Bottom, Shape::NsResize)),
            (-1, 0) => Some((E::Left, Shape::EwResize)),
            (_, 0) => Some((E::Right, Shape::EwResize)),
            (-1, -1) => Some((E::TopLeft, Shape::NwseResize)),
            (1, 1) => Some((E::BottomRight, Shape::NwseResize)),
            (1, _) => Some((E::TopRight, Shape::NeswResize)),
            _ => Some((E::BottomLeft, Shape::NeswResize)),
        };
    }

    /// What the pointer shows over the edge it is at.
    pub(crate) fn edge(&self) -> Option<Shape> {
        self.edge.map(|(_, shape)| shape)
    }

    /// Whether a press at the edge became a resize.
    pub(crate) fn resize<U>(&self, wl: &Wl<U>, serial: u32) -> bool {
        let (Some((edge, _)), Some(seat)) = (self.edge, wl.seat.as_ref()) else {
            return false;
        };
        self.toplevel.resize(seat, serial, edge);
        true
    }

    pub(crate) fn forget_edge(&mut self) {
        self.edge = None;
    }

    /// The free ground of the head was pressed: the window goes along, and
    /// the second press in a row fills the screen.
    pub fn grab<U>(&mut self, wl: &Wl<U>, buttons: Buttons, serial: Option<u32>) {
        if buttons.fill && self.presses.twice() {
            return self.ask(buttons, Button::Fill);
        }
        if let (Some(seat), Some(serial)) = (&wl.seat, serial) {
            self.toplevel._move(seat, serial);
        }
    }

    /// One of the window's own buttons was pressed.
    pub fn ask(&self, buttons: Buttons, button: Button) {
        ask(&self.toplevel, buttons, button);
    }
}
