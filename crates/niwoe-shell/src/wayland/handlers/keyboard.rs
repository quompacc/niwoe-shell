use smithay_client_toolkit::{
    seat::keyboard::{KeyEvent, KeyboardHandler, Keysym, Modifiers},
    shell::WaylandSurface,
};
use tracing::debug;
use wayland_client::{
    protocol::{wl_keyboard, wl_surface},
    Connection, QueueHandle,
};

use crate::wayland::{CommitReason, RepaintReason, SurfaceKind};

use super::NiwoeShell;

mod control_center_navigation;
mod workspace_navigation;

impl KeyboardHandler for NiwoeShell {
    fn enter(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        surface: &wl_surface::WlSurface,
        _: u32,
        _: &[u32],
        _: &[Keysym],
    ) {
        self.seat.keyboard_focus = if self.surfaces.launcher.layer.wl_surface() == surface {
            SurfaceKind::Launcher
        } else if self.surfaces.calendar.layer.wl_surface() == surface {
            SurfaceKind::Calendar
        } else if self.surfaces.workspace.layer.wl_surface() == surface {
            SurfaceKind::WorkspacePopup
        } else if self.surfaces.network.layer.wl_surface() == surface {
            SurfaceKind::NetworkPopup
        } else if self.surfaces.panel.layer.wl_surface() == surface {
            SurfaceKind::Panel
        } else if self.surfaces.desktop_menu.layer.wl_surface() == surface {
            SurfaceKind::DesktopMenu
        } else {
            SurfaceKind::None
        };
        if self.launcher.state.open {
            debug!(
                "launcher keyboard focus enter: focus={:?} open={} configured={}",
                self.seat.keyboard_focus,
                self.launcher.state.open,
                self.surfaces.launcher.configured
            );
        }
    }

    fn leave(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: &wl_surface::WlSurface,
        _: u32,
    ) {
        if self.launcher.state.open {
            debug!(
                "launcher keyboard focus leave: previous={:?} open={}",
                self.seat.keyboard_focus, self.launcher.state.open
            );
        }
        self.seat.keyboard_focus = SurfaceKind::None;
    }

