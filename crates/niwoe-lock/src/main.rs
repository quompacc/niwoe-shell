mod auth;
mod detach;
mod guard;
mod scene;
mod wake;

use niwoe_scene::{backdrop, clock, keymap, layout_name};
use niwoe_sys::{
    hidpi::{ScaleHandler, ScaleManager, SurfaceScale},
    password,
};
use scene::Status as LockStatus;

use wake::Wake;

use std::os::unix::io::AsRawFd;
use std::sync::mpsc;

use tiny_skia::Pixmap;
use wayland_client::{
    delegate_noop,
    protocol::{
        wl_buffer, wl_compositor, wl_keyboard, wl_output, wl_pointer, wl_registry, wl_seat, wl_shm,
        wl_shm_pool, wl_surface,
    },
    Connection, Dispatch, Proxy, QueueHandle, WEnum,
};
use wayland_protocols::ext::session_lock::v1::client::{
    ext_session_lock_manager_v1, ext_session_lock_surface_v1, ext_session_lock_v1,
};
use wayland_protocols::wp::cursor_shape::v1::client::{
    wp_cursor_shape_device_v1, wp_cursor_shape_manager_v1,
};
use xkbcommon::xkb;
use zeroize::Zeroizing;

/// The lock screen's colours and radii from the user's theme (same source
/// as the shell), or the built-in default when none can be read, and the
/// theme's UI font.
fn load_style() -> (scene::Style, String, u32) {
    let config = niwoe_config::NiwoeConfig::load();
    config.apply();
    let access = config.general.access;
    let (style, font) = scene::Style::load_with_font(&config.general.theme, access);
    (style, font, access.text_percent)
}

// ── Wayland state ─────────────────────────────────────────────────────────────

struct LockSurface {
    /// The registry name of the output, to find the surface when the output goes.
    output_name: u32,
    output: wl_output::WlOutput,
    surface: wl_surface::WlSurface,
    lock_surface: ext_session_lock_surface_v1::ExtSessionLockSurfaceV1,
    scale: SurfaceScale,
    /// The user's text size, as far as this output has room for it.
    zoom: niwoe_ui::Zoom,
    /// The size the compositor asked for; the surface must have exactly it.
    given: (u32, u32),
    /// Logical, divided by `zoom`.
    width: u32,
    height: u32,
    configured: bool,
    needs_render: bool,
    /// The blurred wallpaper with the card's shadow, at this size.
    background: Option<Pixmap>,
    /// The finished picture, before it goes into the shm buffer.
    picture: Option<Pixmap>,
    /// The glass card's tint cover over this background.
    cover: u8,
    shm: Option<niwoe_sys::shm::Mapping>,
    buffer: Option<wl_buffer::WlBuffer>,
}

impl LockSurface {
    /// The compositor keeps what it still shows; without `destroy` every
    /// new size would leave a whole picture behind.
    fn drop_buffer(&mut self) {
        self.shm = None;
        if let Some(buffer) = self.buffer.take() {
            buffer.destroy();
        }
    }

    /// Whether the blurred background for the current size is built.
    fn has_background(&self) -> bool {
        self.background
            .as_ref()
            .is_some_and(|bg| (bg.width(), bg.height()) == self.pixels())
    }

    fn scale(&self) -> niwoe_ui::Scale {
        self.zoom.drawing(self.output_scale())
    }

    fn output_scale(&self) -> niwoe_ui::Scale {
        niwoe_ui::Scale::from_steps(self.scale.steps())
    }

    /// The buffer's size.
    fn pixels(&self) -> (u32, u32) {
        let scale = self.scale();
        (scale.len(self.width), scale.len(self.height))
    }
}

// Safety: AppState stays on a single thread
unsafe impl Send for AppState {}

