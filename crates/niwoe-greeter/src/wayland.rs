//! The login on the compositor: one layer-shell surface per output, on the
//! overlay layer, anchored to every edge and with exclusive keyboard focus
//! (the same kind of surface as the polkit agent's; a greeter is not a
//! lock, ext-session-lock is not used). Every output shows the background
//! and the wordmark; the first one also clock, card and footer.

use std::time::Instant;

use tiny_skia::Pixmap;
use wayland_client::protocol::{
    wl_buffer, wl_compositor, wl_output, wl_pointer, wl_seat, wl_shm, wl_surface,
};
use wayland_client::{Proxy, QueueHandle};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};
use xkbcommon::xkb;

use crate::flow::{self, Flow, Phase};
use crate::greetd::Client;
use crate::picture::Marks;
use crate::transition::Transition;
use crate::users::Memory;
use crate::view::View;
use niwoe_scene::{clock, Style};
use niwoe_sys::hidpi::{ScaleManager, SurfaceScale};

mod dispatch;
mod render;

pub use render::{apply_look, render_dirty};

/// One output's surface and pictures.
pub struct Screen {
    /// The registry name of the output.
    pub name: u32,
    pub output: wl_output::WlOutput,
    pub surface: wl_surface::WlSurface,
    pub layer: zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    pub scale: SurfaceScale,
    /// Logical.
    pub width: u32,
    pub height: u32,
    pub configured: bool,
    pub needs_render: bool,
    /// A frame callback is out; the next frame of the move waits for it.
    pub frame_pending: bool,
    pub boot_shown: bool,
    /// The blurred, veiled wallpaper (with the card's shadow on the first
    /// screen), at this size.
    pub background: Option<Pixmap>,
    /// The wordmark for this screen.
    pub marks: Option<Marks>,
    /// The finished picture before it goes into the shm buffer.
    pub picture: Option<Pixmap>,
    /// Clock, card and footer on transparent, only during the move.
    pub layer_picture: Option<Pixmap>,
    /// The [`AppState::content_generation`] the layer was drawn for.
    pub layer_generation: u64,
    pub cover: u8,
    pub shm: Option<niwoe_sys::shm::Mapping>,
    pub buffer: Option<wl_buffer::WlBuffer>,
}

impl Screen {
    pub fn has_background(&self) -> bool {
        self.background
            .as_ref()
            .is_some_and(|bg| (bg.width(), bg.height()) == self.pixels())
    }

    pub fn scale(&self) -> niwoe_ui::Scale {
        niwoe_ui::Scale::from_steps(self.scale.steps())
    }

    /// The buffer's size.
    pub fn pixels(&self) -> (u32, u32) {
        let scale = self.scale();
        (scale.len(self.width), scale.len(self.height))
    }

    fn destroy(self) {
        drop(self.scale);
        self.layer.destroy();
        self.surface.destroy();
        if let Some(buffer) = self.buffer {
            buffer.destroy();
        }
        if self.output.version() >= 3 {
            self.output.release();
        }
    }
}

/// How the login talks to greetd.
pub enum Backend {
    /// The connection, made again after it broke.
    Greetd {
        socket: std::path::PathBuf,
        client: Option<Client>,
    },
    /// No greetd: nobody is logged in, nothing is switched off.
    Preview,
}

/// Why the login ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Exit {
    /// greetd starts the session once the greeter's compositor is gone.
    Session,
    /// The compositor went away.
    Compositor,
    /// Drawing is impossible (no shared memory).
    Failed,
    /// Esc in the preview.
    Closed,
}

