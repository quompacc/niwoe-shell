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
            self.wifi_modal.input.pop();
            self.draw_wifi_modal(qh, RepaintReason::Keyboard);
            return;
        }
        if let Some(ch) = keysym.key_char().filter(|c| !c.is_control()) {
            self.wifi_modal.input.push(ch);
            self.draw_wifi_modal(qh, RepaintReason::Keyboard);
        }
    }

    /// Keys for the shared popup layer: the Quick Settings deck takes
    /// everything but Escape; Escape closes the network or audio popup.
    /// Returns whether the key was used.
    pub(super) fn shared_popup_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) -> bool {
        let is_escape = keysym == Keysym::Escape;
        if self.shared_popup.is_network()
            && self.network.popup_tab == crate::network_popup::NetworkTab::Status
            && !is_escape
        {
            self.quick_settings_key(qh, keysym);
            return true;
        }
        if self.shared_popup.is_network() && is_escape {
            self.close_network_popup(CommitReason::Input);
            self.draw_panel(qh, RepaintReason::Keyboard);
            return true;
        }
        if self.shared_popup.is_audio() && is_escape {
            self.close_audio_popup(CommitReason::Input);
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

    /// Tab walks the deck in reading order, the arrows move the focus to
    /// the control drawn next to it; on the volume, Left and Right change
    /// it. Enter and Space run the focused control.
    fn quick_settings_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) {
        use crate::quick_settings_popup::{self as deck, Direction, QuickSettingsHit};
        let on_volume = matches!(deck::focused_action(), Some(QuickSettingsHit::Volume(_)));
        match keysym {
            Keysym::Tab => deck::focus_next(false),
            Keysym::ISO_Left_Tab => deck::focus_next(true),
            Keysym::Up => deck::focus_towards(Direction::Up),
            Keysym::Down => deck::focus_towards(Direction::Down),
            Keysym::Left if !on_volume => deck::focus_towards(Direction::Left),
            Keysym::Right if !on_volume => deck::focus_towards(Direction::Right),
            Keysym::Left | Keysym::Right => {
                if let Some(volume) = self
                    .audio
                    .snapshot
                    .default_output
                    .as_ref()
                    .and_then(|d| d.volume_percent)
                    .map(|v| self.deck_mutation.requested_volume.unwrap_or(v))
                {
                    let next = if keysym == Keysym::Left {
                        volume.saturating_sub(5)
                    } else {
                        volume.saturating_add(5).min(100)
                    };
                    self.dispatch_deck_action(qh, QuickSettingsHit::Volume(next));
                }
            }
            Keysym::Return | Keysym::KP_Enter | Keysym::space => {
                if let Some(action) = deck::focused_action() {
                    if !matches!(action, QuickSettingsHit::Volume(_)) {
                        self.dispatch_deck_action(qh, action);
                    }
                } else {
                    deck::focus_next(false);
                }
            }
            _ => {}
        }
        self.draw_network_popup(qh, RepaintReason::Keyboard);
    }
}