struct AppState {
    running: bool,
    compositor: Option<wl_compositor::WlCompositor>,
    shm: Option<wl_shm::WlShm>,
    scales: ScaleManager,
    seat: Option<wl_seat::WlSeat>,
    /// One only: with two, every key would arrive twice and no password fit.
    keyboard: Option<wl_keyboard::WlKeyboard>,
    mouse: Mouse,
    lock_manager: Option<ext_session_lock_manager_v1::ExtSessionLockManagerV1>,
    lock: Option<ext_session_lock_v1::ExtSessionLockV1>,
    session_locked: bool,
    finished: bool,
    /// The compositor refused the lock: another one is active.
    refused: bool,
    /// Outputs announced before the lock exists, with their registry names.
    pending_outputs: Vec<(u32, wl_output::WlOutput)>,
    lock_surfaces: Vec<LockSurface>,
    xkb_ctx: xkb::Context,
    xkb_state: Option<xkb::State>,
    password: Zeroizing<String>,
    /// The login name, for PAM.
    username: String,
    /// The full name on the card.
    shown_name: String,
    status: LockStatus,
    auth_rx: Option<mpsc::Receiver<bool>>,
    /// Written by the PAM thread when it is done, so the main loop can sleep
    /// on it instead of polling the channel.
    auth_wake: Wake,
    style: scene::Style,
    /// The user's text size.
    text_percent: u32,
    source: backdrop::Source,
    clock: Option<clock::Now>,
    caps_lock: bool,
    /// The keyboard layout's name.
    layout: String,
    /// Network link and power source, read at start and on the minute tick.
    link: Option<niwoe_sysfs::Link>,
    power: String,
}

impl AppState {
    fn mark_all_dirty(&mut self) {
        for ls in &mut self.lock_surfaces {
            ls.needs_render = true;
        }
    }

    /// An output went away: drop its lock surface and buffer. The session
    /// stays locked; the other outputs keep theirs.
    fn remove_output(&mut self, name: u32) {
        self.pending_outputs.retain(|(n, _)| *n != name);
        let Some(i) = self
            .lock_surfaces
            .iter()
            .position(|ls| ls.output_name == name)
        else {
            return;
        };
        let ls = self.lock_surfaces.remove(i);
        tracing::info!(output = name, "output removed while locked");
        drop(ls.scale);
        ls.lock_surface.destroy();
        ls.surface.destroy();
        if let Some(buffer) = ls.buffer {
            buffer.destroy();
        }
        drop(ls.shm);
        if ls.output.version() >= 3 {
            ls.output.release();
        }
    }
}

// ── Registry dispatch: bind globals ──────────────────────────────────────────

impl Dispatch<wl_registry::WlRegistry, ()> for AppState {
    fn event(
        state: &mut Self,
        registry: &wl_registry::WlRegistry,
        event: wl_registry::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_registry::Event::GlobalRemove { name } = event {
            state.remove_output(name);
            return;
        }
        if let wl_registry::Event::Global {
            name,
            interface,
            version,
        } = event
        {
            match interface.as_str() {
                "wl_compositor" => {
                    state.compositor = Some(registry.bind::<wl_compositor::WlCompositor, _, _>(
                        name,
                        version.min(5),
                        qh,
                        (),
                    ));
                }
                "wl_shm" => {
                    state.shm = Some(registry.bind::<wl_shm::WlShm, _, _>(name, 1, qh, ()));
                }
                "wl_seat" => {
                    state.seat =
                        Some(registry.bind::<wl_seat::WlSeat, _, _>(name, version.min(7), qh, ()));
                }
                "wl_output" => {
                    let output =
                        registry.bind::<wl_output::WlOutput, _, _>(name, version.min(3), qh, ());
                    // Every output must show the lock, including one plugged
                    // in while the session is locked.
                    if state.lock.is_some() {
                        tracing::info!(output = name, "output added while locked");
                        create_lock_surface(state, name, output, qh);
                    } else {
                        state.pending_outputs.push((name, output));
                    }
                }
                "ext_session_lock_manager_v1" => {
                    state.lock_manager = Some(
                        registry
                            .bind::<ext_session_lock_manager_v1::ExtSessionLockManagerV1, _, _>(
                                name,
                                1,
                                qh,
                                (),
                            ),
                    );
                }
                "wp_cursor_shape_manager_v1" => {
                    state.mouse.shapes = Some(registry.bind(name, 1, qh, ()));
                }
                other => state.scales.global(registry, name, other, qh),
            }
        }
    }
}

impl ScaleHandler for AppState {
    fn surface_scale_changed(&mut self, _: &QueueHandle<Self>, surface: &wl_surface::WlSurface) {
        // Drawn with the first configure, or again if that came before.
        let mut all = self.lock_surfaces.iter_mut();
        if let Some(ls) = all.find(|ls| ls.surface == *surface && ls.configured) {
            ls.needs_render = true;
        }
    }
}