    fn press_key(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        let is_escape = event.keysym == Keysym::Escape;

        if self.notifications.history_open && is_escape {
            self.close_notification_history(qh);
            return;
        }

        // ── Wi-Fi password modal: also grabs the keyboard. Enter connects, Esc
        // cancels, BackSpace edits, printable keys append. All keys are
        // swallowed so the password never leaks to the surface behind it.
        if self.wifi_modal.open {
            if is_escape {
                self.close_wifi_password_modal();
                self.draw_panel(qh, RepaintReason::Keyboard);
                return;
            }
            let is_enter = event.keysym == Keysym::Return || event.keysym == Keysym::KP_Enter;
            if is_enter {
                self.submit_wifi_password_modal();
                self.draw_panel(qh, RepaintReason::Keyboard);
                return;
            }
            if event.keysym == Keysym::BackSpace {
                self.wifi_modal.input.pop();
                self.draw_wifi_modal(qh, RepaintReason::Keyboard);
                return;
            }
            if let Some(ch) = event.keysym.key_char().filter(|c| !c.is_control()) {
                self.wifi_modal.input.push(ch);
                self.draw_wifi_modal(qh, RepaintReason::Keyboard);
            }
            return;
        }

        // ── Popup / context-menu dismissals ──────────────────────────────────
        if is_escape && self.launcher.context_menu.is_some() {
            self.launcher.context_menu = None;
            self.draw_launcher(qh, RepaintReason::Keyboard);
            return;
        }

        // ── Desktop context menu: full keyboard navigation ────────────────────
        if self.desktop_menu.open {
            let is_down = event.keysym == Keysym::Down;
            let is_up = event.keysym == Keysym::Up;
            let is_right = event.keysym == Keysym::Right;
            let is_left = event.keysym == Keysym::Left;
            let is_enter = event.keysym == Keysym::Return || event.keysym == Keysym::KP_Enter;

            if is_escape {
                if self
                    .desktop_menu
                    .context
                    .as_ref()
                    .is_some_and(|m| m.submenu_open)
                {
                    // First Esc: close submenu only
                    if let Some(ref mut menu) = self.desktop_menu.context {
                        menu.submenu_open = false;
                        menu.submenu_hover_idx = None;
                    }
                    self.resize_desktop_menu_surface(false);
                    self.draw_desktop_menu(qh, RepaintReason::Keyboard);
                } else {
                    // Second Esc (or no submenu): close whole menu
                    self.close_desktop_menu();
                }
                return;
            }

            let n_main = crate::context_menu::desktop_item_list().len();
            let n_sub = crate::context_menu::submenu_items().len();
            let submenu_open = self
                .desktop_menu
                .context
                .as_ref()
                .is_some_and(|m| m.submenu_open);

            if is_down || is_up {
                if submenu_open {
                    if let Some(ref mut menu) = self.desktop_menu.context {
                        let cur = menu.submenu_hover_idx.unwrap_or(if is_down {
                            n_sub
                        } else {
                            n_sub + 1
                        });
                        menu.submenu_hover_idx = Some(if is_down {
                            if cur + 1 < n_sub {
                                cur + 1
                            } else {
                                0
                            }
                        } else {
                            if cur > 0 {
                                cur - 1
                            } else {
                                n_sub - 1
                            }
                        });
                    }
                } else {
                    if let Some(ref mut menu) = self.desktop_menu.context {
                        let cur =
                            menu.hover_idx
                                .unwrap_or(if is_down { n_main } else { n_main + 1 });
                        let next = if is_down {
                            if cur + 1 < n_main {
                                cur + 1
                            } else {
                                0
                            }
                        } else {
                            if cur > 0 {
                                cur - 1
                            } else {
                                n_main - 1
                            }
                        };
                        menu.hover_idx = Some(next);
                        // Auto-open submenu when Settings item is reached
                        if next == crate::context_menu::SETTINGS_ITEM_IDX {
                            menu.submenu_open = true;
                            menu.submenu_hover_idx = Some(0);
                        } else {
                            menu.submenu_open = false;
                            menu.submenu_hover_idx = None;
                        }
                    }
                    let new_submenu = self
                        .desktop_menu
                        .context
                        .as_ref()
                        .is_some_and(|m| m.submenu_open);
                    if new_submenu != submenu_open {
                        self.resize_desktop_menu_surface(new_submenu);
                    }
                }
                self.draw_desktop_menu(qh, RepaintReason::Keyboard);
                return;
            }

            if is_right && !submenu_open {
                if self
                    .desktop_menu
                    .context
                    .as_ref()
                    .is_some_and(|m| m.hover_idx == Some(crate::context_menu::SETTINGS_ITEM_IDX))
                {
                    if let Some(ref mut menu) = self.desktop_menu.context {
                        menu.submenu_open = true;
                        menu.submenu_hover_idx = Some(0);
                    }
                    self.resize_desktop_menu_surface(true);
                    self.draw_desktop_menu(qh, RepaintReason::Keyboard);
                }
                return;
            }

            if is_left && submenu_open {
                if let Some(ref mut menu) = self.desktop_menu.context {
                    menu.submenu_open = false;
                    menu.submenu_hover_idx = None;
                }
                self.resize_desktop_menu_surface(false);
                self.draw_desktop_menu(qh, RepaintReason::Keyboard);
                return;
            }

            if is_enter {
                if submenu_open {
                    let sub_action = self
                        .desktop_menu
                        .context
                        .as_ref()
                        .and_then(|m| m.submenu_hover_idx)
                        .and_then(|idx| crate::context_menu::submenu_items().get(idx).map(|i| i.1));
                    self.close_desktop_menu();
                    if let Some(sub) = sub_action {
                        self.handle_settings_sub_action(qh, sub);
                    }
                } else {
                    let action = self
                        .desktop_menu
                        .context
                        .as_ref()
                        .and_then(|m| m.hover_idx)
                        .and_then(|idx| {
                            crate::context_menu::desktop_item_list()
                                .get(idx)
                                .map(|i| i.1)
                        });
                    self.close_desktop_menu();
                    if let Some(action) = action {
                        self.handle_desktop_context_menu_action(qh, action);
                    }
                }
                return;
            }

            // Any other key closes the menu
            if event.keysym.key_char().is_none() {
                return;
            }
            return;
        }
        if self.shared_popup.is_network()
            && self.network.popup_tab == crate::network_popup::NetworkTab::Status
            && !is_escape
        {
            use crate::quick_settings_popup::{self as deck, QuickSettingsHit};
            match event.keysym {
                Keysym::Tab | Keysym::Down => deck::focus_next(false),
                Keysym::ISO_Left_Tab | Keysym::Up => deck::focus_next(true),
                Keysym::Left | Keysym::Right => {
                    if matches!(deck::focused_action(), Some(QuickSettingsHit::Volume(_))) {
                        if let Some(volume) = self
                            .audio
                            .snapshot
                            .default_output
                            .as_ref()
                            .and_then(|d| d.volume_percent)
                            .map(|v| self.deck_mutation.requested_volume.unwrap_or(v))
                        {
                            let next = if event.keysym == Keysym::Left {
                                volume.saturating_sub(5)
                            } else {
                                volume.saturating_add(5).min(100)
                            };
                            self.dispatch_deck_action(qh, QuickSettingsHit::Volume(next));
                        }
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
            return;
        }
        if self.shared_popup.is_network() && is_escape {
            self.close_network_popup(CommitReason::Input);
            self.draw_panel(qh, RepaintReason::Keyboard);
            return;
        }
        if self.shared_popup.is_audio() && is_escape {
            self.close_audio_popup(CommitReason::Input);
            self.draw_panel(qh, RepaintReason::Keyboard);
            return;
        }
        if self.workspace_popup.open {
            self.workspace_navigation_key(qh, event.keysym);
            return;
        }
        if self.calendar.open && is_escape {
            self.close_calendar_popup(CommitReason::Input);
            self.draw_panel(qh, RepaintReason::Keyboard);
            if !self.launcher.state.open {
                return;
            }
        }

        if !self.launcher.state.open {
            return;
        }

        // (Wi-Fi password entry is handled by the centered modal above, which
        // grabs the keyboard; the Settings page no longer captures it inline.)

        // ── "Arbeitsbereiche": a new name is being typed ─────────────────────
        if self.launcher.settings_open
            && self.settings.category == crate::settings_view::SettingsCategory::Workspaces
            && self.workspace_settings.rename.is_some()
        {
            self.workspace_rename_key(qh, event.keysym);
            return;
        }

        // ── Settings view: type-to-search; Escape clears then exits ───────────
        if self.control_center_key(qh, event.keysym) {
            return;
        }
        if self.panel_settings_visible() {
            self.panel_form_key(qh, event.keysym);
            return;
        }

        if self.launcher.settings_open {
            if is_escape {
                if !self.settings.search.is_empty() {
                    self.edit_settings_search(String::clear);
                } else {
                    self.close_settings(qh, RepaintReason::Keyboard);
                    return;
                }
                self.draw_launcher(qh, RepaintReason::Keyboard);
                return;
            }
            if event.keysym == Keysym::BackSpace {
                self.edit_settings_search(|query| {
                    query.pop();
                });
                self.draw_launcher(qh, RepaintReason::Keyboard);
                return;
            }
            if let Some(ch) = event.keysym.key_char().filter(|c| !c.is_control()) {
                self.edit_settings_search(|query| query.push(ch));
                self.draw_launcher(qh, RepaintReason::Keyboard);
            }
            return;
        }

        if self.hub_key(qh, event.keysym) {
            return;
        }

        if self.window_picker_key(qh, event.keysym) {
            return;
        }
        if is_escape {
            self.close_launcher_after_launch(qh, RepaintReason::Keyboard);
        }
    }

    fn release_key(
        &mut self,
        _: &Connection,
        qh: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        _: KeyEvent,
    ) {
        // A key may have opened or closed the Hub, the calendar or a menu.
        self.sync_panel_open_state(qh);
    }

    fn update_modifiers(
        &mut self,
        _: &Connection,
        _: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _serial: u32,
        _: Modifiers,
        _layout: u32,
    ) {
    }
}
