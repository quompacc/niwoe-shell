//! The keyboard: the compositor's keymap (xkb), the modifiers, what a key
//! means for the dialog, and key repeat (arrows held down move on; a
//! timer in the event loop, only while a key is held).

use std::os::fd::OwnedFd;
use std::time::Duration;

use smithay_client_toolkit::reexports::calloop::timer::{TimeoutAction, Timer};
use smithay_client_toolkit::reexports::calloop::{LoopHandle, RegistrationToken};
use xkbcommon::xkb::{self, keysyms};

use super::dialog_keys::{Key, Mods};
use super::Ui;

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
        let Some(s) = self.state.as_ref() else {
            return Mods::default();
        };
        let on = |name| s.mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE);
        Mods {
            ctrl: on(xkb::MOD_NAME_CTRL),
            shift: on(xkb::MOD_NAME_SHIFT),
            alt: on(xkb::MOD_NAME_ALT),
        }
    }

    /// What the evdev key `key` means and types.
    pub fn translate(&self, key: u32) -> (Key, String) {
        let Some(s) = self.state.as_ref() else {
            // No keymap yet: at least Escape works (evdev 1).
            return (
                if key == 1 { Key::Escape } else { Key::Other },
                String::new(),
            );
        };
        let code = xkb::Keycode::new(key + 8);
        let sym = s.key_get_one_sym(code);
        let k = match sym.raw() {
            keysyms::KEY_Up | keysyms::KEY_KP_Up => Key::Up,
            keysyms::KEY_Down | keysyms::KEY_KP_Down => Key::Down,
            keysyms::KEY_Left | keysyms::KEY_KP_Left => Key::Left,
            keysyms::KEY_Right | keysyms::KEY_KP_Right => Key::Right,
            keysyms::KEY_Page_Up | keysyms::KEY_KP_Page_Up => Key::PageUp,
            keysyms::KEY_Page_Down | keysyms::KEY_KP_Page_Down => Key::PageDown,
            keysyms::KEY_Home | keysyms::KEY_KP_Home => Key::Home,
            keysyms::KEY_End | keysyms::KEY_KP_End => Key::End,
            keysyms::KEY_Return | keysyms::KEY_KP_Enter => Key::Enter,
            keysyms::KEY_Escape => Key::Escape,
            keysyms::KEY_BackSpace => Key::BackSpace,
            keysyms::KEY_Delete | keysyms::KEY_KP_Delete => Key::Delete,
            keysyms::KEY_Tab | keysyms::KEY_ISO_Left_Tab => Key::Tab,
            keysyms::KEY_space => Key::Space,
            _ => match char::from_u32(xkb::keysym_to_utf32(sym)) {
                Some(c) if c != '\0' && !c.is_control() => {
                    Key::Char(c.to_lowercase().next().unwrap_or(c))
                }
                _ => Key::Other,
            },
        };
        (k, s.key_get_utf8(code))
    }

    /// Keys that repeat when held.
    pub fn repeats(key: Key) -> bool {
        !matches!(key, Key::Escape | Key::Enter | Key::Other)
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
