//! The window's surfaces and their buffers. The window itself holds one
//! pixel of ground, stretched; the picture and the controls lie on it as
//! subsurfaces. The compositor scales the picture, so zooming, moving and
//! resizing draw nothing here.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use niwoe_sys::hidpi::SurfaceScale;
use niwoe_sys::shm::Mapping;
use wayland_client::protocol::{
    wl_buffer::WlBuffer, wl_subsurface::WlSubsurface, wl_surface::WlSurface,
};

use crate::picture::app::App;
use crate::picture::raster::Raster;
use crate::picture::wl::Wl;

/// A buffer; destroyed when it is let go of and the compositor has read it.
pub struct Buffer {
    pub buffer: WlBuffer,
    mapping: Mapping,
    pub w: u32,
    pub h: u32,
    pub busy: Arc<AtomicBool>,
}

impl Buffer {
    pub fn new(wl: &Wl, w: u32, h: u32) -> Option<Buffer> {
        let made = niwoe_sys::shm::create_buffer::<App>(&wl.shm, c"niwoe-preview", w, h, &wl.qh);
        let (mapping, buffer) = made
            .inspect_err(|e| tracing::warn!("shared-memory buffer: {e}"))
            .ok()?;
        Some(Buffer {
            buffer,
            mapping,
            w,
            h,
            busy: Arc::default(),
        })
    }

    pub fn of(wl: &Wl, raster: &Raster) -> Option<Buffer> {
        let mut buffer = Buffer::new(wl, raster.w, raster.h)?;
        buffer.bytes().copy_from_slice(&raster.data);
        Some(buffer)
    }

    pub fn bytes(&mut self) -> &mut [u8] {
        self.mapping.as_mut_slice()
    }
}

/// Buffers taken off a surface but still read by the compositor.
#[derive(Default)]
pub struct Retired(Vec<Buffer>);

impl Retired {
    pub fn put(&mut self, buffer: Option<Buffer>) {
        let Some(buffer) = buffer else { return };
        if buffer.busy.load(Ordering::Relaxed) {
            self.0.push(buffer);
        } else {
            buffer.buffer.destroy();
        }
    }

    pub fn released(&mut self, buffer: &WlBuffer) {
        self.0.retain(|b| {
            if &b.buffer == buffer {
                b.buffer.destroy();
                false
            } else {
                true
            }
        });
    }
}

/// A subsurface. It takes no input: the window below gets it all.
pub struct Layer {
    pub surface: WlSurface,
    sub: WlSubsurface,
    scale: SurfaceScale,
    /// What it shows, for controls.
    pub shown: Option<Buffer>,
}

impl Layer {
    pub fn new(wl: &Wl, parent: &WlSurface) -> Layer {
        let surface = wl.compositor.create_surface(&wl.qh, ());
        let sub = wl
            .subcompositor
            .get_subsurface(&surface, parent, &wl.qh, ());
        let nothing = wl.compositor.create_region(&wl.qh, ());
        surface.set_input_region(Some(&nothing));
        nothing.destroy();
        Layer {
            scale: wl.scales.surface(&surface, &wl.qh),
            surface,
            sub,
            shown: None,
        }
    }

    /// Show `buffer` (or keep the one there) at `area`, `source` of it.
    pub fn place(
        &self,
        buffer: Option<&Buffer>,
        area: (i32, i32, i32, i32),
        source: Option<(f64, f64, f64, f64)>,
    ) {
        let (x, y, w, h) = area;
        self.sub.set_position(x, y);
        self.scale.apply_view((w as u32, h as u32), source);
        if let Some(b) = buffer {
            b.busy.store(true, Ordering::Relaxed);
            self.surface.attach(Some(&b.buffer), 0, 0);
            self.surface.damage_buffer(0, 0, b.w as i32, b.h as i32);
        }
        self.surface.commit();
    }

    pub fn hide(&self) {
        self.surface.attach(None, 0, 0);
        self.surface.commit();
    }
}