niwoe_sys::delegate_hidpi!(AppState);

// ── Output events (mostly ignore; size comes from lock surface configure) ────

impl Dispatch<wl_output::WlOutput, ()> for AppState {
    fn event(
        _state: &mut Self,
        _output: &wl_output::WlOutput,
        _event: wl_output::Event,
        _: &(),
        _: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
    }
}

// ── Seat / Keyboard ───────────────────────────────────────────────────────────

impl Dispatch<wl_seat::WlSeat, ()> for AppState {
    fn event(
        state: &mut Self,
        seat: &wl_seat::WlSeat,
        event: wl_seat::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        if let wl_seat::Event::Capabilities {
            capabilities: WEnum::Value(caps),
        } = event
        {
            let mouse = caps.contains(wl_seat::Capability::Pointer);
            state.mouse.capability(seat, mouse, qh);
            // Comes again whenever any device is added or removed.
            if !caps.contains(wl_seat::Capability::Keyboard) {
                if let Some(keyboard) = state.keyboard.take() {
                    if keyboard.version() >= 3 {
                        keyboard.release();
                    }
                }
            } else if state.keyboard.is_none() {
                state.keyboard = Some(seat.get_keyboard(qh, ()));
            }
        }
    }
}

impl Dispatch<wl_keyboard::WlKeyboard, ()> for AppState {
    fn event(
        state: &mut Self,
        _kbd: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        _qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap {
                format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
                fd,
                size,
            } => {
                if let Some(keymap) = keymap::from_fd(&state.xkb_ctx, &fd, size) {
                    state.layout = layout_name::localized(keymap.layout_get_name(0));
                    state.xkb_state = Some(xkb::State::new(&keymap));
                    state.mark_all_dirty();
                }
            }
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                if let Some(ref mut s) = state.xkb_state {
                    s.update_mask(mods_depressed, mods_latched, mods_locked, 0, 0, group);
                    let caps = s.mod_name_is_active(xkb::MOD_NAME_CAPS, xkb::STATE_MODS_EFFECTIVE);
                    let keymap = s.get_keymap();
                    let layout = layout_name::localized(keymap.layout_get_name(group));
                    if caps != state.caps_lock || layout != state.layout {
                        state.caps_lock = caps;
                        state.layout = layout;
                        state.mark_all_dirty();
                    }
                }
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => {
                handle_key(state, key);
            }
            _ => {}
        }
    }
}

/// Checks the password, by Enter or the arrow.
fn submit(state: &mut AppState) {
    if state.auth_rx.is_some() {
        return;
    }
    // unlock_and_destroy before `locked` is a protocol error.
    if state.password.is_empty() || !state.session_locked {
        return;
    }
    let username = state.username.clone();
    let password = state.password.clone();
    let (tx, rx) = mpsc::channel();
    let wake = state.auth_wake.sender();
    std::thread::spawn(move || {
        let ok = auth::authenticate(&username, &password);
        let _ = tx.send(ok);
        wake.notify();
    });
    state.auth_rx = Some(rx);
    state.status = LockStatus::Pending;
    state.mark_all_dirty();
}

fn handle_key(state: &mut AppState, linux_key: u32) {
    // Don't accept input while auth is in progress
    if state.auth_rx.is_some() {
        return;
    }

    // A shortcut (Super+T, Ctrl+Alt+Del, …) is no input: it neither types
    // into the password nor sends it. AltGr still types.
    if state.xkb_state.as_ref().is_some_and(keymap::is_shortcut) {
        return;
    }

    let xkb_key = xkb::Keycode::new(linux_key + 8);
    let sym = state
        .xkb_state
        .as_ref()
        .map(|s| s.key_get_one_sym(xkb_key))
        .unwrap_or(xkb::Keysym::new(0));

    match sym.raw() {
        xkbcommon::xkb::keysyms::KEY_Return | xkbcommon::xkb::keysyms::KEY_KP_Enter => {
            submit(state);
        }
        xkbcommon::xkb::keysyms::KEY_BackSpace => {
            password::backspace(&mut state.password);
            if state.status == LockStatus::Failed {
                state.status = LockStatus::Idle;
            }
            state.mark_all_dirty();
        }
        xkbcommon::xkb::keysyms::KEY_Escape => {
            // Clear password field on Escape (but don't exit)
            if !state.password.is_empty() {
                password::clear(&mut state.password);
                state.status = LockStatus::Idle;
                state.mark_all_dirty();
            }
        }
        _ => {
            let utf8 = state
                .xkb_state
                .as_ref()
                .map(|s| s.key_get_utf8(xkb_key))
                .unwrap_or_default();
            for ch in utf8.chars() {
                if !ch.is_control() && password::push(&mut state.password, ch) {
                    if state.status == LockStatus::Failed {
                        state.status = LockStatus::Idle;
                    }
                    state.mark_all_dirty();
                }
            }
        }
    }
}

