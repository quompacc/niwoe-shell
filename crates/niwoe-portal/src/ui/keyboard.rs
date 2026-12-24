//! The keyboard: the compositor's keymap (xkb), the modifiers, what a key
//! means for the dialog, and key repeat (arrows held down move on; a
//! timer in the event loop, only while a key is held).

use std::os::fd::OwnedFd;
use std::time::Duration;

use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};
use xkbcommon::xkb;

use super::Ui;
use niwoe_scene::keys::{self, Key, Mods};

pub struct Keyboard {
    ctx: xkb::Context,
    state: Option<xkb::State>,
    /// Repeats per second and the wait before the first (wl_keyboard).
    rate: i32,
    delay: i32,
    repeat: Option<(u32, RegistrationToken)>,
}

impl Default for Keyboard {
    fn default() -> Self {
        Keyboard {
            ctx: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            state: None,
            rate: 25,
            delay: 600,
            repeat: None,
        }
    }
}

impl Keyboard {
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

    pub fn repeat_info(&mut self, rate: i32, delay: i32) {
        self.rate = rate;
        self.delay = delay;
    }

    pub fn mods(&self) -> Mods {
        keys::mods(self.state.as_ref())
    }

    /// What the evdev key `key` means and types.
    pub fn translate(&self, key: u32) -> (Key, String) {
        keys::translate(self.state.as_ref(), key)
    }

    /// Start repeating `key` (evdev) until it is released.
    pub fn start_repeat(&mut self, handle: &LoopHandle<'static, Ui>, key: u32) {
        self.stop_repeat(handle);
        if self.rate <= 0 {
            return;
        }
        let every = Duration::from_millis(1000 / self.rate.max(1) as u64);
        let timer = Timer::from_duration(Duration::from_millis(self.delay.max(0) as u64));
        let token = handle.insert_source(timer, move |_, _, ui| {
            ui.repeat_key(key);
            TimeoutAction::ToDuration(every)
        });
        if let Ok(token) = token {
            self.repeat = Some((key, token));
        }
    }

    /// Stop repeating (`key` released, or any key when `None`).
    pub fn stop_repeat_of(&mut self, handle: &LoopHandle<'static, Ui>, key: Option<u32>) {
        if let Some((held, token)) = self.repeat {
            if key.is_none_or(|k| k == held) {
                handle.remove(token);
                self.repeat = None;
            }
        }
    }

    pub fn stop_repeat(&mut self, handle: &LoopHandle<'static, Ui>) {
        self.stop_repeat_of(handle, None);
    }
}
