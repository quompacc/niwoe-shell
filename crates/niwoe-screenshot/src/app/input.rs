//! Keyboard and pointer: keys go to the session, clicks to the bar or the
//! selection, and the pointer's shape says what a press would do.

use wayland_client::protocol::{wl_keyboard, wl_pointer};
use wayland_client::{Connection, Dispatch, QueueHandle, WEnum};
use wayland_protocols::wp::cursor_shape::v1::client::wp_cursor_shape_device_v1::Shape;
use xkbcommon::xkb;

use super::App;
use niwoe_screenshot::bar::Button;
use niwoe_screenshot::geometry::{Grip, Handle};
use niwoe_screenshot::session::{Action, Key, Session, Target};

/// Linux's code of the left mouse button.
const BTN_LEFT: u32 = 0x110;
/// And of the right one.
const BTN_RIGHT: u32 = 0x111;

impl Dispatch<wl_keyboard::WlKeyboard, ()> for App {
    fn event(
        state: &mut Self,
        _: &wl_keyboard::WlKeyboard,
        event: wl_keyboard::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_keyboard::Event::Keymap {
                format: WEnum::Value(wl_keyboard::KeymapFormat::XkbV1),
                fd,
                size,
            } => {
                if let Some(keymap) = niwoe_scene::keymap::from_fd(&state.xkb_ctx, &fd, size) {
                    state.xkb_state = Some(xkb::State::new(&keymap));
                }
            }
            wl_keyboard::Event::Enter { .. } => {
                state.had_keyboard = true;
                state.keyboard_lost = false;
            }
            wl_keyboard::Event::Leave { .. } => {
                // It goes to the tool's surface on another screen, or a lock
                // took it: `run` waits for the answer.
                state.keyboard_lost = state.had_keyboard && !state.finished;
            }
            wl_keyboard::Event::Modifiers {
                mods_depressed,
                mods_latched,
                mods_locked,
                group,
                ..
            } => {
                if let Some(xkb_state) = state.xkb_state.as_mut() {
                    xkb_state.update_mask(mods_depressed, mods_latched, mods_locked, 0, 0, group);
                }
            }
            wl_keyboard::Event::Key {
                key,
                state: WEnum::Value(wl_keyboard::KeyState::Pressed),
                ..
            } => {
                let Some(key) = state.xkb_state.as_ref().and_then(|x| key_of(x, key)) else {
                    return;
                };
                state.key(key, qh);
            }
            _ => {}
        }
    }
}

/// The key the tool knows for an evdev code.
fn key_of(xkb_state: &xkb::State, code: u32) -> Option<Key> {
    use xkb::keysyms;
    let active = |name| xkb_state.mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE);
    let shift = active(xkb::MOD_NAME_SHIFT);
    let ctrl = active(xkb::MOD_NAME_CTRL);
    let code = xkb::Keycode::new(code + 8);
    let arrow = |dx, dy| {
        Some(Key::Arrow {
            dx,
            dy,
            shift,
            ctrl,
        })
    };
    match xkb_state.key_get_one_sym(code).raw() {
        keysyms::KEY_Return | keysyms::KEY_KP_Enter | keysyms::KEY_space => Some(Key::Enter),
        keysyms::KEY_c | keysyms::KEY_C if ctrl => Some(Key::Copy),
        keysyms::KEY_Escape => Some(Key::Escape),
        keysyms::KEY_Tab => Some(Key::Tab { back: shift }),
        keysyms::KEY_ISO_Left_Tab => Some(Key::Tab { back: true }),
        keysyms::KEY_Left => arrow(-1, 0),
        keysyms::KEY_Right => arrow(1, 0),
        keysyms::KEY_Up => arrow(0, -1),
        keysyms::KEY_Down => arrow(0, 1),
        // Print again: take the picture.
        keysyms::KEY_Print => Some(Key::Enter),
        _ => {
            let ch = xkb_state.key_get_utf8(code).chars().next()?;
            Some(Key::Char(ch.to_lowercase().next()?))
        }
    }
}

impl App {
    fn key(&mut self, key: Key, qh: &QueueHandle<App>) {
        if self.magnifier.is_some() {
            return self.magnify_key(key);
        }
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let before = session.target;
        let action = session.key(key);
        self.keep_wanted(before);
        self.act(action, true, qh);
    }