// ── Session lock protocol ─────────────────────────────────────────────────────

impl Dispatch<ext_session_lock_manager_v1::ExtSessionLockManagerV1, ()> for AppState {
    fn event(
        _: &mut Self,
        _: &ext_session_lock_manager_v1::ExtSessionLockManagerV1,
        _: ext_session_lock_manager_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
    }
}

impl Dispatch<ext_session_lock_v1::ExtSessionLockV1, ()> for AppState {
    fn event(
        state: &mut Self,
        _: &ext_session_lock_v1::ExtSessionLockV1,
        event: ext_session_lock_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        match event {
            ext_session_lock_v1::Event::Locked => {
                state.session_locked = true;
                niwoe_guard::report();
                // Before "locked" is passed on: the computer may sleep then.
                if let Err(error) = niwoe_sys::screen_lock::tell() {
                    tracing::warn!("other programs do not hear of the lock: {error}");
                }
                detach::tell(detach::LOCKED);
                tracing::info!("session locked");
            }
            ext_session_lock_v1::Event::Finished => {
                // Compositor refused the lock (another client already locked, or policy)
                tracing::error!("session lock refused by compositor (finished event)");
                detach::tell(detach::REFUSED);
                state.refused = true;
                state.finished = true;
                state.running = false;
            }
            _ => {}
        }
    }
}

impl Dispatch<ext_session_lock_surface_v1::ExtSessionLockSurfaceV1, ()> for AppState {
    fn event(
        state: &mut Self,
        lock_surface_proxy: &ext_session_lock_surface_v1::ExtSessionLockSurfaceV1,
        event: ext_session_lock_surface_v1::Event,
        _: &(),
        _: &Connection,
        _: &QueueHandle<Self>,
    ) {
        if let ext_session_lock_surface_v1::Event::Configure {
            serial,
            width,
            height,
        } = event
        {
            lock_surface_proxy.ack_configure(serial);
            let w = width.max(1);
            let h = height.max(1);
            tracing::info!(width = w, height = h, "lock surface configured");
            if let Some(ls) = state
                .lock_surfaces
                .iter_mut()
                .find(|ls| &ls.lock_surface == lock_surface_proxy)
            {
                let zoom = if ls.scale.free_size() {
                    let c = niwoe_tokens::LockScreen::DEFAULT;
                    niwoe_ui::Zoom::fitting(
                        state.text_percent,
                        &niwoe_config::Access::TEXT_SIZES,
                        (c.canvas_min_width, c.canvas_min_height),
                        [(w, h)].into_iter(),
                    )
                } else {
                    niwoe_ui::Zoom::NONE
                };
                ls.zoom = zoom;
                ls.given = (w, h);
                let (w, h) = (zoom.inward(w), zoom.inward(h));
                if ls.width != w || ls.height != h {
                    ls.drop_buffer();
                    ls.width = w;
                    ls.height = h;
                }
                ls.configured = true;
                ls.needs_render = true;
            }
        }
    }
}

// ── No-op delegates ───────────────────────────────────────────────────────────

delegate_noop!(AppState: ignore wl_compositor::WlCompositor);
delegate_noop!(AppState: ignore wl_surface::WlSurface);
delegate_noop!(AppState: ignore wl_shm::WlShm);
delegate_noop!(AppState: ignore wl_shm_pool::WlShmPool);
delegate_noop!(AppState: ignore wl_buffer::WlBuffer);

// ── SHM buffer helpers ────────────────────────────────────────────────────────

include!("main/pointer.rs");
include!("main/render.rs");
include!("main/runtime.rs");

#[cfg(test)]
#[path = "main_tests.rs"]
mod tests;
