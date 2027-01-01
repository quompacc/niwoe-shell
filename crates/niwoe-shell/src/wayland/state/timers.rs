impl NiwoeShell {
    pub(crate) fn panel_active_workspace(&self) -> u8 {
        select_panel_active_workspace(
            self.compositor.active_workspace,
            self.compositor.output_workspace_state_available,
            self.compositor.focused_output_id,
            &self.compositor.output_workspaces,
        )
    }

    pub(crate) fn tick(&mut self, qh: &QueueHandle<Self>) {
        self.tick_output_trial(qh);
        let now = Instant::now();
        if self.shared_popup.is_osd() && !self.audio.volume_dragging {
            if let Some(hide_at) = self.audio.osd_hide_at {
                if now >= hide_at {
                    self.close_volume_osd(CommitReason::EventLoopTick);
                }
            }
        }
        self.tick_hint(now);
        self.tick_clipboard(qh, now);
        self.tick_notifications(qh, now);
        // The system's zone may have been changed, also from outside.
        niwoe_sys::local_time::refresh_zone();
        let clock = time::formatted_time(self.appearance.clock);
        if clock != self.bar.last_clock {
            self.bar.last_clock = clock;
            self.tick_backup(qh);
            self.ask_weather();
            if crate::updates::packages_changed() {
                self.deck_mutation.read_session();
            }
            if matches!(
                self.network.controller.state(),
                crate::network::NetworkState::Connected { .. }
            ) {
                crate::updates::look();
            }
            self.draw_panel(qh, RepaintReason::Clock);
            self.tick_clock_page(qh);
            if self.calendar.open {
                self.draw_calendar_popup(qh, RepaintReason::Clock);
            }
        }
        // Battery changes slowly; read it when the tick runs (at least
        // once a minute) and repaint only on a change.
        let battery = niwoe_sysfs::BatterySnapshot::poll();
        if battery != self.power.battery {
            self.power.battery = battery;
            self.draw_panel(qh, RepaintReason::Clock);
        }
        // AUDIO-1: PipeWire can come up after the shell's startup poll.
        // next_deadline re-checks every second until it settles (running
        // plus a default sink), bounded by audio_poll_until.
        // The read runs on a worker; at most one is in flight.
        if !self.audio.settled && now < self.audio.poll_until {
            self.request_settings_refresh(crate::settings_view::SettingsCategory::Sound);
        }

        self.maybe_log_repaint_stats(now);
        self.maybe_log_commit_stats(now);
        self.maybe_log_render_stats(now);

        if !self.compositor.occupied_state_available && !self.compositor.occupied_unavailable_logged
        {
            debug!("window snapshot unavailable; occupied state fallback active-only");
            self.compositor.occupied_unavailable_logged = true;
        }

        // Drive the launcher's countdown ring while visible. Deck confirmation
        // is static and only needs a repaint when the armed state expires.
        if let Some((_, armed_at)) = &self.power.armed {
            let elapsed = armed_at.elapsed().as_millis();
            if elapsed >= crate::POWER_ARM_TIMEOUT_MS {
                self.power.armed = None;
                if self.shared_popup.is_network() {
                    self.draw_network_popup(qh, crate::wayland::RepaintReason::Clock);
                }
            }
            self.draw_launcher(qh, crate::wayland::RepaintReason::Pointer);
            self.draw_settings(qh, crate::wayland::RepaintReason::Pointer);
        }
    }

    pub(crate) fn open_desktop_context_menu(&mut self, x: i32, y: i32) {
        self.close_workspace_popup(CommitReason::Input);
        self.place_popup(Popup::DesktopMenu);
        let (width, height) = self
            .pointed_screen()
            .map_or((0, 0), |s| (s.desktop.width, s.desktop.height));
        let desktop_w = width.max(crate::context_menu::MENU_WIDTH as u32) as i32;
        let desktop_h = height.max(1) as i32;
        let (x, y) = crate::context_menu::desktop_clamp_position(x, y, desktop_w, desktop_h);
        let menu_height = crate::context_menu::surface_height(false) as u32;

        self.desktop_menu.context = Some(crate::context_menu::DesktopContextMenuState {
            x,
            y,
            hover_idx: None,
            submenu_open: false,
            submenu_hover_idx: None,
        });
        self.desktop_menu.open = true;
        self.desktop_menu.opened_at = Some(std::time::Instant::now());
        self.surfaces.desktop_menu.width =
            crate::popup_surface_w(crate::context_menu::MENU_WIDTH as u32);
        self.surfaces.desktop_menu.height = crate::popup_surface_h(menu_height.max(1));
        self.surfaces.desktop_menu.buffer.release();
        // The whole output: a click beside the card closes the menu. Moving
        // the card or opening the flyout is only a repaint.
        self.surfaces
            .desktop_menu
            .layer
            .set_anchor(Anchor::TOP | Anchor::BOTTOM | Anchor::LEFT | Anchor::RIGHT);
        self.surfaces.desktop_menu.layer.set_margin(0, 0, 0, 0);
        self.surfaces.desktop_menu.layer.set_size(0, 0);
        // niri forgets these when the layer is unmapped: set them on every
        // open. Arrow keys and Esc work the menu; it opens at the click,
        // not below the bar's zone.
        self.surfaces.desktop_menu.layer.set_keyboard_interactivity(
            smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity::Exclusive,
        );
        self.surfaces.desktop_menu.layer.set_exclusive_zone(-1);
        // After an unmap niri configures the layer anew (the configure
        // draws); otherwise the size is known and the caller draws now.
        if !self.surfaces.desktop_menu.configured {
            self.surfaces.desktop_menu.layer.commit();
        }
    }

    pub(crate) fn open_wifi_password_modal(&mut self, network: crate::network::WifiNetwork) {
        self.open_connection_prompt(crate::wayland::shell::Prompt::Wifi(network));
    }

    /// What pairing a Bluetooth device asks, or that it is over.
    pub(crate) fn pairing_news(
        &mut self,
        qh: &QueueHandle<Self>,
        news: crate::bluetooth_pairing::News,
    ) {
        use crate::{bluetooth_pairing::News, wayland::shell::Prompt};
        match news {
            News::Ask(ask) => {
                self.open_connection_prompt(Prompt::Pairing(ask));
                self.draw_wifi_modal(qh, crate::wayland::RepaintReason::Ipc);
            }
            News::Over if matches!(self.wifi_modal.prompt, Some(Prompt::Pairing(_))) => {
                self.close_wifi_password_modal();
            }
            News::Over => {}
        }
    }

    pub(crate) fn open_connection_prompt(&mut self, prompt: crate::wayland::shell::Prompt) {
        if self.shared_popup.is_network() {
            self.close_network_popup(crate::wayland::CommitReason::Input);
        }
        self.wifi_modal.prompt = Some(prompt);
        niwoe_sys::password::clear(&mut self.wifi_modal.input);
        self.wifi_modal.open = true;
        self.wifi_modal.hover = None;
        // Re-assert geometry on every open: after a close+reopen cycle sctk's
        // pending set_size is gone, so the next commit would attempt width=0 and
        // wlr-layer-shell would kill the surface.
        self.place_popup(Popup::WifiModal);
        self.surfaces.wifi_modal.layer.set_size(
            crate::wifi_password_modal::MODAL_WIDTH as u32,
            crate::wifi_password_modal::MODAL_HEIGHT as u32,
        );
        if !self.surfaces.wifi_modal.configured {
            self.surfaces.wifi_modal.layer.commit();
        }
    }

    /// Cancel the Wi-Fi password modal without connecting.
    pub(crate) fn close_wifi_password_modal(&mut self) {
        self.wifi_modal.prompt = None;
        niwoe_sys::password::clear(&mut self.wifi_modal.input);
        self.wifi_modal.open = false;
        self.wifi_modal.hover = None;
        self.unmap_wifi_modal(crate::wayland::CommitReason::Input);
    }

    /// Connect to the modal's SSID with the typed password, then close. A blank
    /// password is treated as cancel (nmcli would just fail on a secured net).
    pub(crate) fn submit_wifi_password_modal(&mut self) {
        use crate::wayland::shell::Prompt;
        let typed = &self.wifi_modal.input;
        match self.wifi_modal.prompt.take() {
            Some(Prompt::Wifi(network)) if !typed.is_empty() => {
                crate::network::connect_wifi(&network, Some(typed));
            }
            Some(Prompt::Pairing(ask)) if ask.has_yes() => ask.accept(typed),
            Some(Prompt::Stick(name)) if !typed.is_empty() => {
                let empty = niwoe_sys::password::new();
                let password = std::mem::replace(&mut self.wifi_modal.input, empty);
                self.enrol_stick(name, password);
            }
            _ => {}
        }
        niwoe_sys::password::clear(&mut self.wifi_modal.input);
        self.wifi_modal.open = false;
        self.wifi_modal.hover = None;
        self.unmap_wifi_modal(crate::wayland::CommitReason::Input);
    }

    /// Switch the network tray popup between the Status and WLAN tabs. Entering
    /// the WLAN tab shows the last snapshot immediately, then refreshes the
    /// scan and saved profiles off the Wayland event loop.
    /// Act on a click of Wi-Fi list row `idx` in the tray popup: connect to an
    /// open/known network straight away, or open the password modal for a
    /// secured one. Mirrors the Settings page `WifiConnect` dispatch.
    pub(crate) fn connect_wifi_from_popup(&mut self, qh: &QueueHandle<Self>, idx: usize) {
        let Some(net) = self.network.wifi_networks.get(idx) else {
            return;
        };
        let net = net.clone();
        let known = self.network.profiles.iter().any(|p| p.name == net.ssid);
        if net.secured && !known {
            self.open_wifi_password_modal(net);
            self.draw_wifi_modal(qh, crate::wayland::RepaintReason::Pointer);
        } else {
            crate::network::connect_wifi(&net, None);
        }
    }

    fn close_desktop_context_menu_from_ipc(&mut self) {
        if self.desktop_menu.open || self.desktop_menu.context.is_some() {
            self.desktop_menu.opened_at = None;
            self.close_desktop_menu();
        }
    }
}
