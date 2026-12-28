//! Ctrl+A, C and X in the search fields of the Hub, the settings and the
//! store. They have no caret to move: what is marked is always all of it.

use smithay_client_toolkit::seat::keyboard::Keysym;
use wayland_client::QueueHandle;

use crate::control_center::Area;
use crate::glass_kit::QUERY_MARKED;
use crate::settings_view::SettingsCategory;
use crate::wayland::{NiwoeShell, RepaintReason};

impl NiwoeShell {
    /// The search field that has the keyboard. The same order as
    /// `route_key`: whatever takes the keys before it has no such field.
    fn searched(&mut self) -> Option<&mut String> {
        let covered = self.wifi_modal.open
            || self.desktop_menu.open
            || self.workspace_popup.open
            || self.shared_popup.is_network()
            || self.shared_popup.is_status_notifier_menu();
        if covered {
            return None;
        }
        if self.launcher.state.open {
            return Some(&mut self.launcher.search_query);
        }
        if self.focused_page()? == Area::Store {
            return Some(&mut self.store.query);
        }
        let form = match self.effective_settings_category() {
            SettingsCategory::Workspaces => self.workspace_settings.rename.is_some(),
            SettingsCategory::Backup => crate::backup::action::typing(),
            _ => self.typing_clock() || self.typing_user_detail(),
        };
        (!form).then_some(&mut self.settings.search)
    }

    /// Ctrl with a letter; true when it was one of these.
    pub(super) fn search_shortcut(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) -> bool {
        let letter = keysym.key_char().map(|c| c.to_ascii_lowercase());
        let Some(letter @ ('a' | 'c' | 'x')) = letter else {
            return false;
        };
        let Some(query) = self.searched().filter(|query| !query.is_empty()) else {
            return true;
        };
        let text = query.clone();
        if letter != 'a' {
            self.clipboard.copy_text(&text, qh);
        }
        match letter {
            'a' => {
                QUERY_MARKED.set(true);
                self.draw_launcher(qh, RepaintReason::Keyboard);
                if let Some(area) = self.focused_page() {
                    self.draw_page(qh, area, RepaintReason::Keyboard);
                }
            }
            'x' => {
                QUERY_MARKED.set(true);
                self.route_key(qh, Keysym::BackSpace);
            }
            _ => {}
        }
        true
    }

    /// Before a key is typed: over a marked query it goes first. One
    /// character stays when BackSpace itself is on its way.
    pub(super) fn replace_marked(&mut self, keysym: Keysym) {
        // Shift alone, on the way to a capital, changes nothing.
        if keysym.is_modifier_key() || !QUERY_MARKED.replace(false) {
            return;
        }
        let back = keysym == Keysym::BackSpace;
        if !back && keysym.key_char().is_none_or(char::is_control) {
            return;
        }
        if let Some(query) = self.searched() {
            keep_for(query, back);
        }
    }
}

fn keep_for(query: &mut String, back: bool) {
    let first = query.chars().next().filter(|_| back);
    query.clear();
    query.extend(first);
}

#[cfg(test)]
mod tests {
    #[test]
    fn a_marked_query_goes_as_a_whole() {
        let mut query = "Über".to_string();
        super::keep_for(&mut query, true);
        // BackSpace takes the last one and does what follows from it.
        assert_eq!(query, "Ü");
        super::keep_for(&mut query, false);
        assert_eq!(query, "");
    }
}
