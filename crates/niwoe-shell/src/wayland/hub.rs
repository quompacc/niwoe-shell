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

    /// Open the search in the middle of the screen, or close it.
    pub(crate) fn toggle_search(&mut self, qh: &QueueHandle<Self>) {
        if self.hub_visible() && self.hub.central {
            self.toggle_launcher();
            return;
        }
        if !self.launcher.state.open {
            self.toggle_launcher();
        } else if !self.hub_visible() {
            self.launcher.window_picker = None;
            self.return_to_hub(qh);
        }
        self.launcher.search_query.clear();
        self.launcher.hub_hovered = None;
        self.launcher.hub_search_active = true;
        self.launcher.start.menu = None;
        self.hub = hub_state::HubState {
            central: true,
            ..Default::default()
        };
        self.launcher.dirty = true;
        self.invalidate_bars();
    }

    /// The result list is shown: a query, or "Alle Programme".
    pub(crate) fn hub_listing(&self) -> bool {
        self.launcher.hub_search_active
            || self.hub.all_apps
            || self.hub.clipboard
            || self.hub.central
    }

    pub(crate) fn hub_results(&self) -> Vec<hub_state::ResultRow> {
        if self.hub.central && self.launcher.search_query.is_empty() {
            return Vec::new();
        }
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
            self.rest_target(index)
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
            let stops = if self.start_visible() {
                self.start_stops()
            } else {
                self.hub_rest_order().len()
            };
            (0..stops).find(|&i| self.rest_target(i).as_ref() == Some(&target))
        };
        self.launcher.hub_hovered = None;
    }

    /// The keyboard order at rest.
    fn hub_rest_order(&self) -> crate::hub_view::RestOrder {
        crate::hub_view::RestOrder::new(self.bar.pinned_apps.len(), self.compositor.windows.len())
    }

    /// Read the device card's values on the first open; they do not change.
    /// The shortcuts are read on the first open and after niri reloaded
    /// its configuration, so the search finds them.
    pub(crate) fn prepare_hub(&mut self) {
        if self.launcher.state.open && std::mem::take(&mut self.settings.shortcuts_stale) {
            self.request_settings_refresh(crate::settings_view::SettingsCategory::Shortcuts);
        }
        if self.hub_visible() && self.launcher.hub_hardware.is_none() {
            self.launcher.hub_hardware = Some(crate::sysinfo::hardware::Hardware::gather(
                &self.settings.system_info.os_name,
            ));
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
            Target::AllApps => {
                self.launcher.search_query.clear();
                self.launcher.hub_search_active = false;
                self.hub.all_apps = true;
                self.hub.central = false;
                self.hub.selected = Some(0);
                self.draw_launcher(qh, RepaintReason::Pointer);
                return;
            }
            Target::AllWindows => {
                self.launcher.window_picker = Some(Default::default());
                self.draw_launcher(qh, RepaintReason::Pointer);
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
                self.hub.central = false;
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

    /// Back from a query or "Alle Programme" to the Hub at rest.
    fn leave_hub_listing(&mut self) {
        self.launcher.hub_search_active = false;
        self.hub.all_apps = false;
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
            Keysym::Escape if listing && !self.hub.central => self.leave_hub_listing(),
            Keysym::Escape => {
                self.close_launcher_after_launch(qh, RepaintReason::Keyboard);
                return true;
            }
            Keysym::BackSpace => {
                self.launcher.search_query.pop();
                if self.launcher.search_query.is_empty()
                    && !self.hub.all_apps
                    && !self.hub.clipboard
                    && !self.hub.central
                {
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
                    self.hub.selected.and_then(|i| self.rest_target(i))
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
                self.hub.selected = if listing {
                    next_result(self.hub.selected, self.hub_results().len(), key)
                } else {
                    let order = self.hub_rest_order();
                    next_rest(
                        self.hub.selected,
                        order.tiles,
                        order.len() - order.tiles,
                        key,
                    )
                };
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
                self.hub.all_apps = false;
                self.launcher.search_query.push(c);
                self.hub.selected = Some(0);
            }
        }
        self.launcher.hub_hovered = None;
        self.draw_launcher(qh, RepaintReason::Keyboard);
        true
    }

    /// The target of a stop at rest.
    fn rest_target(&self, index: usize) -> Option<Target> {
        if self.start_visible() {
            return self.start_target(index);
        }
        self.hub_rest_order()
            .target(index, &self.compositor.windows)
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
        let listing = self.hub_listing();
        let hit = |shell: &Self| -> Option<(Option<usize>, Target)> {
            if listing {
                let rows = shell.hub_results();
                let i = crate::hub_view::search::hit_result(
                    x,
                    y,
                    width,
                    height,
                    &rows,
                    shell.hub.selected.unwrap_or(0),
                )?;
                Some((Some(i), rows[i].target.clone()))
            } else {
                crate::hub_view::hit_rest(
                    x,
                    y,
                    width,
                    shell.bar.pinned_apps.len(),
                    &shell.compositor.windows,
                )
            }
        };
        match event {
            PointerEventKind::Motion { .. } => {
                let hovered = hit(self).and_then(|(i, _)| i);
                if self.launcher.hub_hovered == hovered {
                    return true;
                }
                self.launcher.hub_hovered = hovered;
            }
            PointerEventKind::Axis { vertical, .. } if listing => {
                let Some(back) = hub_state::scroll_back(vertical.discrete, vertical.absolute)
                else {
                    return true;
                };
                let key = if back { Keysym::Up } else { Keysym::Down };
                self.hub.selected = next_result(self.hub.selected, self.hub_results().len(), key);
            }
            PointerEventKind::Press { button: 0x111, .. } => {
                if let Some((Some(index), _)) = hit(self) {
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
                let install = listing
                    .then(|| {
                        crate::hub_view::search::hit_install(
                            x,
                            y,
                            width,
                            height,
                            &self.hub_results(),
                            self.hub.selected.unwrap_or(0),
                        )
                    })
                    .flatten();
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

/// Move over the tiles (a grid), then the other stops at rest (a list, see
/// `RestOrder`).
fn next_rest(current: Option<usize>, tiles: usize, rows: usize, key: Keysym) -> Option<usize> {
    let count = tiles + rows;
    if count == 0 {
        return None;
    }
    let Some(i) = current.filter(|&i| i < count) else {
        let back = matches!(
            key,
            Keysym::ISO_Left_Tab | Keysym::Left | Keysym::Up | Keysym::End
        );
        return Some(if back { count - 1 } else { 0 });
    };
    let columns = niwoe_tokens::Hub::DEFAULT.tile_columns as usize;
    Some(match key {
        Keysym::Home => 0,
        Keysym::End => count - 1,
        Keysym::Up if i < tiles => i.checked_sub(columns).unwrap_or(i),
        // From the last row of tiles down to the store's card below them.
        Keysym::Down if i < tiles => (i + columns).min(tiles),
        Keysym::Up | Keysym::Left | Keysym::ISO_Left_Tab | Keysym::Page_Up => {
            i.checked_sub(1).unwrap_or(count - 1)
        }
        _ => (i + 1) % count,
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

    #[test]
    fn rest_moves_over_the_tile_grid_then_the_windows() {
        // Eight tiles in two rows of four, then three windows.
        assert_eq!(next_rest(None, 8, 3, Keysym::Tab), Some(0));
        assert_eq!(next_rest(None, 8, 3, Keysym::ISO_Left_Tab), Some(10));
        assert_eq!(next_rest(Some(1), 8, 3, Keysym::Down), Some(5));
        // Below the last row of tiles: the first stop after them.
        assert_eq!(next_rest(Some(5), 8, 3, Keysym::Down), Some(8));
        assert_eq!(next_rest(Some(5), 8, 3, Keysym::Up), Some(1));
        assert_eq!(next_rest(Some(7), 8, 3, Keysym::Right), Some(8));
        assert_eq!(next_rest(Some(10), 8, 3, Keysym::Down), Some(0));
        assert_eq!(next_rest(Some(0), 0, 0, Keysym::Down), None);
    }

    /// Tab walks every stop at rest once, the store's card right after the
    /// tiles, then "Alle Programme ›", and Shift+Tab walks back the same way.
    #[test]
    fn tab_reaches_every_link_at_rest() {
        let windows: Vec<_> = (0..5)
            .map(|i| crate::wayland::WindowInfo {
                id: format!("w{i}"),
                workspace: 1,
                output: None,
                workspace_name: None,
                title: String::new(),
                app_id: None,
                minimized: false,
            })
            .collect();
        let order = crate::hub_view::RestOrder::new(8, windows.len());
        let others = order.len() - order.tiles;
        let mut seen = Vec::new();
        let mut at = None;
        for _ in 0..order.len() {
            at = next_rest(at, order.tiles, others, Keysym::Tab);
            seen.push(order.target(at.unwrap(), &windows).unwrap());
        }
        assert_eq!(
            seen[order.tiles],
            Target::Store(crate::store::Section::Discover)
        );
        assert_eq!(seen[order.tiles + 1], Target::AllApps);
        assert_eq!(
            seen[order.chip(0)],
            Target::Settings(crate::hub_view::SETTINGS_CHIPS[0])
        );
        // Down from a tile leads to the card below the tiles.
        assert_eq!(
            next_rest(Some(1), order.tiles, others, Keysym::Down),
            Some(order.store())
        );
        for target in [
            Target::AllApps,
            Target::AllWindows,
            Target::SettingsHome,
            Target::Settings(crate::settings_view::SettingsCategory::Shortcuts),
        ] {
            assert!(seen.contains(&target), "{target:?} not reached by Tab");
        }
        assert_eq!(next_rest(at, order.tiles, others, Keysym::Tab), Some(0));
        let mut back = Vec::new();
        let mut at = None;
        for _ in 0..order.len() {
            at = next_rest(at, order.tiles, others, Keysym::ISO_Left_Tab);
            back.push(order.target(at.unwrap(), &windows).unwrap());
        }
        back.reverse();
        assert_eq!(back, seen);
    }
}
