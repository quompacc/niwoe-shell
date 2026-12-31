use super::{CommitReason, NiwoeShell, RepaintReason};
use crate::hub_state::{self, Target};
use smithay_client_toolkit::seat::{keyboard::Keysym, pointer::PointerEventKind};
use wayland_client::QueueHandle;

/// Rows a Page Up / Page Down jumps in the result list.
const PAGE_STEP: usize = 5;

impl NiwoeShell {
    pub(crate) fn hub_visible(&self) -> bool {
        self.launcher.state.open
            && self.launcher.window_picker.is_none()
            && self.launcher.welcome.is_none()
    }

    /// The result list is shown: a query, or what was copied.
    pub(crate) fn hub_listing(&self) -> bool {
        self.launcher.hub_search_active || self.hub.clipboard
    }

    pub(crate) fn hub_results(&self) -> Vec<hub_state::ResultRow> {
        if self.hub.clipboard {
            let clipboard = &self.clipboard;
            return clipboard
                .history
                .rows(&self.launcher.search_query, clipboard.on());
        }
        hub_state::search(
            &hub_state::Sources {
                windows: &self.compositor.windows,
                apps: &self.launcher.state.apps,
                hidden: &self.launcher.hidden_execs,
                shortcuts: self.settings.shortcuts.shown(),
                store: &self.store.programs,
            },
            &self.launcher.search_query,
        )
    }

    /// What the selection points at, so it can follow its item when niri
    /// reorders windows.
    pub(crate) fn hub_selection_target(&self) -> Option<Target> {
        self.hub_target(self.hub.selected?)
    }

    /// What the stop or row `index` stands for.
    pub(crate) fn hub_target(&self, index: usize) -> Option<Target> {
        if !self.hub_visible() {
            return None;
        }
        if self.hub_listing() {
            self.hub_results().get(index).map(|r| r.target.clone())
        } else {
            self.start_target(index)
        }
    }

    pub(crate) fn reconcile_hub_selection(&mut self, target: Option<Target>) {
        let Some(target) = target else {
            return;
        };
        self.hub.selected = if self.hub_listing() {
            let rows = self.hub_results();
            rows.iter()
                .position(|r| r.target == target)
                .or_else(|| (!rows.is_empty()).then_some(0))
        } else {
            (0..self.start_stops()).find(|&i| self.start_target(i).as_ref() == Some(&target))
        };
        self.launcher.hub_hovered = None;
    }

    /// The shortcuts are read on the first open and after niri reloaded
    /// its configuration, so the search finds them.
    pub(crate) fn prepare_hub(&mut self) {
        if self.launcher.state.open && std::mem::take(&mut self.settings.shortcuts_stale) {
            self.request_settings_refresh(crate::settings_view::SettingsCategory::Shortcuts);
        }
    }

    pub(crate) fn activate_hub_target(&mut self, qh: &QueueHandle<Self>, target: Target) {
        match target {
            Target::Pinned(index) => {
                self.handle_panel_click(qh, super::ClickAction::LaunchPinnedApp(index));
            }
            Target::Window(id) => {
                if !self.compositor.windows.iter().any(|w| w.id == id) {
                    return;
                }
                self.niri_focus_window(&id);
            }
            Target::App(id) => {
                let Some(app) = self
                    .launcher
                    .state
                    .apps
                    .iter()
                    .find(|app| hub_state::app_identity(app) == id)
                    .cloned()
                else {
                    return;
                };
                crate::launcher::LauncherState::launch_desktop_app(app);
            }
            Target::Settings(category) => {
                self.open_settings_category(qh, category);
                return;
            }
            Target::Shortcut(_) => {
                self.open_settings_category(qh, crate::settings_view::SettingsCategory::Shortcuts);
                return;
            }
            Target::SettingsHome => {
                self.open_settings_category(qh, self.settings.category);
                return;
            }
            Target::Store(section) => {
                self.open_store(qh, section);
                return;
            }
            Target::StoreProgram(package) => {
                self.open_store(qh, crate::store::Section::Discover);
                self.open_store_program(qh, &package);
                return;
            }
            Target::StoreSearch(query) => {
                self.open_store_search(qh, query);
                return;
            }
            Target::Clipboard => {
                self.show_clipboard();
                self.draw_launcher(qh, RepaintReason::Pointer);
                return;
            }
            Target::Clip(id) => self.choose_clip(qh, id),
            Target::File(file) => self.open_recent_file(&file),
            Target::Session(session) => {
                // It closes the menu itself, or asks for a second click.
                if let Some((action, _)) = session.action() {
                    self.dispatch_power_action(qh, action);
                }
                return;
            }
            Target::ClipClear => {
                self.clear_clips();
                self.draw_launcher(qh, RepaintReason::Pointer);
                return;
            }
            Target::ClipSwitch => {
                self.switch_clipboard_history();
                self.draw_launcher(qh, RepaintReason::Pointer);
                return;
            }
        }
        self.close_launcher_after_launch(qh, RepaintReason::Keyboard);
    }

