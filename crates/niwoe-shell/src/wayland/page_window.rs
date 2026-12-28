//! The windows of the settings and the store: program windows like the file
//! manager's, with the head they are moved by. The shell draws them itself, so
//! the pages show the shell's state without asking another process.
//!
//! Each of the two has its own window with its own focus.

use std::ops::{Index, IndexMut};

use smithay_client_toolkit::reexports::csd_frame::{WindowManagerCapabilities, WindowState};
use smithay_client_toolkit::seat::pointer::cursor_shape::CursorShapeManager;
use smithay_client_toolkit::shell::xdg::window::{
    Window, WindowConfigure, WindowDecorations, WindowHandler,
};
use smithay_client_toolkit::shell::xdg::XdgShell;
use smithay_client_toolkit::shell::WaylandSurface;
use smithay_client_toolkit::{delegate_xdg_shell, delegate_xdg_window};
use wayland_client::protocol::wl_surface::WlSurface;
use wayland_client::{globals::GlobalList, Connection, QueueHandle};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::{
    Shape, WpCursorShapeDeviceV1,
};
use wayland_protocols::xdg::shell::client::xdg_toplevel::ResizeEdge;

use niwoe_client::window::Presses;
use niwoe_i18n::t;
use niwoe_sys::hidpi::SurfaceScale;
use niwoe_tokens::{ControlCenter, FileDialog, Viewer};
use niwoe_ui::scale::Scale;
use niwoe_ui::window::{Button, Buttons};

use super::frame_pace::FramePace;
use super::glass::{GlassShape, GlassSurface, Input};
use super::{CommitReason, NiwoeShell, RepaintReason, SurfaceKind};
use crate::control_center::{Area, Navigation};
use crate::surface_memory::{Reuse, SurfaceMemory};
use crate::ui_zoom;

const C: ControlCenter = ControlCenter::DEFAULT;

/// What opens the windows, and what each of them shows.
pub(crate) struct PageUi {
    shell: XdgShell,
    shapes: Option<CursorShapeManager>,
    /// The pointer's shape, for the edges that resize.
    cursor: Option<WpCursorShapeDeviceV1>,
    pub(crate) settings: PageState,
    pub(crate) store: PageState,
}

/// One of the two, open or not.
#[derive(Default)]
pub(crate) struct PageState {
    window: Option<PageWindow>,
    /// Where the keyboard is on the page.
    pub(crate) nav: Navigation,
    /// The control under the pointer.
    pub(crate) touch: Option<(niwoe_ui::WidgetPath, niwoe_ui::WidgetState)>,
}

impl PageState {
    pub(crate) fn is_open(&self) -> bool {
        self.window.is_some()
    }

    /// The buttons its window has.
    pub(crate) fn buttons(&self) -> Buttons {
        self.window()
            .map_or_else(Buttons::default, |page| page.buttons)
    }

    pub(crate) fn window(&self) -> Option<&PageWindow> {
        self.window.as_ref()
    }

    pub(crate) fn window_mut(&mut self) -> Option<&mut PageWindow> {
        self.window.as_mut()
    }

    /// Nothing on the page has the focus or is under the pointer.
    pub(crate) fn reset_focus(&mut self) {
        (self.nav, self.touch) = Default::default();
    }

    /// The size the page is laid out in, never under the least one.
    pub(crate) fn canvas_size(&self) -> (u32, u32) {
        let (width, height) = self.window().map_or((0, 0), |page| page.size);
        C.canvas_size(width, height)
    }
}

impl Index<Area> for PageUi {
    type Output = PageState;

    fn index(&self, area: Area) -> &PageState {
        match area {
            Area::Settings => &self.settings,
            Area::Store => &self.store,
        }
    }
}

impl IndexMut<Area> for PageUi {
    fn index_mut(&mut self, area: Area) -> &mut PageState {
        match area {
            Area::Settings => &mut self.settings,
            Area::Store => &mut self.store,
        }
    }
}

impl PageUi {
    pub(crate) fn bind(globals: &GlobalList, qh: &QueueHandle<NiwoeShell>) -> Self {
        Self {
            shell: XdgShell::bind(globals, qh).expect("xdg shell is not available"),
            shapes: CursorShapeManager::bind(globals, qh).ok(),
            cursor: None,
            settings: PageState::default(),
            store: PageState::default(),
        }
    }

    /// Whose window `surface` is.
    pub(crate) fn area_of(&self, surface: &WlSurface) -> Option<Area> {
        Area::ALL.into_iter().find(|area| {
            let window = self[*area].window();
            window.is_some_and(|page| page.window.wl_surface() == surface)
        })
    }

    /// The pointer went, and the way to shape it.
    pub(crate) fn forget_pointer(&mut self) {
        if let Some(cursor) = self.cursor.take() {
            cursor.destroy();
        }
    }
}

pub(crate) struct PageWindow {
    pub(crate) buttons: Buttons,
    /// Those on its head.
    pub(crate) presses: Presses,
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

