//! The window of the settings and the store: a program window like the file
//! manager's, with the head it is moved by. The shell draws it itself, so
//! the pages show the shell's state without asking another process.
//!
//! It is open while one of the two is (`settings.open`, `store.open`); a
//! page of the other one takes its place in the same window.

use smithay_client_toolkit::reexports::csd_frame::WindowState;
use smithay_client_toolkit::seat::pointer::cursor_shape::CursorShapeManager;
use smithay_client_toolkit::shell::xdg::window::{
    Window, WindowConfigure, WindowDecorations, WindowHandler,
};
use smithay_client_toolkit::shell::xdg::XdgShell;
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::{delegate_xdg_shell, delegate_xdg_window};
use wayland_client::{globals::GlobalList, Connection, QueueHandle};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape, WpCursorShapeDeviceV1,
};
use wayland_protocols::xdg::shell::client::xdg_toplevel::ResizeEdge;

use niwoe_i18n::t;
use niwoe_sys::hidpi::SurfaceScale;
use niwoe_tokens::{ControlCenter, FileDialog, Viewer};
use niwoe_ui::scale::Scale;

use super::frame_pace::FramePace;
use super::glass::{GlassShape, GlassSurface, Input};
use super::{CommitReason, NiwoeShell, RepaintReason, SurfaceKind};
use crate::control_center::Area;
use crate::surface_memory::{Reuse, SurfaceMemory};
use crate::ui_zoom;

const C: ControlCenter = ControlCenter::DEFAULT;

/// What opens the window, and the window while it is open.
pub(crate) struct PageUi {
    shell: XdgShell,
    shapes: Option<CursorShapeManager>,
    /// The pointer's shape, for the edges that resize.
    cursor: Option<WpCursorShapeDeviceV1>,
    window: Option<PageWindow>,
}

impl PageUi {
    pub(crate) fn bind(globals: &GlobalList, qh: &QueueHandle<NiwoeShell>) -> Self {
        Self {
            shell: XdgShell::bind(globals, qh).expect("xdg shell is not available"),
            shapes: CursorShapeManager::bind(globals, qh).ok(),
            cursor: None,
            window: None,
        }
    }

    pub(crate) fn window(&self) -> Option<&PageWindow> {
        self.window.as_ref()
    }

    pub(crate) fn window_mut(&mut self) -> Option<&mut PageWindow> {
        self.window.as_mut()
    }

    /// The pointer went, and the way to shape it.
    pub(crate) fn forget_pointer(&mut self) {
        if let Some(cursor) = self.cursor.take() {
            cursor.destroy();
        }
    }
}

pub(crate) struct PageWindow {
    /// These go before the surface they belong to.
    pub(crate) scale: SurfaceScale,
    glass: GlassSurface,
    pub(crate) window: Window,
    memory: SurfaceMemory,
    /// The size to draw; nothing before the first configure.
    pub(crate) size: (u32, u32),
    /// Its size while nobody else says one, to come back to.
    own: (u32, u32),
    pace: FramePace,
    /// The edge under the pointer.
    pub(crate) edge: Option<ResizeEdge>,
    /// Names the pointer's visit when its shape changes.
    pub(crate) entered: u32,
}

impl PageWindow {
    /// The scale to draw at: the monitor's and the user's text size.
    pub(crate) fn drawing_scale(&self) -> Scale {
        super::layer_slot::drawing_scale(&self.scale)
    }

    fn name(&self, area: Area) {
        let (id, title) = match area {
            Area::Settings => (SETTINGS_ID, t!("Settings")),
            Area::Store => (STORE_ID, t!("Store")),
        };
        self.window.set_app_id(id);
        self.window.set_title(title);
    }