    /// Back from a list to the Hub at rest.
    fn leave_hub_listing(&mut self) {
        self.launcher.hub_search_active = false;
        self.hub.clipboard = false;
        self.launcher.search_query.clear();
        self.hub.selected = None;
        self.launcher.hub_hovered = None;
    }

    pub(crate) fn hub_key(&mut self, qh: &QueueHandle<Self>, key: Keysym) -> bool {
        if !self.hub_visible() {
            return false;
        }
        if key == Keysym::F6 {
            return false;
        }
        if self.launcher.start.menu.is_some() {
            self.start_menu_key(qh, key);
            return true;
        }
        if self.start_key(qh, key) {
            return true;
        }
        if key == Keysym::Menu {
            self.open_selected_menu(qh);
            return true;
        }
        let listing = self.hub_listing();
        match key {
            Keysym::Escape if listing => self.leave_hub_listing(),
            Keysym::Escape => {
                self.close_launcher_after_launch(qh, RepaintReason::Keyboard);
                return true;
            }
            Keysym::BackSpace => {
                self.launcher.search_query.pop();
                if self.launcher.search_query.is_empty() && !self.hub.clipboard {
                    self.leave_hub_listing();
                } else {
                    self.hub.selected = Some(0);
                }
            }
            Keysym::Delete if self.hub.clipboard => {
                if let Some(Target::Clip(id)) = self.hub_selection_target() {
                    self.forget_clip(id);
                    let last = self.hub_results().len().saturating_sub(1);
                    self.hub.selected = self.hub.selected.map(|i| i.min(last));
                }
            }
            Keysym::Return | Keysym::KP_Enter => {
                let target = if listing {
                    self.hub_results()
                        .get(self.hub.selected.unwrap_or(0))
                        .map(|r| r.target.clone())
                } else {
                    self.hub.selected.and_then(|i| self.start_target(i))
                };
                if let Some(target) = target {
                    self.activate_hub_target(qh, target);
                }
                return true;
            }
            Keysym::Left
            | Keysym::Right
            | Keysym::Up
            | Keysym::Down
            | Keysym::Tab
            | Keysym::ISO_Left_Tab
            | Keysym::Home
            | Keysym::End
            | Keysym::Page_Up
            | Keysym::Page_Down => {
                self.hub.selected = next_result(self.hub.selected, self.hub_results().len(), key);
            }
            _ => {
                let Some(c) = key.key_char().filter(|c| !c.is_control()) else {
                    return true;
                };
                if self.launcher.search_query.is_empty() && !self.hub.clipboard {
                    // The hits "Im Store" need the packages; read them
                    // unless a recent read is fresh.
                    crate::store::scan::request(false, crate::store::SCAN_MAX_AGE);
                }
                self.launcher.hub_search_active = true;
                self.launcher.search_query.push(c);
                self.hub.selected = Some(0);
            }
        }
        self.launcher.hub_hovered = None;
        self.draw_launcher(qh, RepaintReason::Keyboard);
        true
    }