pub struct AppState {
    pub exit: Option<Exit>,
    pub compositor: Option<wl_compositor::WlCompositor>,
    pub shm: Option<wl_shm::WlShm>,
    pub scales: ScaleManager,
    pub seat: Option<wl_seat::WlSeat>,
    pub layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    pub cursor_shapes: Option<wp_cursor_shape_manager_v1::WpCursorShapeManagerV1>,
    pub cursor_device: Option<wp_cursor_shape_device_v1::WpCursorShapeDeviceV1>,
    pub pointer: Option<wl_pointer::WlPointer>,
    /// The surface under the pointer.
    pub pointer_on: Option<wl_surface::WlSurface>,
    /// The pointer has moved since the login started.
    pub cursor_moved: bool,
    /// The enter serial while the cursor is hidden until the first move.
    pub cursor_hidden: Option<u32>,
    /// Every global was announced: surfaces can be made.
    pub globals_known: bool,
    /// Outputs announced before that.
    pub pending_outputs: Vec<(u32, wl_output::WlOutput)>,
    /// The first screen carries the card.
    pub screens: Vec<Screen>,
    pub xkb_ctx: xkb::Context,
    pub xkb_state: Option<xkb::State>,
    pub layout: String,
    pub view: View,
    pub flow: Flow,
    /// The command that starts the session, without the choice.
    pub start: Vec<String>,
    pub backend: Backend,
    /// When greetd must have answered the request that is out.
    pub deadline: Option<Instant>,
    pub memory: Memory,
    pub style: Style,
    /// The system's look, under every user's.
    pub system_look: crate::config::Look,
    /// The uid of each user of the view, in its order.
    pub uids: Vec<u32>,
    /// Makes the backgrounds of a look off the event loop.
    pub worker: crate::look::Worker,
    /// The worker generation the screens show.
    pub shown_generation: u64,
    pub clock: Option<clock::Now>,
    pub transition: Transition,
    /// Counts every change of clock, card or footer, so the move's layer
    /// is drawn again only when its content changed.
    pub content_generation: u64,
}

impl AppState {
    /// Clock, card or footer changed: draw the screen with the card again.
    pub fn content_changed(&mut self) {
        self.content_generation += 1;
        if let Some(first) = self.screens.first_mut() {
            first.needs_render = true;
        }
    }

    /// The uid of the user on the card.
    pub fn selected_uid(&self) -> Option<u32> {
        self.uids.get(self.view.user).copied()
    }

    /// Another user is on the card: make that user's look.
    pub fn user_changed(&mut self) {
        self.worker.next_generation();
    }

    pub fn mark_all_dirty(&mut self) {
        self.content_generation += 1;
        for screen in &mut self.screens {
            screen.needs_render = true;
        }
    }

    /// Set the deadline for greetd's answer after a request went out.
    pub fn arm_deadline(&mut self) {
        self.deadline = match self.flow.phase() {
            Phase::Waiting(pending) => Some(Instant::now() + flow::timeout(pending)),
            _ => None,
        };
    }

    /// A layer surface on `output`, configured by the compositor before
    /// the first picture.
    pub fn add_screen(&mut self, name: u32, output: wl_output::WlOutput, qh: &QueueHandle<Self>) {
        let globals = self.compositor.as_ref().zip(self.layer_shell.as_ref());
        let Some((compositor, layer_shell)) = globals.filter(|_| self.globals_known) else {
            self.pending_outputs.push((name, output));
            return;
        };
        let surface = compositor.create_surface(qh, ());
        let layer = layer_shell.get_layer_surface(
            &surface,
            Some(&output),
            zwlr_layer_shell_v1::Layer::Overlay,
            "niwoe-greeter".to_string(),
            qh,
            name,
        );
        use zwlr_layer_surface_v1::{Anchor, KeyboardInteractivity};
        layer.set_anchor(Anchor::Top | Anchor::Bottom | Anchor::Left | Anchor::Right);
        layer.set_exclusive_zone(-1);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        layer.set_size(0, 0);
        surface.commit();
        let scale = self.scales.surface(&surface, qh);
        self.screens.push(Screen {
            scale,
            marks: None,
            name,
            output,
            surface,
            layer,
            width: 0,
            height: 0,
            configured: false,
            needs_render: false,
            frame_pending: false,
            boot_shown: false,
            background: None,
            picture: None,
            layer_picture: None,
            layer_generation: 0,
            cover: 0,
            shm: None,
            buffer: None,
        });
        tracing::info!(output = name, "login surface created");
    }

    /// An output went away: drop its surface. When the first screen goes,
    /// the next one takes the card.
    pub fn remove_output(&mut self, name: u32) {
        self.pending_outputs.retain(|(n, _)| *n != name);
        let Some(i) = self.screens.iter().position(|s| s.name == name) else {
            return;
        };
        let screen = self.screens.remove(i);
        tracing::info!(output = name, "output removed");
        screen.destroy();
        if i == 0 {
            if let Some(first) = self.screens.first_mut() {
                // Its background has no card shadow yet.
                first.background = None;
            }
            self.mark_all_dirty();
        }
    }
}
