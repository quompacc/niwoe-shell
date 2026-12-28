//! The tool on the compositor: the screens are copied first
//! (wlr-screencopy, with and without the pointer), then each gets an
//! overlay layer surface showing its frozen picture. The screen with the
//! keyboard focus carries the bar. After the photo the surfaces go; the
//! process stays only as long as the picture is offered in the clipboard
//! (wlr-data-control).

use std::sync::Arc;

use tiny_skia::Pixmap;
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols::wp::viewporter::client::{wp_viewport, wp_viewporter};
use wayland_protocols_wlr::data_control::v1::client::zwlr_data_control_manager_v1;
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};
use wayland_protocols_wlr::screencopy::v1::client::{
    zwlr_screencopy_frame_v1, zwlr_screencopy_manager_v1,
};
use xkbcommon::xkb;

use niwoe_ctl::screenshot::Outcome;
use niwoe_screenshot::bar::{Bar, Button};
use niwoe_screenshot::frozen::Frozen;
use niwoe_screenshot::geometry::Rect;
use niwoe_screenshot::magnifier::Magnifier;
use niwoe_screenshot::paint::Ink;
use niwoe_screenshot::picture::Scratch;
use niwoe_screenshot::session::{Session, Target};
use niwoe_screenshot::upright::Turn;

mod capture;
mod dispatch;
mod input;
mod magnify;
mod present;
mod run;
mod shoot;

pub use input::recorder_installed;
pub use run::{run, Options};

/// One copy of a screen in progress.
pub struct Shot {
    pub frame: zwlr_screencopy_frame_v1::ZwlrScreencopyFrameV1,
    pub format: Option<(wl_shm::Format, u32, u32, u32)>,
    pub mapping: Option<niwoe_sys::shm::Mapping>,
    pub buffer: Option<wl_buffer::WlBuffer>,
    pub y_invert: bool,
    /// `Some(true)` when copied, `Some(false)` when it failed.
    pub done: Option<bool>,
}

/// One output and its surface.
pub struct Screen {
    /// The registry name of the output.
    pub name: u32,
    pub output: wl_output::WlOutput,
    /// "DP-1".
    pub connector: String,
    /// Where it lies on the desktop and its size, in logical pixels.
    pub logical: Rect,
    /// Physical per logical pixels.
    pub scale: f64,
    pub turn: Turn,
    pub shots: [Option<Shot>; 2],
    pub frozen: Option<Frozen>,
    pub cover: u8,
    pub surface: Option<wl_surface::WlSurface>,
    pub layer: Option<zwlr_layer_surface_v1::ZwlrLayerSurfaceV1>,
    pub viewport: Option<wp_viewport::WpViewport>,
    pub configured: bool,
    pub needs_render: bool,
    pub frame_pending: bool,
    pub shm: Option<niwoe_sys::shm::Mapping>,
    pub buffer: Option<wl_buffer::WlBuffer>,
    pub picture: Option<Pixmap>,
}

impl Screen {
    pub fn new(name: u32, output: wl_output::WlOutput) -> Screen {
        Screen {
            name,
            output,
            connector: String::new(),
            logical: Rect::default(),
            scale: 1.0,
            turn: Turn::default(),
            shots: [None, None],
            frozen: None,
            cover: 0,
            surface: None,
            layer: None,
            viewport: None,
            configured: false,
            needs_render: false,
            frame_pending: false,
            shm: None,
            buffer: None,
            picture: None,
        }
    }

    /// Take the surface away (after the photo, or when the output goes).
    pub fn hide(&mut self) {
        if let Some(layer) = self.layer.take() {
            layer.destroy();
        }
        if let Some(viewport) = self.viewport.take() {
            viewport.destroy();
        }
        if let Some(surface) = self.surface.take() {
            surface.destroy();
        }
        if let Some(buffer) = self.buffer.take() {
            buffer.destroy();
        }
        self.shm = None;
        self.picture = None;
        self.configured = false;
    }

    /// Logical size as a rectangle at the origin.
    pub fn bounds(&self) -> Rect {
        Rect::new(0, 0, self.logical.w, self.logical.h)
    }
}

