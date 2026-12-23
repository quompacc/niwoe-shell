//! A layer surface that takes sizes and margins in the shell's pixels and
//! hands them on in the compositor's (`crate::ui_zoom`).

use std::cell::Cell;
use std::ops::Deref;

use smithay_client_toolkit::shell::wlr_layer::LayerSurface;

use crate::ui_zoom;

pub(crate) struct ZoomedLayer {
    layer: LayerSurface,
    /// The size niri configured last, in its pixels.
    configured: Cell<Option<(u32, u32)>>,
}

impl ZoomedLayer {
    pub(crate) fn new(layer: LayerSurface) -> Self {
        Self {
            layer,
            configured: Cell::new(None),
        }
    }

    pub(crate) fn set_size(&self, width: u32, height: u32) {
        let out = |v: u32| ui_zoom::current().outward(v as i32) as u32;
        self.layer.set_size(out(width), out(height));
    }

    pub(crate) fn set_margin(&self, top: i32, right: i32, bottom: i32, left: i32) {
        let out = |v| ui_zoom::current().outward(v);
        self.layer
            .set_margin(out(top), out(right), out(bottom), out(left));
    }

    /// Zero and below are no size: they ask for none, or to be ignored.
    pub(crate) fn set_exclusive_zone(&self, zone: i32) {
        let zone = if zone > 0 {
            ui_zoom::current().outward(zone)
        } else {
            zone
        };
        self.layer.set_exclusive_zone(zone);
    }

    pub(crate) fn note_configured(&self, size: (u32, u32)) {
        self.configured.set(Some(size));
    }

    /// The surface with the size niri gave it last.
    pub(crate) fn last_configure(&self) -> Option<(LayerSurface, (u32, u32))> {
        let size = self.configured.get()?;
        Some((self.layer.clone(), size))
    }
}

impl Deref for ZoomedLayer {
    type Target = LayerSurface;
    fn deref(&self) -> &LayerSurface {
        &self.layer
    }
}

impl PartialEq<LayerSurface> for ZoomedLayer {
    fn eq(&self, other: &LayerSurface) -> bool {
        self.layer == *other
    }
}
