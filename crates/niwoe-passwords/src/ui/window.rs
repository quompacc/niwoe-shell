//! The window: an `xdg_toplevel` with app ID `org.niwoe.Passwords`, the blur
//! behind its glass asked for over ext-background-effect.

use niwoe_scene::Style;
use niwoe_sys::hidpi::SurfaceScale;
use niwoe_tokens::{FileDialog, Passwords, Viewer};
use niwoe_ui::{Scale, Zoom};
use wayland_client::protocol::{wl_buffer::WlBuffer, wl_surface::WlSurface};
use wayland_protocols::ext::background_effect::v1::client::ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1;
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;
use wayland_protocols::xdg::shell::client::xdg_surface::XdgSurface;
use wayland_protocols::xdg::shell::client::xdg_toplevel::{ResizeEdge, XdgToplevel};

use super::app::App;
use super::render::{self, Frame, Scratch};
use super::wl::Wl;

const M: Passwords = Passwords::DEFAULT;

struct Buffer {
    mapping: niwoe_sys::shm::Mapping,
    buffer: WlBuffer,
    size: (u32, u32),
    /// Held by the compositor until it sends `release`.
    busy: bool,
    /// Shows what is to be forgotten: wiped once it is free.
    stale: bool,
}

pub struct Window {
    pub surface: WlSurface,
    surface_scale: SurfaceScale,
    /// The user's text size (`niwoe_ui::zoom`).
    pub zoom: Zoom,
    text_percent: u32,
    xdg_surface: XdgSurface,
    pub toplevel: XdgToplevel,
    effect: Option<ExtBackgroundEffectSurfaceV1>,
    style: Style,
    size: (i32, i32),
    /// From the last configure (0 = ours to choose), and niri's bounds.
    pub pending: (i32, i32),
    pub bounds: (i32, i32),
    configured: bool,
    blurred: (i32, i32),
    buffers: Vec<Buffer>,
    scratch: Scratch,
    pub dirty: bool,
    /// The compositor has not asked for the next picture yet.
    waiting: bool,
    /// The edge under the pointer.
    edge: Option<ResizeEdge>,
}

impl Window {
    pub fn open(wl: &Wl, (style, text_percent): (Style, u32)) -> Window {
        let surface = wl.compositor.create_surface(&wl.qh, ());
        let xdg_surface = wl.wm_base.get_xdg_surface(&surface, &wl.qh, ());
        let toplevel = xdg_surface.get_toplevel(&wl.qh, ());
        toplevel.set_app_id(super::APP_ID.into());
        let surface_scale = wl.scales.surface(&surface, &wl.qh);
        let effect = wl
            .effects
            .as_ref()
            .map(|e| e.get_background_effect(&surface, &wl.qh, ()));
        let mut window = Window {
            surface,
            surface_scale,
            zoom: Zoom::NONE,
            text_percent,
            xdg_surface,
            toplevel,
            effect,
            style,
            size: (0, 0),
            pending: (0, 0),
            bounds: (0, 0),
            configured: false,
            blurred: (0, 0),
            buffers: Vec::new(),
            scratch: Scratch::default(),
            dirty: true,
            waiting: false,
            edge: None,
        };
        window.fit_zoom();
        window.surface.commit();
        window
    }

