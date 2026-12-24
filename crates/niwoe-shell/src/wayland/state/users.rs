//! The page "Benutzer" and the event loop: clicks, typing, and the change
//! on its worker.

use smithay_client_toolkit::seat::keyboard::Keysym;

use super::*;
use crate::settings_view::SettingsCategory;
use crate::users::{Action, Edit, UserState};

impl NiwoeShell {
    pub(crate) fn user_action(&mut self, qh: &QueueHandle<Self>, action: Action) {
        self.settings.control_center_nav.widget_focus = None;
        match (action, &self.settings.user_accounts) {
            (Action::Edit(field), UserState::Ready(accounts)) => {
                self.settings.user_edit = Some(Edit::new(field, accounts));
            }
            (Action::Save, _) => self.save_user_edit(),
            _ => self.settings.user_edit = None,
        }
        self.launcher.dirty = true;
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// Whether the page takes the keys.
    pub(crate) fn typing_user_detail(&self) -> bool {
        self.launcher.settings_open
            && self.settings.user_edit.is_some()
            // Also when the search led here.
            && self.effective_settings_category() == SettingsCategory::Users
    }

    /// A key while a detail is typed: Enter saves it, Esc drops it.
    pub(crate) fn user_edit_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) {
        match (keysym, self.settings.user_edit.as_mut()) {
            (Keysym::Return | Keysym::KP_Enter, _) => self.save_user_edit(),
            (Keysym::Escape, _) => self.settings.user_edit = None,
            (Keysym::BackSpace, Some(edit)) => edit.pop(),
            (_, Some(edit)) => {
                if let Some(c) = keysym.key_char() {
                    edit.push(c);
                }
            }
            _ => {}
        }
        self.launcher.dirty = true;
        self.draw_launcher(qh, RepaintReason::Keyboard);
    }

    fn save_user_edit(&mut self) {
        let UserState::Ready(accounts) = &self.settings.user_accounts else {
            return;
        };
        let Some(edit) = self.settings.user_edit.as_mut() else {
            return;
        };
        let Some(change) = edit.change() else {
            return;
        };
        let same = accounts.value(change.field) == change.value;
        self.settings.user_edit = None;
        // One at a time: a second password dialog would only confuse.
        if !same
            && self
                .settings
                .refresh_inflight
                .insert(SettingsCategory::Users)
        {
            let tx = self.settings.refresh_tx.clone();
            crate::settings_refresh::spawn_user_change(change, tx);
        }
    }
}
