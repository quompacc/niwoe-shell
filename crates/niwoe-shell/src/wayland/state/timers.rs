impl NiwoeShell {
    pub(crate) fn tick_timer_interval(&self) -> Duration {
        if self.needs_fast_tick() {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(1)
        }
    }

    pub(crate) fn notification_timer_interval(&self) -> Duration {
        if !self.notifications.is_empty() || self.wallpaper_picker_rx.is_some() {
            Duration::from_millis(250)
        } else {
            Duration::from_secs(1)
        }
    }

    fn needs_fast_tick(&self) -> bool {
        self.deck_mutation.pending()
            || self.network_popup_open
                && self
                    .settings_refresh_inflight
                    .contains(&crate::settings_view::SettingsCategory::Network)
            || self.armed_power.is_some()
            || self.thumbnail_dirty && self.thumbnail_popup_open
            || !self.thumbnail_popup_open
                && self.thumbnail_hover_app_idx.is_some()
                && self.thumbnail_hover_since.is_some()
    }

    pub(crate) fn panel_active_workspace(&self) -> u8 {
        select_panel_active_workspace(
            self.active_workspace,
            self.output_workspace_state_available,
            self.focused_output_id,
            &self.output_workspaces,
        )
    }

    pub(crate) fn tick(&mut self, qh: &QueueHandle<Self>) {
        let now = Instant::now();
        if self.volume_osd_open && !self.audio_volume_dragging {
            if let Some(hide_at) = self.volume_osd_hide_at {
                if now >= hide_at {
                    self.close_volume_osd(CommitReason::EventLoopTick);
                }
            }
        }
        if now.duration_since(self.last_tick) >= Duration::from_secs(1) {
            self.last_tick = now;
            let clock = time::formatted_time();
            if clock != self.last_clock {
                self.last_clock = clock;
                self.draw_panel(qh, RepaintReason::Clock);
                if self.calendar_popup_open {
                    self.draw_calendar_popup(qh, RepaintReason::Clock);
                }
            }
            // Battery changes slowly; poll on the 1s tick and only repaint the
            // panel when the snapshot actually changed.
            let battery = crate::battery::BatterySnapshot::poll();
            if battery != self.battery_snapshot {
                self.battery_snapshot = battery;
                self.draw_panel(qh, RepaintReason::Clock);
            }
            // AUDIO-1: the user-session PipeWire/WirePlumber stack can come up
            // AFTER the shell's one-shot startup poll, leaving the panel showing
            // a stale muted icon until the user clicks the tray. Re-poll here
            // until the stack settles (running + a default sink), then stop — so
            // the panel self-heals within ~1s of PipeWire becoming ready without
            // spawning wpctl forever. Bounded by audio_poll_until for machines
            // that never expose a sink.
            if !self.audio_settled && now < self.audio_poll_until {
                let audio = crate::audio::AudioSnapshot::poll();
                self.audio_settled = audio.is_settled();
                if audio != self.audio_snapshot {
                    self.audio_snapshot = audio;
                    self.draw_panel(qh, RepaintReason::Clock);
                }
            }
        }
        // Swap in a finished background app-list rescan (LAUNCH-2). Cheap
        // try_recv every tick so a fresh list appears promptly after open.
        self.poll_launcher_apps_refresh(qh);
        // Apply a finished off-thread icon warm (LAUNCH-3). Cheap try_recv.
        self.poll_launcher_icons_warm(qh);
        // Settings pages render cached state immediately. Any slower platform
        // query or image decode completes here without blocking input.
        self.poll_settings_refresh(qh);
        self.poll_deck_mutations(qh);
        if self.panel_settings.expire() {
            self.draw_launcher(qh, RepaintReason::Clock);
        }

        self.maybe_log_repaint_stats(now);
        self.maybe_log_commit_stats(now);
        self.maybe_log_render_stats(now);

        if self.ipc.should_reconnect() {
            self.ipc.reconnect();
        }

        if !self.workspace_state_received
            && !self.ipc.is_connected()
            && !self.workspace_ipc_unavailable_logged
        {
            debug!("IPC workspace state unavailable; using fallback workspace 1");
            self.workspace_ipc_unavailable_logged = true;
        }

        if !self.occupied_state_available && !self.occupied_unavailable_logged {
            debug!("window snapshot unavailable; occupied state fallback active-only");
            self.occupied_unavailable_logged = true;
        }

        // Thumbnail hover delay: open popup if 400ms passed while hovering a pinned app
        if !self.thumbnail_popup_open {
            if let (Some(idx), Some(since)) =
                (self.thumbnail_hover_app_idx, self.thumbnail_hover_since)
            {
                let elapsed = since.elapsed().as_millis();
                if elapsed >= crate::THUMBNAIL_HOVER_DELAY_MS {
                    if let Some(app) = self.pinned_apps.get(idx).cloned() {
                        let ws = self.panel_active_workspace();
                        let window_ids =
                            crate::wayland::state::pinned_app_window_ids(&app, &self.windows, ws);
                        if !window_ids.is_empty() {
                            // Wait until prefetched thumbs land (or open after
                            // timeout) so the popup starts at the correct width
                            // instead of opening at max-placeholder size and
                            // snapping smaller a tick later.
                            let all_cached = window_ids
                                .iter()
                                .take(crate::THUMBNAIL_MAX_WINDOWS)
                                .all(|id| self.thumbnail_cache.contains_key(id.as_str()));
                            let timed_out = elapsed >= crate::THUMBNAIL_OPEN_TIMEOUT_MS;
                            if all_cached || timed_out {
                                let icon_center = self.panel_state.clicks.iter()
                                    .find(|z| matches!(z.action, crate::ClickAction::LaunchPinnedApp(i) if i == idx))
                                    .map(|z| z.rect.x + z.rect.w / 2);
                                self.open_thumbnail_popup(qh, &window_ids, icon_center);
                            }
                        }
                    }
                }
            }
        }

        // Resize + redraw thumbnail popup when new thumbnails arrive
        if self.thumbnail_dirty && self.thumbnail_popup_open {
            self.refresh_thumbnail_popup(qh);
        }

        // Drive the launcher's countdown ring while visible. Deck confirmation
        // is static and only needs a repaint when the armed state expires.
        if let Some((_, armed_at)) = &self.armed_power {
            let elapsed = armed_at.elapsed().as_millis();
            if elapsed >= crate::POWER_ARM_TIMEOUT_MS {
                self.armed_power = None;
                if self.network_popup_open {
                    self.draw_network_popup(qh, crate::wayland::RepaintReason::Clock);
                }
                if self.launcher_state.open {
                    self.draw_launcher(qh, crate::wayland::RepaintReason::Pointer);
                }
            } else if self.launcher_state.open {
                self.draw_launcher(qh, crate::wayland::RepaintReason::Pointer);
            }
        }
    }

    pub(crate) fn poll_ipc(&mut self) -> bool {
        let mut changed = false;
        for event in self.ipc.poll() {
            self.apply_ipc_event(event);
            changed = true;
        }
        changed
    }

    fn open_desktop_context_menu_from_ipc(&mut self, x: i32, y: i32) {
        self.close_workspace_popup(CommitReason::Input);
        let desktop_w = self
            .desktop_width
            .max(crate::context_menu::MENU_WIDTH as u32) as i32;
        let desktop_h = self.desktop_height.max(1) as i32;
        let (x, y) = crate::context_menu::desktop_clamp_position(x, y, desktop_w, desktop_h);
        let n_desktop = crate::context_menu::desktop_item_list().len();
        let menu_height = crate::context_menu::surface_height(n_desktop, false) as u32;

        self.desktop_context_menu = Some(crate::context_menu::DesktopContextMenuState {
            x,
            y,
            hover_idx: None,
            submenu_open: false,
            submenu_hover_idx: None,
        });
        self.desktop_menu_open = true;
        self.desktop_menu_opened_at = Some(std::time::Instant::now());
        self.desktop_menu_width = crate::popup_surface_w(crate::context_menu::MENU_WIDTH as u32);
        self.desktop_menu_height = crate::popup_surface_h(menu_height.max(1));
        self.desktop_menu_buffer = None;
        self.desktop_menu_layer
            .set_anchor(Anchor::TOP | Anchor::LEFT);
        // Compensate the shadow pad so the menu still opens at the click
        // position. Margins clamp to 0 if subtraction would go negative;
        // that only happens within POPUP_SHADOW_PAD of the screen edge.
        let mx = (x.max(0) - crate::POPUP_SHADOW_PAD).max(0);
        let my = (y.max(0) - crate::POPUP_SHADOW_PAD).max(0);
        self.desktop_menu_layer.set_margin(my, 0, 0, mx);
        self.desktop_menu_layer
            .set_size(self.desktop_menu_width, self.desktop_menu_height);
    }

    pub(crate) fn open_wifi_password_modal(&mut self, ssid: String) {
        if self.network_popup_open {
            self.close_network_popup(crate::wayland::CommitReason::Input);
        }
        self.wifi_password_prompt = Some(ssid);
        self.wifi_password_input.clear();
        self.wifi_modal_open = true;
        self.wifi_modal_hover = None;
        // Re-assert geometry on every open: after a close+reopen cycle sctk's
        // pending set_size is gone, so the next commit would attempt width=0 and
        // wlr-layer-shell would kill the surface.
        self.wifi_modal_layer.set_size(
            crate::wifi_password_modal::MODAL_WIDTH as u32,
            crate::wifi_password_modal::MODAL_HEIGHT as u32,
        );
    }

    /// Cancel the Wi-Fi password modal without connecting.
    pub(crate) fn close_wifi_password_modal(&mut self) {
        self.wifi_password_prompt = None;
        self.wifi_password_input.clear();
        self.wifi_modal_open = false;
        self.wifi_modal_hover = None;
        self.unmap_wifi_modal(crate::wayland::CommitReason::Input);
    }

    /// Connect to the modal's SSID with the typed password, then close. A blank
    /// password is treated as cancel (nmcli would just fail on a secured net).
    pub(crate) fn submit_wifi_password_modal(&mut self) {
        if let Some(ssid) = self.wifi_password_prompt.take() {
            if !self.wifi_password_input.is_empty() {
                crate::network::connect_wifi(&ssid, Some(&self.wifi_password_input));
            }
        }
        self.wifi_password_input.clear();
        self.wifi_modal_open = false;
        self.wifi_modal_hover = None;
        self.unmap_wifi_modal(crate::wayland::CommitReason::Input);
    }

    /// Switch the network tray popup between the Status and WLAN tabs. Entering
    /// the WLAN tab shows the last snapshot immediately, then refreshes the
    /// scan and saved profiles off the Wayland event loop.
    pub(crate) fn switch_network_tab(
        &mut self,
        qh: &QueueHandle<Self>,
        tab: crate::network_popup::NetworkTab,
    ) {
        if self.network_popup_tab == tab {
            return;
        }
        self.network_popup_tab = tab;
        if tab == crate::network_popup::NetworkTab::Wifi {
            self.request_settings_refresh(crate::settings_view::SettingsCategory::Network);
        } else {
            // Back to the Status tab: re-poll so it reflects the current primary
            // connection (it may have changed while the WLAN tab was open).
            self.network_controller.poll();
        }
        self.network_dirty = true;
        self.draw_network_popup(qh, crate::wayland::RepaintReason::Pointer);
    }

    /// Act on a click of Wi-Fi list row `idx` in the tray popup: connect to an
    /// open/known network straight away, or open the password modal for a
    /// secured one. Mirrors the Settings page `WifiConnect` dispatch.
    pub(crate) fn connect_wifi_from_popup(&mut self, qh: &QueueHandle<Self>, idx: usize) {
        let Some(net) = self.wifi_networks.get(idx) else {
            return;
        };
        let ssid = net.ssid.clone();
        let known = self.network_profiles.iter().any(|p| p.name == ssid);
        if net.secured && !known {
            self.open_wifi_password_modal(ssid);
            self.draw_wifi_modal(qh, crate::wayland::RepaintReason::Pointer);
        } else {
            crate::network::connect_wifi(&ssid, None);
        }
    }

    fn close_desktop_context_menu_from_ipc(&mut self) {
        if self.desktop_menu_open || self.desktop_context_menu.is_some() {
            self.desktop_context_menu = None;
            self.desktop_menu_open = false;
            self.desktop_menu_opened_at = None;
            self.unmap_desktop_menu(CommitReason::UnknownOther);
        }
    }

    fn desktop_menu_in_open_debounce(&self) -> bool {
        self.desktop_menu_opened_at
            .map(|t| t.elapsed() < std::time::Duration::from_millis(150))
            .unwrap_or(false)
    }
}