    pub fn set_look(&mut self, (style, text_percent): (Style, u32)) {
        self.style = style;
        self.text_percent = text_percent;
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
            (M.min_width as u32, M.min_height as u32),
            Some(bounds).filter(|b| b.0 > 0 && b.1 > 0).into_iter(),
        );
        let min = |v| self.zoom.outward(v);
        self.toplevel
            .set_min_size(min(M.min_width), min(M.min_height));
    }

    fn output_scale(&self) -> Scale {
        Scale::from_steps(self.surface_scale.steps())
    }

    /// After `xdg_surface.configure`: take the size.
    pub fn configure(&mut self, serial: u32, app: &mut App) {
        self.xdg_surface.ack_configure(serial);
        self.fit_zoom();
        let own = |v: i32| self.zoom.inward(v.max(0) as u32) as i32;
        let margin = FileDialog::DEFAULT.screen_margin;
        let pick = |pending: i32, bound: i32, want: i32, min: i32| match (own(pending), own(bound))
        {
            (0, 0) => want,
            (0, bound) => want.min(bound - 2 * margin).max(min),
            (size, _) => size,
        };
        let size = (
            pick(self.pending.0, self.bounds.0, M.width, M.min_width),
            pick(self.pending.1, self.bounds.1, M.height, M.min_height),
        );
        if size != self.size {
            self.size = size;
            app.resize(size.0, size.1);
            self.dirty = true;
        }
        // A configure has to be answered with a picture.
        self.waiting = false;
        self.configured = true;
    }

    /// Pictures of passwords go: the canvases, and the buffers as soon as
    /// the compositor has the next one.
    pub fn forget(&mut self) {
        self.scratch.forget();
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

    pub fn rescaled(&mut self) {
        self.dirty = true;
    }

    /// The compositor wants the next picture.
    pub fn frame(&mut self) {
        self.waiting = false;
    }

    pub fn released(&mut self, buffer: &WlBuffer) {
        if let Some(b) = self.buffers.iter_mut().find(|b| b.buffer == *buffer) {
            b.busy = false;
            if std::mem::take(&mut b.stale) {
                b.mapping.as_mut_slice().fill(0);
            }
        }
    }

    /// The scale the next picture is drawn at.
    fn scale(&self) -> Scale {
        self.zoom.drawing(self.output_scale())
    }

    pub fn set_title(&self, title: &str) {
        self.toplevel.set_title(title.to_owned());
    }

    /// Draw when something changed, the compositor wants a picture and a
    /// buffer is free.
    pub fn draw(&mut self, wl: &Wl, app: &mut App) {
        if !self.configured || !self.dirty || self.waiting {
            return;
        }
        let scale = self.scale();
        let _scale = niwoe_ui::scale::enter(scale);
        let (width, height) = (self.size.0 as u32, self.size.1 as u32);
        let size = (scale.len(width), scale.len(height));
        let Some(slot) = self.buffer(wl, size) else {
            return;
        };
        let buffer = &mut self.buffers[slot];
        let mut frame = Frame {
            style: &self.style,
            ground: niwoe_tokens::WindowBar::ground(self.style.palette, wl.blur),
            scratch: &mut self.scratch,
        };
        render::render(
            buffer.mapping.as_mut_slice(),
            width,
            height,
            app,
            &mut frame,
        );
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

    /// A free buffer of `size`; two at most.
    fn buffer(&mut self, wl: &Wl, size: (u32, u32)) -> Option<usize> {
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
        match niwoe_sys::shm::create_buffer(&wl.shm, c"niwoe-passwords", size.0, size.1, &wl.qh) {
            Ok((mapping, buffer)) => {
                self.buffers.push(Buffer {
                    mapping,
                    buffer,
                    size,
                    busy: false,
                    stale: false,
                });
                Some(self.buffers.len() - 1)
            }
            Err(e) => {
                tracing::warn!("shared-memory buffer: {e}");
                None
            }
        }
    }

    fn set_blur(&mut self, wl: &Wl) {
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
    pub fn point(&mut self, wl: &Wl, free: bool, x: f64, y: f64) {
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
        let (edge, shape) = match (side(x, w), side(y, h)) {
            _ if !free => (None, Shape::Default),
            (0, 0) => (None, Shape::Default),
            (0, -1) => (Some(E::Top), Shape::NsResize),
            (0, _) => (Some(E::Bottom), Shape::NsResize),
            (-1, 0) => (Some(E::Left), Shape::EwResize),
            (_, 0) => (Some(E::Right), Shape::EwResize),
            (-1, -1) => (Some(E::TopLeft), Shape::NwseResize),
            (1, 1) => (Some(E::BottomRight), Shape::NwseResize),
            (1, _) => (Some(E::TopRight), Shape::NeswResize),
            _ => (Some(E::BottomLeft), Shape::NeswResize),
        };
        if edge != self.edge {
            self.edge = edge;
            wl.set_cursor(shape);
        }
    }

    /// Whether a press at the edge became a resize.
    pub fn resize(&self, wl: &Wl, serial: u32) -> bool {
        let (Some(edge), Some(seat)) = (self.edge, wl.seat.as_ref()) else {
            return false;
        };
        self.toplevel.resize(seat, serial, edge);
        true
    }

    pub fn forget_edge(&mut self) {
        self.edge = None;
    }
}