    /// Take the size of a configure, or choose one.
    fn configure(&mut self, configure: &WindowConfigure) {
        let zoom = ui_zoom::current();
        let bounds = configure.suggested_bounds.unwrap_or_default();
        let given = configure.new_size;
        let side = |given: Option<std::num::NonZeroU32>, bound, own, sizes| {
            let given = given.map(|v| zoom.inward(v.get()));
            fitting(given, zoom.inward(bound), own, sizes)
        };
        let (width, least_w) = side(
            given.0,
            bounds.0,
            self.own.0,
            (C.window_width, C.canvas_min_width),
        );
        let (height, least_h) = side(
            given.1,
            bounds.1,
            self.own.1,
            (C.window_height, C.canvas_min_height),
        );
        self.size = (width, height);
        let held = WindowState::MAXIMIZED | WindowState::FULLSCREEN | WindowState::TILED;
        if !configure.state.intersects(held) {
            self.own = self.size;
        }
        let least = |v: u32| zoom.outward(v as i32) as u32;
        self.window
            .set_min_size(Some((least(least_w), least(least_h))));
        // A configure has to be answered with a picture.
        self.pace.reset();
    }
}

/// One side of the window and the least it may have: what the compositor
/// `given`, else its `own`, else as wanted within the monitor's `bound`
/// (0: unknown).
fn fitting(given: Option<u32>, bound: u32, own: u32, (want, least): (u32, u32)) -> (u32, u32) {
    let margin = 2 * FileDialog::DEFAULT.screen_margin as u32;
    let room = match bound {
        0 => u32::MAX,
        bound => bound.saturating_sub(margin).max(1),
    };
    let least = least.min(room);
    let first = if own > 0 { own } else { want.min(room) };
    (given.unwrap_or(first).max(1), least)
}

pub(crate) const SETTINGS_ID: &str = "org.niwoe.Settings";
pub(crate) const STORE_ID: &str = "org.niwoe.Store";

impl NiwoeShell {
    /// Whether the settings or the store are open.
    pub(crate) fn page_open(&self) -> bool {
        self.settings.open || self.store.open
    }

    /// Whether the keys are the page's.
    pub(crate) fn page_focused(&self) -> bool {
        self.seat.keyboard_focus == SurfaceKind::Page && !self.launcher.state.open
    }

    /// Open the window for the page chosen, or bring it to the front.
    pub(crate) fn show_page(&mut self, qh: &QueueHandle<Self>) {
        self.close_popups_for_window(qh);
        let area = self.control_center_page().area();
        match &self.page.window {
            Some(page) => {
                page.name(area);
                if !self.page_focused() {
                    self.raise_page();
                }
            }
            None => {
                // The pages list programs; new ones may have come.
                self.warm_launcher_icons();
                self.request_launcher_apps_refresh();
                self.page.window = Some(self.create_page_window(qh, area));
            }
        }
        self.draw_page(qh, RepaintReason::Pointer);
    }

    fn create_page_window(&self, qh: &QueueHandle<Self>, area: Area) -> PageWindow {
        let surface = self.glass.compositor().create_surface(qh);
        // Its head has the button, as in our programs.
        let shell = &self.page.shell;
        let window = shell.create_window(surface, WindowDecorations::ClientOnly, qh);
        let page = PageWindow {
            scale: self.scales.surface(window.wl_surface(), qh),
            glass: self
                .glass
                .surface(window.wl_surface(), qh, Input::Everywhere),
            window,
            memory: SurfaceMemory::new(Reuse::DoubleBuffer),
            size: (0, 0),
            own: (0, 0),
            pace: FramePace::default(),
            edge: None,
            entered: 0,
        };
        page.name(area);
        page.window.commit();
        page
    }

    /// The menus and the Hub lie over the windows: they make room.
    fn close_popups_for_window(&mut self, qh: &QueueHandle<Self>) {
        let reason = CommitReason::Input;
        self.close_calendar_popup(reason);
        self.close_workspace_popup(reason);
        if self.shared_popup.is_network() {
            self.close_network_popup(reason);
        }
        if self.shared_popup.is_audio() {
            self.close_audio_popup(reason);
        }
        self.close_launcher_after_launch(qh, RepaintReason::Pointer);
        self.draw_panel(qh, RepaintReason::Pointer);
    }

