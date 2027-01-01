use super::*;
use crate::wayland::shared_popup::SharedPopup;

impl NiwoeShell {
    /// Keys for the Wi-Fi password modal, which grabs the keyboard: Enter
    /// connects, Esc cancels, BackSpace edits, printable keys append. All
    /// keys are swallowed so the password never leaks to the surface behind.
    pub(super) fn wifi_modal_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) {
        if keysym == Keysym::Escape {
            self.close_wifi_password_modal();
            self.draw_panel(qh, RepaintReason::Keyboard);
            return;
        }
        let is_enter = keysym == Keysym::Return || keysym == Keysym::KP_Enter;
        if is_enter {
            self.submit_wifi_password_modal();
            self.draw_panel(qh, RepaintReason::Keyboard);
            return;
        }
        if keysym == Keysym::BackSpace {
            niwoe_sys::password::backspace(&mut self.wifi_modal.input);
            self.draw_wifi_modal(qh, RepaintReason::Keyboard);
            return;
        }
        if let Some(ch) = keysym.key_char().filter(|c| !c.is_control()) {
            let prompt = self.wifi_modal.prompt.as_ref();
            if !prompt.is_some_and(|prompt| prompt.takes(&self.wifi_modal.input)) {
                return;
            }
            niwoe_sys::password::push(&mut self.wifi_modal.input, ch);
            self.draw_wifi_modal(qh, RepaintReason::Keyboard);
        }
    }

    /// Keys for the shared popup layer: the side panel and the session menu
    /// take them all, Escape closes the weather. Returns whether the key
    /// was used.
    pub(super) fn shared_popup_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) -> bool {
        let is_escape = keysym == Keysym::Escape;
        if self.side_panel_open() {
            self.side_panel_key(qh, keysym);
            return true;
        }
        if self.shared_popup.is_network() {
            if is_escape {
                self.close_network_popup(CommitReason::Input);
                self.draw_panel(qh, RepaintReason::Keyboard);
            } else {
                self.session_menu_key(qh, keysym);
            }
            return true;
        }
        if is_escape && self.close_weather(CommitReason::Input) {
            self.draw_panel(qh, RepaintReason::Keyboard);
            return true;
        }
        if self.shared_popup.is_status_notifier_menu() {
            self.bar_menu_key(qh, keysym);
            return true;
        }
        false
    }

    /// The menu of a tray item or a program: arrows, Enter, Escape.
    fn bar_menu_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) {
        let SharedPopup::StatusNotifierMenu(menu) = &mut self.shared_popup else {
            return;
        };
        let chosen = menu.hovered;
        match keysym {
            Keysym::Up | Keysym::Down => {
                menu.step(keysym == Keysym::Down);
                self.draw_status_notifier_menu(qh, RepaintReason::Keyboard);
            }
            Keysym::Return | Keysym::KP_Enter => {
                if let Some(entry) = chosen {
                    self.choose_menu_entry(qh, entry);
                    self.close_status_notifier_menu(CommitReason::Input);
                }
            }
            Keysym::Escape => {
                self.close_status_notifier_menu(CommitReason::Input);
            }
            _ => {}
        }
    }

    /// Tab walks the session menu, the arrows go to the tile drawn next to
    /// the focused one, Enter and Space press it.
    fn session_menu_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) {
        use crate::session_menu::{self as menu, Direction};
        match keysym {
            Keysym::Tab => menu::focus_next(false),
            Keysym::ISO_Left_Tab => menu::focus_next(true),
            Keysym::Up => menu::focus_towards(Direction::Up),
            Keysym::Down => menu::focus_towards(Direction::Down),
            Keysym::Left => menu::focus_towards(Direction::Left),
            Keysym::Right => menu::focus_towards(Direction::Right),
            Keysym::Return | Keysym::KP_Enter | Keysym::space => match menu::focused_action() {
                Some(action) => self.session_action(qh, action),
                None => menu::focus_next(false),
            },
            _ => {}
        }
        self.draw_network_popup(qh, RepaintReason::Keyboard);
    }
}