    /// Remember a target the user just chose, for the other screens.
    fn keep_wanted(&mut self, before: Target) {
        let now = self.session.as_ref().map(|s| s.target);
        if let Some(target) = now.filter(|target| *target != before) {
            self.wanted = target;
        }
    }

    pub fn act(&mut self, action: Action, relayout: bool, qh: &QueueHandle<App>) {
        match action {
            Action::None => {}
            Action::Redraw => {
                if relayout {
                    self.relayout();
                }
                self.redraw_active();
            }
            Action::Shoot => self.shoot(true, qh),
            Action::Copy => self.shoot(false, qh),
            Action::Cancel => self.cancel(),
        }
    }

    pub fn cancel(&mut self) {
        self.outcome = Some(niwoe_ctl::screenshot::Outcome::Cancelled);
        self.close_surfaces();
    }

    pub fn redraw_active(&mut self) {
        if let Some(screen) = self.screens.get_mut(self.active) {
            screen.needs_render = true;
        }
    }

    fn button(&mut self, b: Button, qh: &QueueHandle<App>) {
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let before = session.target;
        let action = match b {
            Button::Target(t) => session.set_target(t),
            Button::Kind(k) => session.set_kind(k),
            Button::Pointer => session.toggle_pointer(),
            Button::Sound => session.toggle_audio(),
            Button::Copy => session.copy(),
            Button::Shutter => session.key(Key::Enter),
            Button::Cancel => Action::Cancel,
        };
        self.keep_wanted(before);
        self.act(action, true, qh);
    }

    fn press(&mut self, screen: usize, x: f64, y: f64, qh: &QueueHandle<App>) {
        if self.magnifier.is_some() {
            return self.cancel();
        }
        if screen != self.active {
            // The screen shows its bar and choice now. An area starts right
            // here; a screen or window is seen first, then taken.
            self.activate(screen);
            if let Some(session) = self.session.as_mut() {
                if self.active == screen && session.target == Target::Area {
                    session.area.begin(x, y);
                    self.pointer.dragging = true;
                }
            }
            return;
        }
        if let Some(b) = self.bar.as_ref().and_then(|bar| bar.hit(x, y)) {
            self.button(b, qh);
            return;
        }
        if self.bar.as_ref().is_some_and(|bar| bar.contains(x, y)) {
            return;
        }
        let Some(session) = self.session.as_mut() else {
            return;
        };
        match session.target {
            Target::Area => {
                session.area.press(x, y);
                self.pointer.dragging = true;
            }
            Target::Window => {
                session.windows.hover(x, y);
                if session
                    .windows
                    .chosen()
                    .is_some_and(|c| c.rect.contains(x, y))
                {
                    self.act(Action::Shoot, false, qh);
                }
            }
            Target::Screen => self.act(Action::Shoot, false, qh),
        }
    }

    /// The right button copies what the left one would take, or the area
    /// as it is.
    fn press_right(&mut self, screen: usize, x: f64, y: f64, qh: &QueueHandle<App>) {
        let over_bar = self.bar.as_ref().is_some_and(|bar| bar.contains(x, y));
        if self.magnifier.is_some() || self.pointer.dragging || screen != self.active || over_bar {
            return;
        }
        let Some(session) = self.session.as_mut() else {
            return;
        };
        if session.target == Target::Window {
            session.windows.hover(x, y);
            let under = session.windows.chosen();
            if !under.is_some_and(|c| c.rect.contains(x, y)) {
                return;
            }
        }
        let action = session.copy();
        self.act(action, false, qh);
    }

    fn motion(&mut self, screen: usize, x: f64, y: f64) {
        if self.magnifier.is_some() {
            self.set_shape(Shape::Crosshair);
            return self.magnify_at(screen, x, y);
        }
        if screen != self.active && !self.pointer.dragging {
            if self.session.as_ref().is_some_and(Session::follows_pointer) {
                self.activate(screen);
            } else {
                // A press starts a new area there.
                return self.set_shape(Shape::Crosshair);
            }
        }
        if screen != self.active {
            return self.set_shape(Shape::Default);
        }
        let hover = self.bar.as_ref().and_then(|bar| bar.hit(x, y));
        if hover != self.hover {
            self.hover = hover;
            self.redraw_active();
        }
        let over_bar = self.bar.as_ref().is_some_and(|bar| bar.contains(x, y));
        let Some(session) = self.session.as_mut() else {
            return;
        };
        let mut changed = false;
        let shape = match session.target {
            _ if self.pointer.dragging => {
                changed = session.area.motion(x, y);
                None
            }
            _ if over_bar => Some(Shape::Default),
            Target::Area => Some(match session.area.grip_at(x, y) {
                Grip::New => Shape::Crosshair,
                Grip::Move => Shape::Move,
                Grip::Resize(h) => resize_shape(h),
            }),
            Target::Window => {
                changed = session.windows.hover(x, y);
                Some(Shape::Pointer)
            }
            Target::Screen => Some(Shape::Pointer),
        };
        if let Some(shape) = shape {
            self.set_shape(shape);
        }
        if changed {
            self.redraw_active();
        }
    }