    fn raise_page(&self) {
        let ours = |id: Option<&str>| matches!(id, Some(SETTINGS_ID | STORE_ID));
        let windows = &self.compositor.windows;
        if let Some(window) = windows.iter().find(|w| ours(w.app_id.as_deref())) {
            self.niri_focus_window(&window.id);
        }
    }

    /// Close the window; the pages start anew when it opens again.
    pub(crate) fn close_page(&mut self) {
        self.page.window = None;
        self.settings.open = false;
        self.store.open = false;
        self.settings.pinned_adding = false;
        self.settings.volume_drag = None;
        self.settings.panel_drag = None;
        self.settings.display_pages = Default::default();
        self.reset_page_focus();
        self.close_workspace_details();
        for surface in [
            &mut self.seat.keyboard_focus,
            &mut self.seat.pointer_surface,
        ] {
            if *surface == SurfaceKind::Page {
                *surface = SurfaceKind::None;
            }
        }
        crate::render_scratch::release_large();
    }

    /// Nothing on the page has the focus or is under the pointer.
    pub(crate) fn reset_page_focus(&mut self) {
        self.settings.control_center_nav = Default::default();
        self.settings.preview_widget_state = None;
    }

    /// The size the page is laid out in, never under the least one.
    pub(crate) fn page_canvas_size(&self) -> (u32, u32) {
        let (width, height) = self.page.window().map_or((0, 0), |page| page.size);
        C.canvas_size(width, height)
    }

    /// Draw the page, at most once per picture of the monitor: a window
    /// nobody sees is asked for none.
    pub(crate) fn draw_page(&mut self, qh: &QueueHandle<Self>, reason: RepaintReason) {
        let Some(page) = self.page.window.as_mut() else {
            return;
        };
        let (width, height) = page.size;
        if width == 0 || !page.pace.wants_drawing() {
            return;
        }
        let _scale = niwoe_ui::scale::enter(page.drawing_scale());
        let Some(picture) = self.paint_page((width, height)) else {
            return;
        };
        let blur = GlassShape {
            x: 0,
            y: 0,
            w: width as i32,
            h: height as i32,
            r: 0,
        };
        let Some(page) = self.page.window.as_mut() else {
            return;
        };
        let Some((buffer, canvas)) = page.memory.canvas(&self.shm, width, height) else {
            tracing::warn!("no buffer for the page: {reason:?} {width}x{height}");
            page.pace.reset();
            return;
        };
        canvas.copy_from_slice(&picture);
        self.glass.set(&mut page.glass, std::iter::once(blur));
        let surface = page.window.wl_surface();
        if let Err(error) = buffer.attach_to(surface) {
            tracing::warn!("page buffer not attached: {error}");
            page.pace.reset();
            return;
        }
        let output = Scale::from_steps(page.scale.steps());
        let shown = ui_zoom::current().shown(output, width, height);
        page.scale.apply_part(shown.size, shown.part);
        let scale = niwoe_ui::scale::current();
        let (w, h) = (scale.len(width) as i32, scale.len(height) as i32);
        surface.damage_buffer(0, 0, w, h);
        surface.frame(qh, surface.clone());
        page.window.commit();
    }

    /// The compositor wants the next picture of the window.
    pub(crate) fn page_shown(&mut self, qh: &QueueHandle<Self>) {
        let window = self.page.window.as_mut();
        if window.is_some_and(|page| page.pace.shown()) {
            self.draw_page(qh, RepaintReason::Pointer);
        }
    }

    /// Another text size or scale: draw at once.
    pub(crate) fn rescale_page(&mut self, qh: &QueueHandle<Self>) {
        if let Some(page) = self.page.window.as_mut() {
            page.glass.forget();
            page.pace.reset();
            self.draw_page(qh, RepaintReason::LayerConfigure);
        }
    }

