//! The keyboard: what a key does, and repeating while it is held.

use std::os::fd::OwnedFd;
use std::time::Duration;

use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};
use xkbcommon::xkb::{self, keysyms};

use crate::picture::app::App;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Act {
    /// Leave the whole screen, or close.
    Back,
    Close,
    Previous,
    Next,
    First,
    Last,
    Larger,
    Smaller,
    Fit,
    OwnSize,
    Turn,
    Fullscreen,
}

pub struct Keys {
    ctx: xkb::Context,
    state: Option<xkb::State>,
    /// Repeats per second and the wait before the first.
    pub pace: (i32, i32),
    held: Option<(u32, RegistrationToken)>,
}

impl Default for Keys {
    fn default() -> Self {
        Keys {
            ctx: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            state: None,
            pace: (25, 600),
            held: None,
        }
    }
}

impl Keys {
    pub fn keymap(&mut self, fd: &OwnedFd, size: u32) {
        if let Some(keymap) = niwoe_scene::keymap::from_fd(&self.ctx, fd, size) {
            self.state = Some(xkb::State::new(&keymap));
        }
    }

    pub fn modifiers(&mut self, depressed: u32, latched: u32, locked: u32, group: u32) {
        if let Some(s) = self.state.as_mut() {
            s.update_mask(depressed, latched, locked, 0, 0, group);
        }
    }

    /// What the evdev key does.
    pub fn act(&self, key: u32) -> Option<Act> {
        let Some(s) = self.state.as_ref() else {
            // No keymap yet: at least Escape works.
            return (key == 1).then_some(Act::Back);
        };
        act(s.key_get_one_sym(xkb::Keycode::new(key + 8)).raw())
    }

    pub fn start(&mut self, handle: &LoopHandle<'static, App>, key: u32) {
        self.stop(handle);
        let (rate, delay) = self.pace;
        if rate <= 0 {
            return;
        }
        let every = Duration::from_millis(1000 / rate as u64);
        let timer = Timer::from_duration(Duration::from_millis(delay.max(0) as u64));
        let token = handle.insert_source(timer, move |_, _, app| {
            if let Some(act) = app.keys.act(key) {
                app.act(act);
            }
            TimeoutAction::ToDuration(every)
        });
        self.held = token.ok().map(|token| (key, token));
    }

    pub fn up(&mut self, handle: &LoopHandle<'static, App>, key: u32) {
        if self.held.is_some_and(|(held, _)| held == key) {
            self.stop(handle);
        }
    }

    pub fn stop(&mut self, handle: &LoopHandle<'static, App>) {
        if let Some((_, token)) = self.held.take() {
            handle.remove(token);
        }
    }
}

impl Act {
    pub fn repeats(self) -> bool {
        matches!(self, Act::Previous | Act::Next | Act::Larger | Act::Smaller)
    }
}

fn act(sym: u32) -> Option<Act> {
    Some(match sym {
        keysyms::KEY_Escape => Act::Back,
        keysyms::KEY_space | keysyms::KEY_q => Act::Close,
        keysyms::KEY_Left | keysyms::KEY_Up | keysyms::KEY_Page_Up | keysyms::KEY_BackSpace => {
            Act::Previous
        }
        keysyms::KEY_Right | keysyms::KEY_Down | keysyms::KEY_Page_Down => Act::Next,
        keysyms::KEY_Home => Act::First,
        keysyms::KEY_End => Act::Last,
        keysyms::KEY_plus | keysyms::KEY_equal | keysyms::KEY_KP_Add => Act::Larger,
        keysyms::KEY_minus | keysyms::KEY_KP_Subtract => Act::Smaller,
        keysyms::KEY_0 | keysyms::KEY_KP_0 => Act::Fit,
        keysyms::KEY_1 | keysyms::KEY_KP_1 => Act::OwnSize,
        keysyms::KEY_r | keysyms::KEY_R => Act::Turn,
        keysyms::KEY_f | keysyms::KEY_F11 | keysyms::KEY_Return => Act::Fullscreen,
        _ => return None,
    })
}
