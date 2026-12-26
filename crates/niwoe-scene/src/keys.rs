//! What a key means for a window of NIWOE, and what it types.

use xkbcommon::xkb::{self, keysyms};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Key {
    Up,
    Down,
    Left,
    Right,
    PageUp,
    PageDown,
    Home,
    End,
    Enter,
    Escape,
    BackSpace,
    Delete,
    Tab,
    Space,
    F2,
    F3,
    F5,
    /// The key that opens the context menu.
    Menu,
    /// A key that types this (lower case for letters).
    Char(char),
    Other,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Mods {
    pub ctrl: bool,
    pub shift: bool,
    pub alt: bool,
}

/// The modifiers held.
pub fn mods(state: Option<&xkb::State>) -> Mods {
    let Some(s) = state else {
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
pub fn translate(state: Option<&xkb::State>, key: u32) -> (Key, String) {
    let Some(s) = state else {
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
        keysyms::KEY_F2 => Key::F2,
        keysyms::KEY_F3 => Key::F3,
        keysyms::KEY_F5 => Key::F5,
        keysyms::KEY_Menu => Key::Menu,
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
    !matches!(
        key,
        Key::Escape | Key::Enter | Key::F2 | Key::F3 | Key::F5 | Key::Menu | Key::Other
    )
}
