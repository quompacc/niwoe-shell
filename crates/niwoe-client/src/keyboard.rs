//! The keyboard: the compositor's keymap, accents typed in two strokes,
//! and key repeat (a timer in the event loop, only while a key is held).

use std::os::fd::OwnedFd;
use std::time::Duration;

use niwoe_scene::keys::{self, Key, Mods};
use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};
use xkbcommon::xkb::{self, compose};

pub struct Keyboard {
    ctx: xkb::Context,
    state: Option<xkb::State>,
    /// "´" and then "e" make "é", as the user's language has it.
    compose: Option<compose::State>,
    pub rate: i32,
    pub delay: i32,
    repeat: Option<(u32, RegistrationToken)>,
}

/// The user's locale for characters.
fn locale() -> String {
    ["LC_ALL", "LC_CTYPE", "LANG"]
        .iter()
        .filter_map(|v| std::env::var(v).ok())
        .find(|v| !v.is_empty())
        .unwrap_or_else(|| "C.UTF-8".into())
}

impl Default for Keyboard {
    fn default() -> Self {
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let table = |locale: &str| {
            compose::Table::new_from_locale(&ctx, locale.as_ref(), compose::COMPILE_NO_FLAGS)
        };
        let table = table(&locale()).or_else(|()| table("en_US.UTF-8")).ok();
        Keyboard {
            compose: table.map(|t| compose::State::new(&t, compose::STATE_NO_FLAGS)),
            ctx,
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

    /// What a key does that was pressed now; `None` while an accent waits
    /// for its letter.
    pub fn press(&mut self, key: u32) -> Option<(Key, String)> {
        let plain = self.translate(key);
        let (Some(state), Some(compose)) = (&self.state, &mut self.compose) else {
            return Some(plain);
        };
        let sym = state.key_get_one_sym(xkb::Keycode::new(key + 8));
        if compose.feed(sym) == compose::FeedResult::Ignored {
            return Some(plain);
        }
        match compose.status() {
            compose::Status::Composing => None,
            compose::Status::Composed => {
                let text = compose.utf8().unwrap_or_default();
                compose.reset();
                Some((Key::Other, text))
            }
            compose::Status::Cancelled => {
                compose.reset();
                None
            }
            compose::Status::Nothing => Some(plain),
        }
    }

    pub fn start_repeat<D: 'static>(
        &mut self,
        handle: &LoopHandle<'static, D>,
        key: u32,
        again: fn(&mut D, u32),
    ) {
        self.stop_repeat(handle, None);
        if self.rate <= 0 {
            return;
        }
        let every = Duration::from_millis(1000 / self.rate.max(1) as u64);
        let timer = Timer::from_duration(Duration::from_millis(self.delay.max(0) as u64));
        let token = handle.insert_source(timer, move |_, _, ui| {
            again(ui, key);
            TimeoutAction::ToDuration(every)
        });
        self.repeat = token.ok().map(|token| (key, token));
    }

    /// Stop repeating (`key` released, or any key when `None`).
    pub fn stop_repeat<D: 'static>(&mut self, handle: &LoopHandle<'static, D>, key: Option<u32>) {
        if let Some((_, token)) = self
            .repeat
            .take_if(|(held, _)| key.is_none_or(|k| k == *held))
        {
            handle.remove(token);
        }
    }
}