    /// The pointer's shape over the window.
    pub(crate) fn shape_pointer(&mut self, qh: &QueueHandle<Self>, shape: Shape) {
        let (Some(pointer), Some(page)) = (&self.seat.pointer, &self.page.window) else {
            return;
        };
        let serial = page.entered;
        if self.page.cursor.is_none() {
            let shapes = self.page.shapes.as_ref();
            self.page.cursor = shapes.map(|shapes| shapes.get_shape_device(pointer, qh));
        }
        if let Some(cursor) = &self.page.cursor {
            cursor.set_shape(serial, shape);
        }
    }
}

/// The edge at `(x, y)` of a window of `size`, and the pointer's shape.
pub(crate) fn edge_at((x, y): (f64, f64), size: (u32, u32)) -> (Option<ResizeEdge>, Shape) {
    let near = f64::from(Viewer::DEFAULT.edge) / 2.0;
    let side = |v: f64, end: u32| match () {
        _ if v < near => -1,
        _ if v >= f64::from(end) - near => 1,
        _ => 0,
    };
    use ResizeEdge as E;
    match (side(x, size.0), side(y, size.1)) {
        (0, 0) => (None, Shape::Default),
        (0, -1) => (Some(E::Top), Shape::NsResize),
        (0, _) => (Some(E::Bottom), Shape::NsResize),
        (-1, 0) => (Some(E::Left), Shape::EwResize),
        (_, 0) => (Some(E::Right), Shape::EwResize),
        (-1, -1) => (Some(E::TopLeft), Shape::NwseResize),
        (1, 1) => (Some(E::BottomRight), Shape::NwseResize),
        (1, _) => (Some(E::TopRight), Shape::NeswResize),
        _ => (Some(E::BottomLeft), Shape::NeswResize),
    }
}

impl WindowHandler for NiwoeShell {
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, _: &Window) {
        self.close_page();
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        window: &Window,
        configure: WindowConfigure,
        _: u32,
    ) {
        let page = self.page.window.as_mut();
        if let Some(page) = page.filter(|page| page.window == *window) {
            page.configure(&configure);
            self.draw_page(qh, RepaintReason::LayerConfigure);
        }
    }
}

delegate_xdg_shell!(NiwoeShell);
delegate_xdg_window!(NiwoeShell);

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_size_is_the_compositor_s_then_the_own_then_what_fits() {
        let sizes = (1200, 1040);
        assert_eq!(fitting(Some(800), 1920, 1100, sizes), (800, 1040));
        assert_eq!(fitting(None, 1920, 1100, sizes), (1100, 1040));
        assert_eq!(fitting(None, 1920, 0, sizes), (1200, 1040));
        assert_eq!(fitting(None, 1100, 0, sizes), (1068, 1040));
        // Never wider than the monitor, and never nothing.
        assert_eq!(fitting(None, 1000, 0, sizes), (968, 968));
        assert_eq!(fitting(None, 0, 0, sizes), (1200, 1040));
        assert_eq!(fitting(None, 20, 0, sizes), (1, 1));
    }

    #[test]
    fn the_edges_resize_and_the_rest_does_not() {
        let size = (1200, 820);
        assert_eq!(edge_at((600.0, 400.0), size).0, None);
        assert_eq!(edge_at((0.0, 0.0), size).0, Some(ResizeEdge::TopLeft));
        assert_eq!(edge_at((1199.0, 400.0), size).0, Some(ResizeEdge::Right));
        assert_eq!(edge_at((600.0, 819.0), size).0, Some(ResizeEdge::Bottom));
        // The close button is within reach
        let close = 1200.0 - f64::from(niwoe_tokens::WindowBar::DEFAULT.end) - 1.0;
        assert_eq!(edge_at((close, 12.0), size).0, None);
    }
}