    pub(crate) fn hub_pointer(
        &mut self,
        qh: &QueueHandle<Self>,
        event: &PointerEventKind,
        pos: (f64, f64),
        width: u32,
        height: u32,
    ) -> bool {
        if !self.hub_visible() {
            return false;
        }
        let (x, y) = (pos.0 as i32, pos.1 as i32);
        if self.start_visible() {
            self.start_pointer(qh, event, (x, y));
            return true;
        }
        if self.launcher.start.menu.is_some() {
            self.program_menu_pointer(qh, event, (x, y));
            return true;
        }
        let hit = |shell: &Self| -> Option<(usize, Target)> {
            let rows = shell.hub_results();
            let selected = shell.hub.selected.unwrap_or(0);
            let i = crate::hub_view::search::hit_result(x, y, width, height, &rows, selected)?;
            Some((i, rows[i].target.clone()))
        };
        match event {
            PointerEventKind::Motion { .. } => {
                let hovered = hit(self).map(|(i, _)| i);
                if self.launcher.hub_hovered == hovered {
                    return true;
                }
                self.launcher.hub_hovered = hovered;
            }
            PointerEventKind::Axis { vertical, .. } => {
                let Some(back) = hub_state::scroll_back(vertical.discrete, vertical.absolute)
                else {
                    return true;
                };
                let key = if back { Keysym::Up } else { Keysym::Down };
                self.hub.selected = next_result(self.hub.selected, self.hub_results().len(), key);
            }
            PointerEventKind::Press { button: 0x111, .. } => {
                if let Some((index, _)) = hit(self) {
                    self.open_program_menu(qh, index, (x, y), false);
                }
                return true;
            }
            PointerEventKind::Release { button: 0x110, .. } => {
                // Only a click whose press also hit the Hub acts: the press
                // that closes a settings page must not launch what lies below.
                if !std::mem::take(&mut self.launcher.hub_press_armed) {
                    return true;
                }
                // "Installieren" on a row "Im Store": install it and show
                // its page, where the progress runs.
                let install = crate::hub_view::search::hit_install(
                    x,
                    y,
                    width,
                    height,
                    &self.hub_results(),
                    self.hub.selected.unwrap_or(0),
                );
                if let Some(package) = install {
                    self.open_store_program(qh, &package);
                    // While the service checks for updates the page waits
                    // with its "Installieren".
                    if !self.store_state().busy() {
                        self.dispatch_store_action(
                            qh,
                            crate::store_view::ids::StoreAction::Install,
                        );
                    }
                    return true;
                }
                if let Some((_, target)) = hit(self) {
                    self.activate_hub_target(qh, target);
                }
                return true;
            }
            _ => return true,
        }
        self.draw_launcher(qh, RepaintReason::Pointer);
        true
    }

    /// Hide the Hub's window content, then start the lock screen.
    pub(crate) fn lock_session(&mut self) -> bool {
        self.discard_hub_on_lock();
        crate::spawn::detached_logged(std::process::Command::new("niwoe-lock"), "niwoe-lock")
    }

    pub(crate) fn discard_hub_on_lock(&mut self) {
        self.launcher.state.close();
        self.surfaces.launcher.layer.set_keyboard_interactivity(
            smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity::OnDemand,
        );
        self.unmap_launcher(CommitReason::Input);
    }
}

/// Move through the result list; it wraps at both ends.
fn next_result(current: Option<usize>, count: usize, key: Keysym) -> Option<usize> {
    if count == 0 {
        return None;
    }
    let last = count - 1;
    let i = current.unwrap_or(0).min(last);
    Some(match key {
        Keysym::Home => 0,
        Keysym::End => last,
        Keysym::Page_Up => i.saturating_sub(PAGE_STEP),
        Keysym::Page_Down => (i + PAGE_STEP).min(last),
        Keysym::Up | Keysym::Left | Keysym::ISO_Left_Tab => i.checked_sub(1).unwrap_or(last),
        _ => {
            if i == last {
                0
            } else {
                i + 1
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn results_wrap_and_page() {
        assert_eq!(next_result(None, 0, Keysym::Down), None);
        assert_eq!(next_result(Some(2), 3, Keysym::Down), Some(0));
        assert_eq!(next_result(Some(0), 3, Keysym::Up), Some(2));
        assert_eq!(next_result(Some(1), 20, Keysym::Page_Down), Some(6));
        assert_eq!(next_result(Some(19), 20, Keysym::Page_Down), Some(19));
        assert_eq!(next_result(Some(7), 3, Keysym::Down), Some(0));
    }
}