    fn release(&mut self) {
        if !self.pointer.dragging {
            return;
        }
        self.pointer.dragging = false;
        if let Some(session) = self.session.as_mut() {
            session.area.release();
        }
        self.redraw_active();
    }

    fn set_shape(&self, shape: Shape) {
        if let Some(device) = &self.cursor_device {
            device.set_shape(self.pointer.serial, shape);
        }
    }
}

fn resize_shape(handle: Handle) -> Shape {
    match handle {
        Handle::TopLeft => Shape::NwResize,
        Handle::Top => Shape::NResize,
        Handle::TopRight => Shape::NeResize,
        Handle::Right => Shape::EResize,
        Handle::BottomRight => Shape::SeResize,
        Handle::Bottom => Shape::SResize,
        Handle::BottomLeft => Shape::SwResize,
        Handle::Left => Shape::WResize,
    }
}

impl Dispatch<wl_pointer::WlPointer, ()> for App {
    fn event(
        state: &mut Self,
        _: &wl_pointer::WlPointer,
        event: wl_pointer::Event,
        _: &(),
        _: &Connection,
        qh: &QueueHandle<Self>,
    ) {
        match event {
            wl_pointer::Event::Enter {
                serial,
                surface,
                surface_x,
                surface_y,
            } => {
                state.pointer.serial = serial;
                let screen = state
                    .screens
                    .iter()
                    .position(|s| s.surface.as_ref() == Some(&surface));
                state.pointer.at = screen.map(|i| (i, surface_x, surface_y));
                // The tool opens on the screen with the focus; only a moved
                // pointer takes it elsewhere.
                if let Some(i) = screen {
                    if i == state.active {
                        state.motion(i, surface_x, surface_y);
                    } else {
                        state.set_shape(Shape::Crosshair);
                    }
                }
            }
            wl_pointer::Event::Leave { .. } => state.pointer.at = None,
            wl_pointer::Event::Motion {
                surface_x,
                surface_y,
                ..
            } => {
                if let Some((i, _, _)) = state.pointer.at {
                    state.pointer.at = Some((i, surface_x, surface_y));
                    state.motion(i, surface_x, surface_y);
                }
            }
            wl_pointer::Event::Axis {
                axis: WEnum::Value(wl_pointer::Axis::VerticalScroll),
                value,
                ..
            } => state.magnify_scroll(value),
            wl_pointer::Event::Button {
                button: BTN_RIGHT,
                state: WEnum::Value(wl_pointer::ButtonState::Pressed),
                ..
            } => {
                if let Some((i, x, y)) = state.pointer.at {
                    state.press_right(i, x, y, qh);
                }
            }
            wl_pointer::Event::Button {
                button: BTN_LEFT,
                state: WEnum::Value(pressed),
                ..
            } => match (pressed, state.pointer.at) {
                (wl_pointer::ButtonState::Pressed, Some((i, x, y))) => state.press(i, x, y, qh),
                (wl_pointer::ButtonState::Released, _) => state.release(),
                _ => {}
            },
            _ => {}
        }
    }
}

/// Whether a video can be made: the recorder is on the `PATH` and the
/// shell is there to own it.
pub fn recorder_installed(path: Option<&std::ffi::OsStr>) -> bool {
    use std::os::unix::fs::PermissionsExt;
    let Some(path) = path else { return false };
    std::env::split_paths(path).any(|dir| {
        std::fs::metadata(dir.join(niwoe_ctl::screenshot::RECORDER))
            .is_ok_and(|m| m.is_file() && m.permissions().mode() & 0o111 != 0)
    })
}
