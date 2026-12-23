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
            WidgetAction::SetLanguage(language) => self.apply_language(qh, language),
            WidgetAction::SetLayout(layout) => self.set_desktop_layout(qh, layout),
            WidgetAction::Access(action) => self.apply_access(qh, action),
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

    /// Printers: the user's default, the test page and a new search.
    fn dispatch_printer_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        use crate::printers::{print_test_page, set_default, PrinterNotice};
        match action {
            WidgetAction::SetDefaultPrinter(idx) => {
                if let Some(name) = self.settings.printers.choose_default(idx) {
                    self.change_printers(move || set_default(&name));
                }
            }
            WidgetAction::PrintTestPage => {
                let printers = &mut self.settings.printers;
                if printers.notice != PrinterNotice::TestSending {
                    if let Some(name) = printers.default_printer.clone() {
                        printers.notice = PrinterNotice::TestSending;
                        self.change_printers(move || print_test_page(&name));
                    }
                }
            }
            WidgetAction::SearchPrinters => {
                self.request_settings_refresh(crate::settings_view::SettingsCategory::Printers);
            }
            _ => unreachable!("non printer action routed to printer dispatcher"),
        }
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// Run `change` on a worker; the page shows its notice with a new reading.
    fn change_printers(
        &self,
        change: impl FnOnce() -> crate::printers::PrinterNotice + Send + 'static,
    ) {
        crate::settings_refresh::spawn_printer_change(change, self.settings.refresh_tx.clone());
    }

    /// Displays: outputs, modes and the pages of the display list.
    fn dispatch_display_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        match action {
            WidgetAction::SetPrimaryOutput(idx) => self.set_primary_output(qh, idx),
            WidgetAction::SelectOutput(idx) => {
                self.settings.display_pages = crate::settings_view::DisplayPages {
                    output: idx,
                    ..Default::default()
                };
                self.settings.display_mode_dropdown_open = None;
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::ArrangeOutput(side) => {
                self.arrange_output(qh, self.settings.display_pages.output, |places, index| {
                    crate::output_layout::beside(places, index, side)
                });
            }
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

    /// Standard-Apps: open a category or type, choose a program, the sub
    /// page, the store and the reset.
    fn dispatch_default_apps_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        use crate::default_apps::{refresh::ChangeRequest, DefaultAppCategory, Subject};
        match action {
            WidgetAction::DefaultAppsClosePicker => {
                self.default_apps.close_one();
                self.settings.control_center_nav.widget_focus = None;
            }
            WidgetAction::DefaultAppsToggleGroup(index) => {
                let Some(&category) = DefaultAppCategory::ALL.get(index) else {
                    return;
                };
                self.default_apps.toggle(Subject::Group(category));
            }
            WidgetAction::DefaultAppsToggleType(index) => {
                self.default_apps.toggle(Subject::Type(index));
            }
            WidgetAction::DefaultAppsTypes => {
                self.default_apps.reset_view();
                self.default_apps.types = true;
                self.settings.control_center_nav.widget_focus = None;
            }
            WidgetAction::DefaultAppsReset => {
                self.start_default_apps_change(ChangeRequest::Reset);
            }
            WidgetAction::DefaultAppsStore(index) => {
                let Some(&category) = DefaultAppCategory::ALL.get(index) else {
                    return;
                };
                tracing::info!("default_apps: store for {}", category.label());
                self.open_store_search(qh, category.store_query().to_string());
                return;
            }
            WidgetAction::DefaultAppsPick(index) => {
                let page = &self.default_apps;
                let Some(subject) = page.open else {
                    return;
                };
                let Some(program) = page
                    .assignment(subject)
                    .and_then(|assignment| assignment.programs.get(index))
                else {
                    return;
                };
                tracing::info!("default_apps: pick {} for {subject:?}", program.id);
                let request = ChangeRequest::Pick {
                    subject,
                    id: program.id.clone(),
                };
                self.start_default_apps_change(request);
            }
            _ => unreachable!("non default apps action routed to default apps dispatcher"),
        }
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
}