/// The picture offered in the clipboard (the source lives in the
/// compositor until it is cancelled).
pub struct Clip {
    pub png: Arc<Vec<u8>>,
}

/// What the pointer does.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Pointer {
    /// The screen (index) and position under it.
    pub at: Option<(usize, f64, f64)>,
    /// The left button is held on the active screen's selection.
    pub dragging: bool,
    pub serial: u32,
}

pub struct App {
    pub compositor: Option<wl_compositor::WlCompositor>,
    pub shm: Option<wl_shm::WlShm>,
    pub seat: Option<wl_seat::WlSeat>,
    pub layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    pub screencopy: Option<zwlr_screencopy_manager_v1::ZwlrScreencopyManagerV1>,
    pub data_control: Option<zwlr_data_control_manager_v1::ZwlrDataControlManagerV1>,
    pub viewporter: Option<wp_viewporter::WpViewporter>,
    pub cursor_shapes: Option<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    pub cursor_device: Option<wp_cursor_shape_device_v1::WpCursorShapeDeviceV1>,
    pub wl_pointer: Option<wl_pointer::WlPointer>,
    pub wl_keyboard: Option<wl_keyboard::WlKeyboard>,
    pub screens: Vec<Screen>,
    /// The screen with the bar.
    pub active: usize,
    pub session: Option<Session>,
    /// The tool is the magnifier: no session, no bar.
    pub magnifier: Option<Magnifier>,
    pub bar: Option<Bar>,
    pub hover: Option<Button>,
    pub pointer: Pointer,
    pub xkb_ctx: xkb::Context,
    pub xkb_state: Option<xkb::State>,
    /// The keyboard was given to the tool; losing it again (a lock took
    /// it) closes the tool.
    pub had_keyboard: bool,
    /// It left a surface of the tool and has not come to another one yet.
    pub keyboard_lost: bool,
    pub ink: Ink,
    pub light: bool,
    pub style: niwoe_scene::Style,
    pub screen_label: String,
    pub scratch: Scratch,
    /// The target the user wants, also while a screen without windows can
    /// not offer it.
    pub wanted: Target,
    pub video_available: bool,
    /// Another program wants to see something; the user chooses what.
    pub share: bool,
    /// What the compositor calls its windows when they are shared.
    pub shared_names: Vec<String>,
    pub niri: Niri,
    pub outcome: Option<Outcome>,
    pub clip: Option<Clip>,
    /// The tool is done (shown nothing more); the loop ends once the
    /// clipboard is no longer ours.
    pub finished: bool,
    pub fatal: Option<String>,
}

/// What niri told about windows and screens when the tool opened.
#[derive(Default)]
pub struct Niri {
    pub outputs: Vec<niwoe_niri::Output>,
    pub focused: Option<String>,
    pub windows: Vec<niwoe_niri::Window>,
    pub workspaces: Vec<niwoe_niri::Workspace>,
    /// The gap between windows and the focus ring's colour, to find the
    /// tiled windows (`tiled`).
    pub gap: f64,
    pub ring: Option<[u8; 3]>,
}

impl Niri {
    pub fn load() -> Niri {
        let Ok(path) = niwoe_niri::socket_path() else {
            tracing::warn!("no niri socket: no windows, sizes from the copies");
            return Niri::default();
        };
        Niri {
            outputs: niwoe_niri::outputs(&path)
                .inspect_err(|e| tracing::warn!("niri outputs: {e}"))
                .unwrap_or_default(),
            focused: niwoe_niri::focused_output(&path)
                .ok()
                .flatten()
                .map(|o| o.name),
            windows: niwoe_niri::windows(&path)
                .inspect_err(|e| tracing::warn!("niri windows: {e}"))
                .unwrap_or_default(),
            workspaces: niwoe_niri::workspaces(&path).unwrap_or_default(),
            gap: niwoe_niri::config::config_dir()
                .and_then(|dir| std::fs::read_to_string(dir.join("config.kdl")).ok())
                .map_or(16.0, |text| niwoe_screenshot::tiled::gap_from_config(&text)),
            ring: niwoe_screenshot::tiled::ring_from_appearance(
                &niwoe_niri::config::read_generated("appearance"),
            ),
        }
    }
}
