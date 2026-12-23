//! Sharp surfaces at any output scale: `wp_fractional_scale_v1` tells the
//! scale, `wp_viewport` maps the physical buffer onto the logical surface.
//!
//! Without these protocols a surface falls back to `wl_surface`'s whole
//! buffer scale. Either way the program draws `len(logical)` pixels and
//! calls [`SurfaceScale::apply`] before it attaches the buffer; layout,
//! input and regions stay logical.

use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;

use wayland_client::globals::GlobalList;
use wayland_client::protocol::{wl_registry::WlRegistry, wl_surface::WlSurface};
use wayland_client::{Connection, Dispatch, Proxy, QueueHandle};
use wayland_protocols::wp::fractional_scale::v1::client::{
    wp_fractional_scale_manager_v1::{self, WpFractionalScaleManagerV1},
    wp_fractional_scale_v1::{self, WpFractionalScaleV1},
};
use wayland_protocols::wp::viewporter::client::{
    wp_viewport::{self, WpViewport},
    wp_viewporter::{self, WpViewporter},
};

/// Steps per whole scale in `wp_fractional_scale_v1`.
const STEPS: u32 = 120;

/// The program's side: which surface got another scale and needs a redraw.
pub trait ScaleHandler {
    fn surface_scale_changed(&mut self, qh: &QueueHandle<Self>, surface: &WlSurface)
    where
        Self: Sized;
}

/// The two protocol objects; used only together: a fractional scale
/// without a viewport could not be shown.
#[derive(Debug, Clone, Default)]
pub struct ScaleManager {
    fractional: Option<WpFractionalScaleManagerV1>,
    viewporter: Option<WpViewporter>,
}

/// User data of a surface's scale object.
#[derive(Debug)]
pub struct ScaleData {
    surface: WlSurface,
    steps: Arc<AtomicU32>,
}

/// The scale of one surface. Drop it before the surface's role object is
/// gone; dropping destroys the protocol objects.
#[derive(Debug)]
pub struct SurfaceScale {
    surface: WlSurface,
    steps: Arc<AtomicU32>,
    objects: Option<(WpFractionalScaleV1, WpViewport)>,
}

impl ScaleManager {
    pub fn bind<D>(globals: &GlobalList, qh: &QueueHandle<D>) -> Self
    where
        D: Dispatch<WpFractionalScaleManagerV1, ()> + Dispatch<WpViewporter, ()> + 'static,
    {
        Self {
            fractional: globals.bind(qh, 1..=1, ()).ok(),
            viewporter: globals.bind(qh, 1..=1, ()).ok(),
        }
    }

    /// For programs that bind their globals themselves: takes the global if
    /// it is one of the two. Surfaces created before both came stay at the
    /// whole buffer scale.
    pub fn global<D>(
        &mut self,
        registry: &WlRegistry,
        name: u32,
        interface: &str,
        qh: &QueueHandle<D>,
    ) where
        D: Dispatch<WpFractionalScaleManagerV1, ()> + Dispatch<WpViewporter, ()> + 'static,
    {
        if interface == WpFractionalScaleManagerV1::interface().name {
            self.fractional = Some(registry.bind(name, 1, qh, ()));
        } else if interface == WpViewporter::interface().name {
            self.viewporter = Some(registry.bind(name, 1, qh, ()));
        }
    }

    /// Follow the scale of `surface`. Call once per surface.
    pub fn surface<D>(&self, surface: &WlSurface, qh: &QueueHandle<D>) -> SurfaceScale
    where
        D: Dispatch<WpFractionalScaleV1, ScaleData> + Dispatch<WpViewport, ()> + 'static,
    {
        let steps = Arc::new(AtomicU32::new(STEPS));
        let objects = self.fractional.as_ref().zip(self.viewporter.as_ref());
        let objects = objects.map(|(manager, viewporter)| {
            let data = ScaleData {
                surface: surface.clone(),
                steps: Arc::clone(&steps),
            };
            (
                manager.get_fractional_scale(surface, qh, data),
                viewporter.get_viewport(surface, qh, ()),
            )
        });
        SurfaceScale {
            surface: surface.clone(),
            steps,
            objects,
        }
    }
}

impl SurfaceScale {
    /// The scale in 1/120 steps; 120 until the compositor says otherwise.
    pub fn steps(&self) -> u32 {
        self.steps.load(Ordering::Relaxed)
    }

    /// A whole scale from `wl_surface` or `wl_output`. Used only without the
    /// fractional protocol; true when it changed something.
    pub fn set_whole(&self, factor: i32) -> bool {
        if self.objects.is_some() {
            return false;
        }
        let steps = factor.clamp(1, 10) as u32 * STEPS;
        self.steps.swap(steps, Ordering::Relaxed) != steps
    }

    /// Whether a surface can show a buffer at any size.
    pub fn free_size(&self) -> bool {
        self.objects.is_some()
    }

