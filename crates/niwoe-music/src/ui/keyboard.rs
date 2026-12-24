//! The keyboard: the compositor's keymap, the modifiers and key repeat (a
//! timer in the event loop, only while a key is held).

use std::os::fd::OwnedFd;
use std::time::Duration;

use niwoe_scene::keys::{self, Key, Mods};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};
use xkbcommon::xkb;

use super::Ui;

pub struct Keyboard {
    ctx: xkb::Context,
    state: Option<xkb::State>,
    pub rate: i32,
    pub delay: i32,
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

    pub fn mods(&self) -> Mods {
        keys::mods(self.state.as_ref())
    }

    pub fn translate(&self, key: u32) -> (Key, String) {
        keys::translate(self.state.as_ref(), key)
    }

    pub fn start_repeat(&mut self, handle: &LoopHandle<'static, Ui>, key: u32) {
        self.stop_repeat(handle, None);
        if self.rate <= 0 {
            return;
        }
        let every = Duration::from_millis(1000 / self.rate.max(1) as u64);
        let timer = Timer::from_duration(Duration::from_millis(self.delay.max(0) as u64));
        let token = handle.insert_source(timer, move |_, _, ui| {
            ui.key(key);
            TimeoutAction::ToDuration(every)
        });
        self.repeat = token.ok().map(|token| (key, token));
    }

    /// Stop repeating (`key` released, or any key when `None`).
    pub fn stop_repeat(&mut self, handle: &LoopHandle<'static, Ui>, key: Option<u32>) {
        if let Some((_, token)) = self
            .repeat
            .take_if(|(held, _)| key.is_none_or(|k| k == *held))
        {
            handle.remove(token);
        }
    }
}