    /// The edge at `at` that resizes, and the pointer's shape there.
    pub(crate) fn edge_at(&self, at: (f64, f64)) -> (Option<ResizeEdge>, Shape) {
        match self.buttons.free() {
            true => edge_at(at, self.size),
            false => (None, Shape::Default),
        }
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
        let can = configure.capabilities;
        self.buttons = Buttons {
            minimize: can.contains(WindowManagerCapabilities::MINIMIZE),
            fill: can.contains(WindowManagerCapabilities::MAXIMIZE),
            filled: configure.is_maximized(),
            whole: configure.is_fullscreen(),
        };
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

/// The window's app id and title.
fn name(area: Area) -> (&'static str, &'static str) {
    match area {
        Area::Settings => ("org.niwoe.Settings", t!("Settings")),
        Area::Store => ("org.niwoe.Store", t!("Store")),
    }
}

impl NiwoeShell {
    /// Whether the settings or the store are open.
    pub(crate) fn page_open(&self) -> bool {
        self.page.settings.is_open() || self.page.store.is_open()
    }

    /// The one of the two that has the keys.
    pub(crate) fn focused_page(&self) -> Option<Area> {
        match self.seat.keyboard_focus {
            SurfaceKind::Page(area) if !self.launcher.state.open => Some(area),
            _ => None,
        }
    }

    /// Open the window for the page chosen, or bring it to the front.
    pub(crate) fn show_page(&mut self, qh: &QueueHandle<Self>, area: Area) {
        self.close_popups_for_window(qh);
        if !self.page[area].is_open() {
            // The pages list programs; new ones may have come.
            self.warm_launcher_icons();
            self.request_launcher_apps_refresh();
            self.page[area].window = Some(self.create_page_window(qh, area));
        } else if self.focused_page() != Some(area) {
            self.raise_page(area);
        }
        self.draw_page(qh, area, RepaintReason::Pointer);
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
            buttons: Buttons::default(),
            presses: Presses::default(),
            memory: SurfaceMemory::new(Reuse::DoubleBuffer),
            size: (0, 0),
            own: (0, 0),
            pace: FramePace::default(),
            edge: None,
            entered: 0,
        };
        let (id, title) = name(area);
        page.window.set_app_id(id);
        page.window.set_title(title);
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

    fn raise_page(&self, area: Area) {
        let id = Some(name(area).0);
        let windows = &self.compositor.windows;
        if let Some(window) = windows.iter().find(|w| w.app_id.as_deref() == id) {
            self.niri_focus_window(&window.id);
        }
    }

    pub(crate) fn press_page_button(&mut self, area: Area, button: Button) {
        let Some(page) = self.page[area].window() else {
            return;
        };
        match button {
            Button::Minimize => page.window.set_minimized(),
            Button::Fill if page.buttons.filled => page.window.unset_maximized(),
            Button::Fill => page.window.set_maximized(),
            Button::Close => self.close_page(area),
        }
    }

    /// Close the window; its pages start anew when it opens again.
    pub(crate) fn close_page(&mut self, area: Area) {
        self.page[area] = PageState::default();
        if area == Area::Settings {
            self.settings.pinned_adding = false;
            self.settings.volume_drag = None;
            self.settings.panel_drag = None;
            self.settings.display_pages = Default::default();
            self.close_workspace_details();
        }
        for surface in [
            &mut self.seat.keyboard_focus,
            &mut self.seat.pointer_surface,
        ] {
            if *surface == SurfaceKind::Page(area) {
                *surface = SurfaceKind::None;
            }
        }
        crate::render_scratch::release_large();
    }

    pub(crate) fn draw_settings(&mut self, qh: &QueueHandle<Self>, reason: RepaintReason) {
        self.draw_page(qh, Area::Settings, reason);
    }

    pub(crate) fn draw_store(&mut self, qh: &QueueHandle<Self>, reason: RepaintReason) {
        self.draw_page(qh, Area::Store, reason);
    }

    /// Something both show has changed.
    pub(crate) fn draw_pages(&mut self, qh: &QueueHandle<Self>, reason: RepaintReason) {
        for area in Area::ALL {
            self.draw_page(qh, area, reason);
        }
    }

    /// Draw the page, at most once per picture of the monitor: a window
    /// nobody sees is asked for none.
    pub(crate) fn draw_page(&mut self, qh: &QueueHandle<Self>, area: Area, reason: RepaintReason) {
        let Some(page) = self.page[area].window_mut() else {
            return;
        };
        let (width, height) = page.size;
        if width == 0 || !page.pace.wants_drawing() {
            return;
        }
        let _scale = niwoe_ui::scale::enter(page.drawing_scale());
        let Some(picture) = self.paint_page(area, (width, height)) else {
            return;
        };
        let blur = GlassShape {
            x: 0,
            y: 0,
            w: width as i32,
            h: height as i32,
            r: 0,
        };
        let Some(page) = self.page[area].window_mut() else {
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
    pub(crate) fn page_shown(&mut self, qh: &QueueHandle<Self>, area: Area) {
        let window = self.page[area].window_mut();
        if window.is_some_and(|page| page.pace.shown()) {
            self.draw_page(qh, area, RepaintReason::Pointer);
        }
    }

    /// Another text size or scale: draw at once.
    pub(crate) fn rescale_page(&mut self, qh: &QueueHandle<Self>, area: Area) {
        if let Some(page) = self.page[area].window_mut() {
            page.glass.forget();
            page.pace.reset();
            self.draw_page(qh, area, RepaintReason::LayerConfigure);
        }
    }

    /// The pointer's shape over the window.
    pub(crate) fn shape_pointer(&mut self, qh: &QueueHandle<Self>, area: Area, shape: Shape) {
        let (Some(pointer), Some(page)) = (&self.seat.pointer, self.page[area].window()) else {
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
fn edge_at((x, y): (f64, f64), size: (u32, u32)) -> (Option<ResizeEdge>, Shape) {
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
    fn request_close(&mut self, _: &Connection, _: &QueueHandle<Self>, window: &Window) {
        if let Some(area) = self.page.area_of(window.wl_surface()) {
            self.close_page(area);
        }
    }

    fn configure(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        window: &Window,
        configure: WindowConfigure,
        _: u32,
    ) {
        let Some(area) = self.page.area_of(window.wl_surface()) else {
            return;
        };
        if let Some(page) = self.page[area].window_mut() {
            page.configure(&configure);
            self.draw_page(qh, area, RepaintReason::LayerConfigure);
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