    /// Like [`Self::apply`], but show only the buffer's first `part` pixels
    /// (width, height): a buffer drawn for enlarged content may be a pixel
    /// larger than the surface, and must not be squeezed for it. `None` is
    /// the whole buffer.
    pub fn apply_part(&self, (width, height): (u32, u32), part: Option<(u32, u32)>) {
        if let Some((_, viewport)) = &self.objects {
            // -1 everywhere unsets the source.
            let (x, y, w, h) = match part {
                Some((w, h)) => (0.0, 0.0, f64::from(w.max(1)), f64::from(h.max(1))),
                None => (-1.0, -1.0, -1.0, -1.0),
            };
            viewport.set_source(x, y, w, h);
        }
        self.apply(width, height);
    }

    /// Like [`Self::apply`], but show only `source` (x, y, width, height in
    /// buffer pixels, inside the buffer), stretched over the surface. For
    /// surfaces of [`Self::free_size`]; `None` is the whole buffer.
    pub fn apply_view(&self, size: (u32, u32), source: Option<(f64, f64, f64, f64)>) {
        if let Some((_, viewport)) = &self.objects {
            // Fixed-point numbers of 1/256: rounded towards the inside.
            let start = |v: f64| (v * 256.0).ceil() / 256.0;
            let end = |v: f64| (v * 256.0).floor() / 256.0;
            let (x, y, w, h) = match source {
                Some((x, y, w, h)) => {
                    let (left, top) = (start(x), start(y));
                    let least = 1.0 / 256.0;
                    (
                        left,
                        top,
                        (end(x + w) - left).max(least),
                        (end(y + h) - top).max(least),
                    )
                }
                None => (-1.0, -1.0, -1.0, -1.0),
            };
            viewport.set_source(x, y, w, h);
        }
        self.apply(size.0, size.1);
    }

    /// Show the next buffer at `width`×`height` logical pixels. Part of the
    /// surface's pending state: call it with every attach.
    pub fn apply(&self, width: u32, height: u32) {
        match &self.objects {
            Some((_, viewport)) => {
                viewport.set_destination(width.max(1) as i32, height.max(1) as i32);
            }
            None if self.surface.version() >= 3 => {
                self.surface.set_buffer_scale((self.steps() / STEPS) as i32);
            }
            None => {}
        }
    }
}

impl Drop for SurfaceScale {
    fn drop(&mut self) {
        if let Some((fractional, viewport)) = self.objects.take() {
            fractional.destroy();
            viewport.destroy();
        }
    }
}

impl<D> Dispatch<WpFractionalScaleV1, ScaleData, D> for ScaleManager
where
    D: Dispatch<WpFractionalScaleV1, ScaleData> + ScaleHandler,
{
    fn event(
        state: &mut D,
        _: &WpFractionalScaleV1,
        event: wp_fractional_scale_v1::Event,
        data: &ScaleData,
        _: &Connection,
        qh: &QueueHandle<D>,
    ) {
        if let wp_fractional_scale_v1::Event::PreferredScale { scale } = event {
            if scale > 0 && data.steps.swap(scale, Ordering::Relaxed) != scale {
                state.surface_scale_changed(qh, &data.surface);
            }
        }
    }
}

impl<D: Dispatch<WpFractionalScaleManagerV1, ()>> Dispatch<WpFractionalScaleManagerV1, (), D>
    for ScaleManager
{
    fn event(
        _: &mut D,
        _: &WpFractionalScaleManagerV1,
        _: wp_fractional_scale_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
    }
}

impl<D: Dispatch<WpViewporter, ()>> Dispatch<WpViewporter, (), D> for ScaleManager {
    fn event(
        _: &mut D,
        _: &WpViewporter,
        _: wp_viewporter::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
    }
}

impl<D: Dispatch<WpViewport, ()>> Dispatch<WpViewport, (), D> for ScaleManager {
    fn event(
        _: &mut D,
        _: &WpViewport,
        _: wp_viewport::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<D>,
    ) {
    }
}

/// Route the scale protocols of a program's event loop to [`ScaleManager`].
#[macro_export]
macro_rules! delegate_hidpi {
    ($state:ty) => {
        $crate::hidpi::reexports::delegate_dispatch!($state: [
            $crate::hidpi::reexports::WpFractionalScaleManagerV1: ()
        ] => $crate::hidpi::ScaleManager);
        $crate::hidpi::reexports::delegate_dispatch!($state: [
            $crate::hidpi::reexports::WpFractionalScaleV1: $crate::hidpi::ScaleData
        ] => $crate::hidpi::ScaleManager);
        $crate::hidpi::reexports::delegate_dispatch!($state: [
            $crate::hidpi::reexports::WpViewporter: ()
        ] => $crate::hidpi::ScaleManager);
        $crate::hidpi::reexports::delegate_dispatch!($state: [
            $crate::hidpi::reexports::WpViewport: ()
        ] => $crate::hidpi::ScaleManager);
    };
}

/// What [`delegate_hidpi!`] names.
pub mod reexports {
    pub use wayland_client::delegate_dispatch;
    pub use wayland_protocols::wp::fractional_scale::v1::client::{
        wp_fractional_scale_manager_v1::WpFractionalScaleManagerV1,
        wp_fractional_scale_v1::WpFractionalScaleV1,
    };
    pub use wayland_protocols::wp::viewporter::client::{
        wp_viewport::WpViewport, wp_viewporter::WpViewporter,
    };
}
