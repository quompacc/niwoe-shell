//! The page "Benutzer" and the event loop: clicks, typing, and the change
//! on its worker.

use smithay_client_toolkit::seat::keyboard::Keysym;

use super::*;
use crate::settings_view::SettingsCategory;
use crate::users::{Action, Edit, Field, UserState};
use crate::wayland::shell::Prompt;
use crate::yubikeys::{self, Step};

impl NiwoeShell {
    pub(crate) fn user_action(&mut self, qh: &QueueHandle<Self>, action: Action) {
        self.page.settings.nav.widget_focus = None;
        match (action, &self.settings.user_accounts) {
            (Action::Stick(action), _) => self.stick_action(action),
            (Action::Edit(field), UserState::Ready(accounts)) => {
                self.settings.user_edit = Some(Edit::new(field, accounts));
            }
            (Action::Save, _) => self.save_user_edit(),
            _ => self.settings.user_edit = None,
        }
        self.draw_settings(qh, RepaintReason::Pointer);
    }

    /// Whether the page takes the keys.
    pub(crate) fn typing_user_detail(&self) -> bool {
        self.page.settings.is_open()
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
        self.draw_settings(qh, RepaintReason::Keyboard);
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
        if change.field == Field::Stick {
            self.open_connection_prompt(Prompt::Stick(change.value));
            return;
        }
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

    fn stick_action(&mut self, action: yubikeys::Action) {
        let UserState::Ready(accounts) = &self.settings.user_accounts else {
            return;
        };
        match action {
            yubikeys::Action::OpenPasswords => yubikeys::open_passwords(),
            yubikeys::Action::Remove(at) => {
                if let Some(stick) = accounts.sticks.own.get(at) {
                    self.change_sticks(yubikeys::Change::Remove(stick.id().to_owned()));
                }
            }
            yubikeys::Action::Switch(place, on) => {
                self.change_sticks(yubikeys::Change::Switch(place, on));
            }
        }
    }

    /// The password was typed: root checks it and waits for the touch.
    pub(crate) fn enrol_stick(&mut self, name: String, password: niwoe_sys::password::Password) {
        if self.change_sticks(yubikeys::Change::Add { name, password }) {
            self.show_stick_step(Some(Step::Checking));
            let qh = self.qh.clone();
            self.draw_settings(&qh, RepaintReason::Ipc);
        }
    }

    /// One at a time; false when something else is still going on.
    fn change_sticks(&mut self, change: yubikeys::Change) -> bool {
        let category = SettingsCategory::Users;
        let free = self.settings.refresh_inflight.insert(category);
        if free {
            let tx = self.settings.refresh_tx.clone();
            crate::settings_refresh::spawn_stick_change(change, tx);
        }
        free
    }

    pub(crate) fn show_stick_step(&mut self, step: Option<Step>) {
        if let UserState::Ready(accounts) = &mut self.settings.user_accounts {
            accounts.sticks.step = step;
            accounts.notice = Default::default();
        }
    }
}
