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
mod desktop_menu_navigation;
mod popup_keys;
mod search_marks;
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
        } else if self.screens.iter().any(|s| s.has_bar(surface)) {
            SurfaceKind::Panel
        } else if self.surfaces.desktop_menu.layer.wl_surface() == surface {
            SurfaceKind::DesktopMenu
        } else if self
            .page
            .window()
            .is_some_and(|page| page.window.wl_surface() == surface)
        {
            SurfaceKind::Page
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
        self.seat.ctrl = false;
    }

    fn press_key(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        _: &wl_keyboard::WlKeyboard,
        _: u32,
        event: KeyEvent,
    ) {
        if self.seat.ctrl {
            // Ctrl with a letter types nothing.
            match event.keysym {
                Keysym::v | Keysym::V => return self.clipboard.paste(),
                key if self.search_shortcut(qh, key) => return,
                key if key.key_char().is_some_and(|c| !c.is_control()) => return,
                _ => {}
            }
        }
        self.route_key(qh, event.keysym);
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
        modifiers: Modifiers,
        _layout: u32,
    ) {
        self.seat.ctrl = modifiers.ctrl && !modifiers.alt;
    }
}

impl NiwoeShell {
    /// A key for what has the keyboard; pasted text comes this way too.
    pub(crate) fn route_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) {
        self.replace_marked(keysym);
        // Focus moves over the layout of the draw, at its scale.
        let page = self.page.window().filter(|_| self.page_focused());
        let _scale = niwoe_ui::scale::enter(page.map_or_else(
            || self.surfaces.launcher.drawing_scale(),
            |page| page.drawing_scale(),
        ));
        let is_escape = keysym == Keysym::Escape;

        // ── Wi-Fi password modal: also grabs the keyboard.
        if self.wifi_modal.open {
            self.wifi_modal_key(qh, keysym);
            return;
        }

        if self.desktop_menu.open {
            self.desktop_menu_key(qh, keysym);
            return;
        }
        if self.shared_popup_key(qh, keysym) {
            return;
        }
        if self.workspace_popup.open {
            self.workspace_navigation_key(qh, keysym);
            return;
        }
        if self.calendar.open && is_escape {
            self.close_calendar_popup(CommitReason::Input);
            self.draw_panel(qh, RepaintReason::Keyboard);
            if !self.launcher.state.open {
                return;
            }
        }
        if self.launcher.state.open {
            self.launcher_key(qh, keysym);
        } else if self.page_focused() {
            self.page_key(qh, keysym);
        }
    }

    /// Keys while the Hub is open. Escape at the end closes it.
    fn launcher_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) {
        if self.welcome_key(qh, keysym)
            || self.hub_key(qh, keysym)
            || self.window_picker_key(qh, keysym)
        {
            return;
        }
        if keysym == Keysym::Escape {
            self.close_launcher_after_launch(qh, RepaintReason::Keyboard);
        }
    }

    /// Keys for the settings and the store: a field being typed in, the
    /// page's controls, then its search.
    fn page_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) {
        // ── "Arbeitsflächen": a new name is being typed ─────────────────────
        if self.settings.open
            && self.effective_settings_category()
                == crate::settings_view::SettingsCategory::Workspaces
            && self.workspace_settings.rename.is_some()
        {
            self.workspace_rename_key(qh, keysym);
            return;
        }

        // ── "Datensicherung": the key of a backup is being typed ─────────────
        if self.settings.open
            && self.effective_settings_category() == crate::settings_view::SettingsCategory::Backup
            && crate::backup::action::typing()
        {
            crate::backup::action::press(keysym);
            return;
        }

        if self.typing_clock() {
            self.clock_edit_key(qh, keysym);
            return;
        }
        if self.typing_user_detail() {
            self.user_edit_key(qh, keysym);
            return;
        }

        if self.control_center_key(qh, keysym) {
            return;
        }

        if self.store.open {
            self.store_search_key(qh, keysym);
        } else {
            self.settings_search_key(qh, keysym);
        }
    }

    /// Settings search: Escape clears the query, BackSpace and printable
    /// keys edit it.
    fn settings_search_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) {
        if keysym == Keysym::Escape {
            self.edit_settings_search(String::clear);
            self.draw_page(qh, RepaintReason::Keyboard);
            return;
        }
        if keysym == Keysym::BackSpace {
            self.edit_settings_search(|query| {
                query.pop();
            });
            self.draw_page(qh, RepaintReason::Keyboard);
            return;
        }
        if let Some(ch) = keysym.key_char().filter(|c| !c.is_control()) {
            self.edit_settings_search(|query| query.push(ch));
            self.draw_page(qh, RepaintReason::Keyboard);
        }
    }
}
