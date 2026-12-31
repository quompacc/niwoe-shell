// Wayland side of the polkit agent. Raw wayland-client + wlr-layer-shell,
// modelled on niwoe-lock (single layer surface, tiny-skia render, xkb
// keyboard) but with the surface created on demand instead of always-on,
// and driven by polkit BeginAuthentication requests instead of a session
// lock.
//
// We deliberately do NOT use smithay-client-toolkit here: niwoe-lock's
// raw dispatch idiom is a smaller surface area and matches the rest of
// the codebase.

use std::collections::VecDeque;
use std::os::unix::io::AsRawFd;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use niwoe_config::{NiwoeConfig, ThemeConfig, ThemeManager};
use smithay_client_toolkit::reexports::calloop::channel as cchannel;
use tracing::{debug, info, warn};
use wayland_client::{
    delegate_noop,
    protocol::{
        wl_buffer, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_region, wl_registry,
        wl_seat, wl_shm, wl_shm_pool, wl_surface,
    },
    Connection, Dispatch, EventQueue, Proxy, QueueHandle, WEnum,
};
use wayland_protocols::ext::background_effect::v1::client::{
    ext_background_effect_manager_v1::{self, Capability, ExtBackgroundEffectManagerV1},
    ext_background_effect_surface_v1::ExtBackgroundEffectSurfaceV1,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use wayland_protocols_wlr::layer_shell::v1::client::{zwlr_layer_shell_v1, zwlr_layer_surface_v1};
use xkbcommon::xkb;
use zeroize::Zeroizing;

use crate::ask::{typed, Answer, Kind, Question, Typed};
use crate::dbus::{AuthRequest, Identity, Outcome};
use crate::ui;
use niwoe_i18n::t;
use niwoe_sys::{
    hidpi::{ScaleHandler, ScaleManager, SurfaceScale},
    password,
};

pub struct PamResult {
    pub cookie: String,
    pub said: Said,
}

/// What an attempt says, in the order it happens.
pub enum Said {
    /// A YubiKey waits to be touched.
    Touch,
    /// It was not: the password is asked for.
    Password,
    Done(bool),
}

/// Another program's question: the answer goes to it, not to PAM.
pub struct Asked {
    kind: Kind,
    /// A new password, typed once so far.
    first: Option<Zeroizing<String>>,
    /// Dropped unanswered it means no.
    reply: tokio::sync::oneshot::Sender<Answer>,
}

/// What waits behind the open dialog.
enum Waiting {
    Auth(AuthRequest),
    Ask(Question),
}

impl Waiting {
    fn id(&self) -> &str {
        match self {
            Waiting::Auth(req) => &req.cookie,
            Waiting::Ask(question) => &question.id,
        }
    }

    fn given_up(&self) -> bool {
        match self {
            Waiting::Auth(req) => req.reply.is_closed(),
            Waiting::Ask(question) => question.reply.is_closed(),
        }
    }
}

pub struct ActiveAuth {
    /// Logged instead of the cookie, which is a secret for the request.
    pub action_id: String,
    /// The action in a few words ("Minen installieren").
    pub title: String,
    /// The sentence below the title, wrapped to the dialog once.
    pub message: Vec<String>,
    /// Whose password it is.
    pub subline: String,
    pub cookie: String,
    pub identity: Identity,
    pub password: Zeroizing<String>,
    pub status: ui::Status,
    /// A YubiKey waits to be touched.
    pub touch: bool,
    /// An attempt runs already and takes the password here.
    pub answer: Option<mpsc::Sender<Zeroizing<String>>>,
    pub retries: u32,
    /// When the first frame was committed; keys before then plus
    /// [`KEY_GRACE`] are dropped.
    pub shown_at: Option<Instant>,
    pub reply: Option<tokio::sync::oneshot::Sender<Outcome>>,
    /// Set when it is not polkit who asks.
    pub asked: Option<Asked>,
    /// What the dialog says about a refused password.
    pub wrong: String,
}

pub struct AppState {
    pub running: bool,
    pub theme: ThemeConfig,

    // Wayland globals (set in registry dispatch)
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    seat: Option<wl_seat::WlSeat>,
    layer_shell: Option<zwlr_layer_shell_v1::ZwlrLayerShellV1>,
    scales: ScaleManager,
    /// Blur behind the glass, and whether the compositor does it.
    effects: Option<ExtBackgroundEffectManagerV1>,
    blur: bool,

    mouse: Mouse,

    // Keyboard
    xkb_ctx: xkb::Context,
    xkb_state: Option<xkb::State>,

    // Active popup
    active: Option<ActiveAuth>,
    popup: Option<PopupSurface>,
    /// Requests that arrived while a dialog was open, oldest first.
    queued: VecDeque<Waiting>,

    // PAM result channel
    pub pam_tx: cchannel::Sender<PamResult>,
}

struct PopupSurface {
    surface: wl_surface::WlSurface,
    layer_surface: zwlr_layer_surface_v1::ZwlrLayerSurfaceV1,
    scale: SurfaceScale,
    effect: Option<ExtBackgroundEffectSurfaceV1>,
    /// The user's text size.
    zoom: niwoe_ui::Zoom,
    /// Logical, divided by `zoom`.
    width: u32,
    height: u32,
    configured: bool,
    shm: Option<niwoe_sys::shm::Mapping>,
    buffer: Option<wl_buffer::WlBuffer>,
}

/// Requests waiting behind the open dialog at most; more are declined.
const MAX_QUEUED: usize = 8;
/// How long after the dialog appears key input is ignored.
const KEY_GRACE: Duration = Duration::from_millis(400);

include!("wayland/state.rs");
include!("wayland/dispatch.rs");
include!("wayland/pointer.rs");

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keys_are_ignored_until_the_grace_period_has_passed() {
        let shown = Instant::now();
        assert!(!accepts_keys(None, shown));
        assert!(!accepts_keys(Some(shown), shown));
        assert!(!accepts_keys(
            Some(shown),
            shown + KEY_GRACE - Duration::from_millis(1)
        ));
        assert!(accepts_keys(Some(shown), shown + KEY_GRACE));
    }
}
