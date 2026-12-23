macro_rules! handle_panel_and_popups_pointer {
    ($shell:ident, $qh:ident, $event:ident) => {{
        if $shell.seat.pointer_surface == SurfaceKind::Panel {
            $shell.hover_bar($qh, $event);
            $shell.taskbar_pointer($qh, $event);
            // No continue — Press events must fall through to the ClickZone handler below.
        }

        if $shell.workspace_popup.open
            && $shell.seat.pointer_surface == SurfaceKind::WorkspacePopup
            && matches!($event.kind, PointerEventKind::Motion { .. })
        {
            let pad = crate::POPUP_SHADOW_PAD as f64;
            let new_hover = workspaces::workspace_popup_hover_idx(
                $event.position.0 - pad,
                $event.position.1 - pad,
            );
            if new_hover != $shell.workspace_popup.hover_idx {
                $shell.workspace_popup.hover_idx = new_hover;
                $shell.draw_workspace_popup($qh, RepaintReason::Pointer);
            }
        }

        if let PointerEventKind::Press { button: 0x111, .. } = $event.kind {
            if $shell.seat.pointer_surface == SurfaceKind::Panel {
                let action = $shell
                    .bar_clicks(&$event.surface)
                    .iter()
                    .find(|zone| zone.rect.contains($event.position.0, $event.position.1))
                    .map(|zone| zone.action.clone());
                match action {
                    Some(crate::wayland::ClickAction::ActivateStatusNotifierItem(idx)) => {
                        $shell.handle_status_notifier_context_menu(idx);
                    }
                    Some(crate::wayland::ClickAction::Task(idx)) => {
                        $shell.open_task_menu($qh, idx);
                    }
                    _ => {}
                }
            }
        }

        if $shell.seat.pointer_surface == SurfaceKind::NetworkPopup {
            $shell.hover_bar_menu($qh, $event);
        }

        // Volume OSD: its slider is draggable. Press jumps to the position and
        // starts a drag; motion tracks the pointer; release ends it. Every
        // change resets the auto-hide timer. These events are fully handled
        // here and `continue`d so the popup-close machinery below never sees
        // them — the OSD stays put while you drag it.
        if $shell.shared_popup.is_osd() && $shell.seat.pointer_surface == SurfaceKind::NetworkPopup {
            let pad = crate::POPUP_SHADOW_PAD as f64;
            let px = $event.position.0 - pad;
            match $event.kind {
                PointerEventKind::Press { button: 0x110, .. } => {
                    if let Some(percent) = audio_popup::volume_from_x(px) {
                        $shell.audio.volume_dragging = true;
                        $shell.apply_osd_volume($qh, percent);
                    }
                    continue;
                }
                PointerEventKind::Motion { .. } if $shell.audio.volume_dragging => {
                    if let Some(percent) = audio_popup::volume_from_x(px) {
                        let current = $shell
                            .audio.snapshot
                            .default_output
                            .as_ref()
                            .and_then(|device| device.volume_percent);
                        if current != Some(percent) {
                            $shell.apply_osd_volume($qh, percent);
                        }
                    }
                    continue;
                }
                PointerEventKind::Release { button: 0x110, .. } => {
                    $shell.audio.volume_dragging = false;
                    continue;
                }
                _ => {}
            }
        }

        // Quick Settings volume: preview every motion locally and invoke the
        // mixer (wpctl) only once on release instead of spawning a process
        // for every pointer event.
        if $shell.shared_popup.is_network() && $shell.seat.pointer_surface == SurfaceKind::NetworkPopup {
            let pad = crate::POPUP_SHADOW_PAD as f64;
            let pad2 = 2 * crate::POPUP_SHADOW_PAD as u32;
            let px = $event.position.0 - pad;
            let py = $event.position.1 - pad;
            match $event.kind {
                PointerEventKind::Press { button: 0x110, .. }
                    if !$shell.shared_popup.is_status_notifier_menu() && !$shell.shared_popup.is_audio() =>
                {
                    let card_w = $shell.surfaces.network.width.saturating_sub(pad2);
                    let card_h = $shell.surfaces.network.height.saturating_sub(pad2);
                    if let Some(crate::network_popup::NetworkPopupHit::Quick(
                        crate::quick_settings_popup::QuickSettingsHit::Volume(percent),
                    )) = crate::network_popup::popup_hit_test(card_w, card_h, px, py)
                    {
                        $shell.preview_quick_settings_volume($qh, percent);
                        continue;
                    }
                }
                PointerEventKind::Motion { .. }
                    if $shell.audio.quick_settings_volume_pending.is_some() =>
                {
                    if let Some(percent) = crate::quick_settings_popup::volume_from_x(px) {
                        if $shell.audio.quick_settings_volume_pending != Some(percent) {
                            $shell.preview_quick_settings_volume($qh, percent);
                        }
                    }
                    continue;
                }
                PointerEventKind::Release { button: 0x110, .. }
                    if $shell.audio.quick_settings_volume_pending.is_some() =>
                {
                    $shell.commit_quick_settings_volume($qh);
                    continue;
                }
                _ => {}
            }
        }

        if let PointerEventKind::Press { button: 0x112, .. } = $event.kind {
            if $shell.seat.pointer_surface == SurfaceKind::Panel {
                let action = $shell
                    .bar_clicks(&$event.surface)
                    .iter()
                    .find(|zone| zone.rect.contains($event.position.0, $event.position.1))
                    .map(|zone| zone.action.clone());
                match action {
                    Some(crate::wayland::ClickAction::ActivateStatusNotifierItem(idx)) => {
                        $shell.handle_status_notifier_secondary_activate(idx);
                    }
                    Some(crate::wayland::ClickAction::Task(idx)) => {
                        $shell.start_another($qh, idx);
                    }
                    _ => {}
                }
            }
        }

        if $shell.seat.pointer_surface == SurfaceKind::WorkspacePopup
            && workspace_click_activation(&$event.kind)
        {
            let pad = crate::POPUP_SHADOW_PAD as f64;
            let px = $event.position.0 - pad;
            let py = $event.position.1 - pad;
            if let Some(action) = $shell
                .workspace_popup.state
                .clicks
                .iter()
                .find(|zone| zone.rect.contains(px, py))
                .map(|zone| zone.action.clone())
            {
                $shell.handle_workspace_click($qh, action);
            }
            continue;
        }

        if $shell.seat.pointer_surface == SurfaceKind::Panel && workspace_click_activation(&$event.kind)
        {
            let action = $shell
                    .bar_clicks(&$event.surface)
                    .iter()
                .find(|zone| zone.rect.contains($event.position.0, $event.position.1))
                .map(|zone| zone.action.clone());
            if let Some(action @ crate::wayland::ClickAction::SwitchWorkspace(_)) = action {
                $shell.handle_panel_click($qh, action);
                continue;
            }
        }

        if let PointerEventKind::Press { button: 0x110, .. } = $event.kind {
            // A status-menu tile may open the Hub (settings) while this click
            // is handled; only a Hub that was open before may close below.
            let launcher_was_open = $shell.launcher.state.open;
            let action = match $shell.seat.pointer_surface {
                SurfaceKind::Panel => $shell
                    .bar_clicks(&$event.surface)
                    .iter()
                    .find(|zone| zone.rect.contains($event.position.0, $event.position.1))
                    .map(|zone| zone.action.clone()),
                SurfaceKind::Launcher => None,
                SurfaceKind::WorkspacePopup => None,
                SurfaceKind::NetworkPopup => {
                    let pad = crate::POPUP_SHADOW_PAD as f64;
                    let pad2 = 2 * crate::POPUP_SHADOW_PAD as u32;
                    let px = $event.position.0 - pad;
                    let py = $event.position.1 - pad;
                    if let Some(menu) = $shell.shared_popup.status_notifier_menu() {
                        let card_h = $shell.tray.menu_height.saturating_sub(pad2);
                        let hit = status_notifier_popup::hit_item(&menu.entries, card_h, px, py);
                        if let Some(item_id) = hit {
                            $shell.choose_menu_entry($qh, item_id);
                            Some(crate::wayland::ClickAction::CloseStatusNotifierMenu)
                        } else {
                            let card_w = $shell.tray.menu_width.saturating_sub(pad2);
                            let inside = popup_hit_test(card_w, card_h, px, py).is_some();
                            if inside {
                                None
                            } else {
                                Some(crate::wayland::ClickAction::CloseStatusNotifierMenu)
                            }
                        }
                    } else if $shell.shared_popup.is_audio() {
                        // The corner audio popup is display-only; the volume
                        // slider lives in the OSD. Clicking the body keeps it
                        // open; only the settings link and a click outside act.
                        let card_w = $shell.audio.popup_width.saturating_sub(pad2);
                        let card_h = $shell.audio.popup_height.saturating_sub(pad2);
                        match audio_popup::popup_hit_test(card_w, card_h, px, py) {
                            Some(audio_popup::AudioPopupHit::SettingsLink) => {
                                Some(crate::wayland::ClickAction::OpenSoundSettings)
                            }
                            Some(_) => None,
                            None => Some(crate::wayland::ClickAction::ToggleAudioPopup),
                        }
                    } else {
                        let card_w = $shell.surfaces.network.width.saturating_sub(pad2);
                        let card_h = $shell.surfaces.network.height.saturating_sub(pad2);
                        match crate::network_popup::popup_hit_test(card_w, card_h, px, py) {
                            Some(crate::network_popup::NetworkPopupHit::Quick(hit)) => {
                                $shell.dispatch_deck_action($qh, hit);
                                None
                            }
                            Some(crate::network_popup::NetworkPopupHit::SettingsLink) => {
                                Some(crate::wayland::ClickAction::OpenNetworkSettings)
                            }
                            // Tab switch / Wi-Fi row act in place and keep the
                            // popup open, so they run here and yield no
                            // ClickAction (which would route through the
                            // panel-click close logic).
                            Some(crate::network_popup::NetworkPopupHit::Tab(tab)) => {
                                $shell.switch_network_tab($qh, tab);
                                None
                            }
                            Some(crate::network_popup::NetworkPopupHit::WifiNetwork(idx)) => {
                                $shell.connect_wifi_from_popup($qh, idx);
                                None
                            }
                            Some(crate::network_popup::NetworkPopupHit::Card) => None,
                            None => Some(crate::wayland::ClickAction::ToggleNetworkPopup),
                        }
                    }
                }
                SurfaceKind::Calendar => None,
                SurfaceKind::Desktop | SurfaceKind::DesktopMenu => None,
                SurfaceKind::None => None,
            };
            let action = action.filter(|action| {
                !($shell.seat.pointer_surface == SurfaceKind::Panel
                    && matches!(action, crate::wayland::ClickAction::SwitchWorkspace(_)))
            });
            let keep_workspace_popup_open = matches!(
                action,
                Some(crate::wayland::ClickAction::ToggleWorkspacePopup)
            );
            let keep_network_popup_open = matches!(
                action,
                Some(
                    crate::wayland::ClickAction::ToggleNetworkPopup
                        | crate::wayland::ClickAction::ToggleSessionMenu
                )
            );
            let keep_notification_history_open = matches!(
                action,
                Some(crate::wayland::ClickAction::ToggleNotificationHistory)
            );
            if $shell.notifications.history_open && !keep_notification_history_open {
                $shell.close_notification_history($qh);
            }
            let keep_audio_popup_open =
                matches!(action, Some(crate::wayland::ClickAction::ToggleAudioPopup));
            let keep_status_notifier_menu_open = matches!(
                action,
                Some(crate::wayland::ClickAction::CloseStatusNotifierMenu)
            );
            if $shell.workspace_popup.open
                && $shell.seat.pointer_surface != SurfaceKind::WorkspacePopup
                && !keep_workspace_popup_open
            {
                $shell.close_workspace_popup(crate::wayland::CommitReason::Input);
                $shell.draw_panel($qh, RepaintReason::Pointer);
            }
            if $shell.shared_popup.is_network()
                && $shell.seat.pointer_surface != SurfaceKind::NetworkPopup
                && !keep_network_popup_open
            {
                $shell.close_network_popup(crate::wayland::CommitReason::Input);
                $shell.draw_panel($qh, RepaintReason::Pointer);
            }
            if $shell.shared_popup.is_audio()
                && $shell.seat.pointer_surface != SurfaceKind::NetworkPopup
                && !keep_audio_popup_open
            {
                $shell.close_audio_popup(crate::wayland::CommitReason::Input);
                $shell.draw_panel($qh, RepaintReason::Pointer);
            }
            if $shell.shared_popup.is_status_notifier_menu()
                && $shell.seat.pointer_surface != SurfaceKind::NetworkPopup
                && !keep_status_notifier_menu_open
            {
                $shell.close_status_notifier_menu(crate::wayland::CommitReason::Input);
                $shell.draw_panel($qh, RepaintReason::Pointer);
            }
            // Close launcher on any click outside the launcher surface,
            // but only when the click itself is not a launcher-toggle action
            // (ToggleLauncher lets toggle_launcher() handle the close cleanly).
            let is_launcher_toggle =
                matches!(action, Some(crate::wayland::ClickAction::ToggleLauncher));
            if launcher_was_open
                && $shell.launcher.state.open
                && $shell.seat.pointer_surface != SurfaceKind::Launcher
                && !is_launcher_toggle
            {
                $shell.close_launcher_after_launch($qh, RepaintReason::Pointer);
            }
            // A program in the taskbar acts on release (`taskbar_pointer`).
            let action = action
                .filter(|action| !matches!(action, crate::wayland::ClickAction::Task(_)));
            if let Some(action) = action {
                match $shell.seat.pointer_surface {
                    SurfaceKind::Panel => $shell.handle_panel_click($qh, action),
                    SurfaceKind::Launcher => $shell.handle_launcher_click($qh, action),
                    SurfaceKind::WorkspacePopup => $shell.handle_workspace_click($qh, action),
                    SurfaceKind::NetworkPopup => $shell.handle_panel_click($qh, action),
                    SurfaceKind::Calendar => {}
                    SurfaceKind::Desktop | SurfaceKind::DesktopMenu => {}
                    SurfaceKind::None => {}
                }
            }
        }
    }};
}
