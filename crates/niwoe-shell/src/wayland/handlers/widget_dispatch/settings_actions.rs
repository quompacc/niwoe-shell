impl NiwoeShell {
    /// Settings -> Darstellung: theme, wallpaper and cursor.
    fn dispatch_appearance_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        match action {
            WidgetAction::ApplyThemeByIndex(idx) => {
                if let Some((name, _)) = crate::settings_view::THEME_MODES.get(idx) {
                    self.apply_theme(qh, (*name).to_string());
                }
            }
            WidgetAction::PageWallpaper { forward } => {
                let (_, height) = self.launcher_content_size();
                let body = crate::settings_view::page_body_height(height);
                let slots = crate::settings_view::wallpaper_page_size(body);
                let count = crate::settings_view::wallpaper_visible_indices(
                    &self.appearance.wallpapers,
                    &self.settings.search,
                )
                .len();
                let last = count.div_ceil(slots).saturating_sub(1);
                let current = self.appearance.wallpaper_page.min(last);
                self.appearance.wallpaper_page = if forward {
                    current.saturating_add(1).min(last)
                } else {
                    current.saturating_sub(1)
                };
                self.settings.control_center_nav.widget_focus = Some(focus_after_paging(
                    forward,
                    self.appearance.wallpaper_page,
                    last,
                    ("wallpaper-page-previous", "wallpaper-page-next"),
                ));
                self.settings.preview_widget_state = None;
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::ApplyWallpaperByIndex(idx) => {
                if let Some(entry) = self.appearance.wallpapers.get(idx) {
                    let path = entry.apply_path.clone();
                    let mode = self.appearance.wallpaper_mode;
                    self.apply_wallpaper(qh, path, mode);
                }
            }
            WidgetAction::SetWallpaperMode(mode) => {
                self.appearance.wallpaper_mode = mode;
                if let Some(path) = self.appearance.wallpaper_path.clone() {
                    self.apply_wallpaper(qh, path, mode);
                } else {
                    self.draw_launcher(qh, RepaintReason::Pointer);
                }
            }
            WidgetAction::SetWallpaperOnLogin(show) => {
                if self.appearance.wallpaper_on_login != show {
                    self.appearance.wallpaper_on_login = show;
                    niwoe_config::NiwoeConfig::save_wallpaper_on_login(show);
                    // The wallpaper worker leaves or removes the login's copy.
                    self.request_wallpaper();
                }
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::SetCursorSize(size) => {
                if self.appearance.cursor_size != size {
                    self.appearance.cursor_size = size;
                    self.request_settings_refresh(crate::settings_view::SettingsCategory::Cursor);
                    self.apply_cursor();
                }
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::ApplyCursorThemeByIndex(idx) => {
                if let Some(name) = self.appearance.cursor_themes.get(idx).cloned() {
                    if self.appearance.cursor_theme != name {
                        self.appearance.cursor_theme = name;
                        self.apply_cursor();
                    }
                }
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::BrowseWallpaper => {
                // Close launcher so the file dialog opens in the foreground.
                self.close_launcher_after_launch(qh, RepaintReason::Pointer);
                self.spawn_file_picker();
            }
            _ => unreachable!("non appearance action routed to appearance dispatcher"),
        }
    }

    /// Input devices and idle blanking.
    fn dispatch_system_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        match action {
            WidgetAction::SetInput(change) => {
                if crate::input_settings::apply(&change, &mut self.settings.input_config) {
                    niwoe_config::NiwoeConfig::save_input(&self.settings.input_config);
                    crate::niri_settings::write(
                        "input",
                        crate::niri_settings::input_kdl(&self.settings.input_config),
                    );
                }
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::SetIdleTimeout(secs) => {
                if self.power.idle_timeout_secs != secs {
                    self.power.idle_timeout_secs = secs;
                    niwoe_config::NiwoeConfig::save_idle_timeout(secs);
                    self.power.idle.set(secs, self.power.lock_on_idle);
                }
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::SetLockOnIdle(lock) => {
                if self.power.lock_on_idle != lock {
                    self.power.lock_on_idle = lock;
                    niwoe_config::NiwoeConfig::save_lock_on_idle(lock);
                    self.power.idle.set(self.power.idle_timeout_secs, lock);
                }
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            _ => unreachable!("non system action routed to system dispatcher"),
        }
    }

    /// Sound: the default devices and their volume.
    fn dispatch_audio_action(&self, action: WidgetAction) {
        match action {
            // System state, not NIWOE config: wpctl runs in the background
            // and the page redraws when the new state is read back.
            WidgetAction::SetDefaultSinkVolume(percent) => {
                crate::audio::change_in_background(move || {
                    crate::audio::set_default_sink_volume(percent)
                });
            }
            WidgetAction::ToggleDefaultSinkMute => {
                crate::audio::change_in_background(crate::audio::toggle_default_sink_mute);
            }
            WidgetAction::SetDefaultAudioOutput(idx) => {
                if let Some(id) = self.audio.snapshot.outputs.get(idx).map(|d| d.id) {
                    crate::audio::change_in_background(move || {
                        crate::audio::set_default_device(id)
                    });
                }
            }
            WidgetAction::SetDefaultAudioInput(idx) => {
                if let Some(id) = self.audio.snapshot.inputs.get(idx).map(|d| d.id) {
                    crate::audio::change_in_background(move || {
                        crate::audio::set_default_device(id)
                    });
                }
            }
            _ => unreachable!("non audio action routed to audio dispatcher"),
        }
    }

    /// Network and Bluetooth.
    fn dispatch_network_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        match action {
            WidgetAction::ActivateConnection(idx) => {
                // Bringing a link up can block for seconds (DHCP/auth), so the
                // activation runs on a background thread inside
                // activate_connection — never on the event loop. Optimistically
                // mark the chosen profile active so the click gives feedback;
                // re-entering the Network page re-lists the real state. We only
                // flip the clicked row (not the others), so a still-active VPN
                // is never falsely hidden if activation is slow or fails.
                if let Some(profile) = self.network.profiles.get_mut(idx) {
                    let name = profile.name.clone();
                    profile.active = true;
                    crate::network::activate_connection(&name);
                }
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::WifiConnect(idx) => {
                if let Some(net) = self.network.wifi_networks.get(idx).cloned() {
                    // A secured network with no matching saved profile needs a
                    // password: open the centered password modal (the single,
                    // unified password UI). Open or already-known networks
                    // connect straight away (off-thread).
                    let known = self.network.profiles.iter().any(|p| p.name == net.ssid);
                    if net.secured && !known {
                        self.open_wifi_password_modal(net);
                        self.draw_wifi_modal(qh, RepaintReason::Pointer);
                    } else {
                        crate::network::connect_wifi(&net, None);
                    }
                }
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::ToggleBluetoothPower => {
                // Drive bluetoothctl off-thread, then optimistically flip the
                // cached flag so the toggle gives feedback; re-entering the page
                // re-polls the real state.
                let turn_on = !self.network.bluetooth.powered;
                crate::bluetooth::set_power(turn_on);
                self.network.bluetooth.powered = turn_on;
                if !turn_on {
                    self.network.bluetooth.scanning = false;
                }
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::ToggleBluetoothScan => {
                // One-shot timed discovery (off-thread). Optimistically show the
                // scanning state; re-entering the page re-polls real discovery.
                crate::bluetooth::start_scan();
                self.network.bluetooth.scanning = true;
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::BluetoothDevice(idx) => {
                // Already-paired device connects; an unknown device pairs (which
                // also trusts + connects). Both block on a remote handshake, so
                // they run off-thread inside the bluetooth helpers.
                if let Some(dev) = self.network.bluetooth.devices.get(idx) {
                    if dev.paired {
                        crate::bluetooth::connect_device(&dev.address);
                    } else {
                        crate::bluetooth::pair_device(&dev.address);
                    }
                }
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            _ => unreachable!("non network action routed to network dispatcher"),
        }
    }

    /// Displays: outputs, modes and the pages of the display list.
    fn dispatch_display_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        match action {
            WidgetAction::SetPrimaryOutput(idx) => self.set_primary_output(qh, idx),
            WidgetAction::CycleOutputScale(idx) => {
                if let Some(output) = self.compositor.output_workspaces.get(idx) {
                    // Advance to the next scale in the cycle (wrap around).
                    let cur = output.scale_millis as f64 / 1000.0;
                    let cycle = crate::settings_view::DISPLAY_SCALE_CYCLE;
                    let pos = cycle
                        .iter()
                        .position(|s| (s - cur).abs() < 0.001)
                        .unwrap_or(usize::MAX);
                    let next = cycle[pos.wrapping_add(1) % cycle.len()];
                    self.change_output(qh, idx, |setup| setup.scale = next);
                }
            }
            WidgetAction::CycleOutputTransform(idx) => {
                if let Some(output) = self.compositor.output_workspaces.get(idx) {
                    let next = next_output_transform(output.transform.as_deref());
                    let transform = crate::display_settings::transform_from(next);
                    self.change_output(qh, idx, |setup| setup.transform = transform);
                }
            }
            WidgetAction::KeepOutputChange => self.keep_output_change(qh),
            WidgetAction::RevertOutputChange => self.revert_output_change(qh),
            WidgetAction::PageProviders { forward } => self.page_providers(qh, forward),
            WidgetAction::PageDisplay { modes, forward } => self.page_display(qh, modes, forward),
            WidgetAction::ToggleOutputModeDropdown(idx) => {
                self.settings.display_pages.modes = 0;
                self.settings.display_mode_dropdown_open =
                    if self.settings.display_mode_dropdown_open == Some(idx) {
                        None
                    } else {
                        Some(idx)
                    };
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::SetOutputMode {
                output_index,
                mode_index,
            } => {
                self.apply_output_mode_selection(qh, output_index, mode_index);
            }
            _ => unreachable!("non display action routed to display dispatcher"),
        }
    }

    /// Standard-Apps: fill empty choices, the picker and a pick.
    fn dispatch_default_apps_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        match action {
            WidgetAction::DefaultAppsAutoSet => {
                self.start_default_apps_change(
                    crate::default_apps::refresh::ChangeRequest::FillEmpty,
                );
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::DefaultAppsClosePicker => {
                tracing::info!("default_apps: close picker (back)");
                self.default_apps.picker_open = None;
                self.default_apps.page = 0;
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::DefaultAppsTogglePicker(idx) => {
                tracing::info!("default_apps: toggle picker idx={}", idx);
                let Some(cat) = crate::default_apps::DefaultAppCategory::ALL
                    .get(idx)
                    .copied()
                else {
                    return;
                };
                self.default_apps.page = 0;
                self.default_apps.picker_open = match self.default_apps.picker_open {
                    Some(open) if open == cat => None,
                    _ => Some(cat),
                };
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::DefaultAppsPick { cat_idx, app_idx } => {
                tracing::info!("default_apps: pick cat_idx={} app_idx={}", cat_idx, app_idx);
                let Some(cat) = crate::default_apps::DefaultAppCategory::ALL
                    .get(cat_idx)
                    .copied()
                else {
                    return;
                };
                let Some(index) = self.default_apps.index.as_ref() else {
                    return;
                };
                let apps = index.apps_for_mime(cat.representative_mime());
                let Some(app) = apps.get(app_idx) else {
                    return;
                };
                if app_idx >= crate::default_apps::MAX_APPS_PER_CATEGORY {
                    return;
                }
                let request = crate::default_apps::refresh::ChangeRequest::Pick {
                    category: cat,
                    desktop_id: app.desktop_id.clone(),
                };
                self.start_default_apps_change(request);
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            _ => unreachable!("non default apps action routed to default apps dispatcher"),
        }
    }
}
