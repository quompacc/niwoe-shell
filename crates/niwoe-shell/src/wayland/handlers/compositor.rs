use smithay_client_toolkit::compositor::CompositorHandler;
use smithay_client_toolkit::shell::WaylandSurface;
use wayland_client::{
    protocol::{wl_output, wl_surface},
    Connection, QueueHandle,
};

use crate::wayland::NiwoeShell;

impl CompositorHandler for NiwoeShell {
    fn scale_factor_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_factor: i32,
    ) {
        if self.surfaces.launcher.layer.wl_surface() == _surface {
            self.launcher_dirty = self.launcher_state.open;
        }
    }

    fn transform_changed(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _new_transform: wl_output::Transform,
    ) {
    }

    fn frame(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        surface: &wl_surface::WlSurface,
        _time: u32,
    ) {
        if self.surfaces.panel.layer.wl_surface() == surface {
            tracing::trace!(
                "panel frame callback received: dirty-flag set only (no immediate draw/commit)"
            );
        } else if self.launcher_state.open && self.surfaces.launcher.layer.wl_surface() == surface {
            self.launcher_dirty = true;
            tracing::trace!(
                "launcher frame callback received: dirty-flag set only (no immediate draw/commit)"
            );
        } else if self.calendar_popup_open && self.surfaces.calendar.layer.wl_surface() == surface {
            self.calendar_dirty = true;
            tracing::trace!(
                "calendar popup frame callback received: dirty-flag set only (no immediate draw/commit)"
            );
        } else if self.workspace_popup_open && self.surfaces.workspace.layer.wl_surface() == surface
        {
            self.workspace_dirty = true;
            tracing::trace!(
                "workspace popup frame callback received: dirty-flag set only (no immediate draw/commit)"
            );
        } else if self.shared_popup.wants_frame_callbacks()
            && self.surfaces.network.layer.wl_surface() == surface
        {
            self.network.dirty = true;
            tracing::trace!(
                "network popup frame callback received: dirty-flag set only (no immediate draw/commit)"
            );
        }
    }

    fn surface_enter(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }

    fn surface_leave(
        &mut self,
        _conn: &Connection,
        _qh: &QueueHandle<Self>,
        _surface: &wl_surface::WlSurface,
        _output: &wl_output::WlOutput,
    ) {
    }
}
