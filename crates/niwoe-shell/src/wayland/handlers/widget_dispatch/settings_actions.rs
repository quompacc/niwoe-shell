impl NiwoeShell {
    /// Settings -> Darstellung: theme, wallpaper and cursor.
    fn dispatch_appearance_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        match action {
            WidgetAction::SetLookLight(light) => {
                let look = niwoe_tokens::Look {
                    light,
                    ..self.look()
                };
                self.apply_theme(qh, look.name());
            }
            WidgetAction::SetWorld(world) if world < niwoe_tokens::World::ALL.len() => {
                let look = niwoe_tokens::Look {
                    world,
                    ..self.look()
                };
                self.apply_theme(qh, look.name());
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
                    self.draw_settings(qh, RepaintReason::Pointer);
                }
            }
            WidgetAction::SetWallpaperOnLogin(show) => {
                if self.appearance.wallpaper_on_login != show {
                    self.appearance.wallpaper_on_login = show;
                    niwoe_config::NiwoeConfig::save_wallpaper_on_login(show);
                    // The wallpaper worker leaves or removes the login's copy.
                    self.request_wallpaper();
                }
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            WidgetAction::SetCursorSize(size) => {
                if self.appearance.cursor_size != size {
                    self.appearance.cursor_size = size;
                    self.request_settings_refresh(crate::settings_view::SettingsCategory::Cursor);
                    self.apply_cursor();
                }
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            WidgetAction::ApplyCursorThemeByIndex(idx) => {
                if let Some(name) = self.appearance.cursor_themes.get(idx).cloned() {
                    if self.appearance.cursor_theme != name {
                        self.appearance.cursor_theme = name;
                        self.apply_cursor();
                    }
                }
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            WidgetAction::BrowseWallpaper => self.spawn_file_picker(),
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
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            WidgetAction::SetIdleTimeout(secs) => {
                if self.power.idle_timeout_secs != secs {
                    self.power.idle_timeout_secs = secs;
                    niwoe_config::NiwoeConfig::save_idle_timeout(secs);
                    self.power.follow_idle();
                }
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            WidgetAction::SetLockOnIdle(lock) => {
                if self.power.lock_on_idle != lock {
                    self.power.lock_on_idle = lock;
                    niwoe_config::NiwoeConfig::save_lock_on_idle(lock);
                    self.power.follow_idle();
                }
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            WidgetAction::SetSuspendAfter(secs) => {
                if self.power.suspend_after_secs != secs {
                    self.power.suspend_after_secs = secs;
                    niwoe_config::NiwoeConfig::save_suspend_after(secs);
                    self.power.follow_idle();
                }
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            // The page follows once the service has done it.
            WidgetAction::SetPowerProfile(at) => {
                if let Some(profile) = crate::power_profile::PowerProfile::ALL.get(at) {
                    self.deck_mutation.power(*profile);
                }
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            WidgetAction::SetLanguage(language) => self.apply_language(qh, language),
            WidgetAction::SetLayout(layout) => self.set_desktop_layout(qh, layout),
            WidgetAction::SetFreeWindows(free) => self.set_free_windows(qh, free),
            WidgetAction::Access(action) => self.apply_access(qh, action),
            _ => unreachable!("non system action routed to system dispatcher"),
        }
    }

    /// Sound: the default devices and their volume.
    fn dispatch_audio_action(&self, action: WidgetAction) {
        match action {
            // System state, not NIWOE config: wpctl runs in the background
            // and the page redraws when the new state is read back.
            WidgetAction::ToggleMute(flow) => {
                crate::audio::change_in_background(move || crate::audio::toggle_mute(flow));
            }
            WidgetAction::TestMicrophone => crate::audio::mic_test::start(),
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
                self.draw_settings(qh, RepaintReason::Pointer);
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
                self.draw_settings(qh, RepaintReason::Pointer);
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
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            WidgetAction::ToggleBluetoothScan => {
                // One-shot timed discovery (off-thread). Optimistically show the
                // scanning state; re-entering the page re-polls real discovery.
                crate::bluetooth::start_scan();
                self.network.bluetooth.scanning = true;
                self.draw_settings(qh, RepaintReason::Pointer);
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
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            _ => unreachable!("non network action routed to network dispatcher"),
        }
    }

    /// Printers: the user's default, the test page and a new search.
    fn dispatch_printer_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        use crate::printers::{print_test_page, remove, set_default, set_up, PrinterNotice};
        let printers = &mut self.settings.printers;
        match action {
            WidgetAction::SearchPrinters => {
                self.request_settings_refresh(crate::settings_view::SettingsCategory::Printers);
            }
            WidgetAction::PrinterWithDriver => {
                let command = std::process::Command::new(crate::printers::WITH_DRIVER);
                crate::spawn::detached_logged(command, "printer with a driver");
            }
            // One after the other: the password may just be asked for.
            _ if printers.busy() => {}
            WidgetAction::SetUpPrinter(idx) => {
                let first = printers.default_printer.is_none();
                let printer = printers.printers.get(idx).cloned();
                if let Some((name, uri)) = printer.and_then(|p| Some((p.name, p.found?))) {
                    printers.notice = PrinterNotice::Working;
                    self.change_printers(move || set_up(&name, &uri, first));
                }
            }
            WidgetAction::RemovePrinter(idx) => {
                let printer = printers.printers.get(idx).cloned();
                if let Some(printer) = printer.filter(|p| p.found.is_none()) {
                    let other = printers.set_up().find(|p| p.name != printer.name);
                    let next = other.filter(|_| printer.is_default).map(|p| p.name.clone());
                    printers.notice = PrinterNotice::Working;
                    self.change_printers(move || remove(&printer.name, next.as_deref()));
                }
            }
            WidgetAction::SetDefaultPrinter(idx) => {
                if let Some(name) = printers.choose_default(idx) {
                    self.change_printers(move || set_default(&name));
                }
            }
            WidgetAction::PrintTestPage => {
                if let Some(name) = printers.default_printer.clone() {
                    printers.notice = PrinterNotice::TestSending;
                    self.change_printers(move || print_test_page(&name));
                }
            }
            _ => unreachable!("non printer action routed to printer dispatcher"),
        }
        self.draw_settings(qh, RepaintReason::Pointer);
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
            WidgetAction::SetDisplayUse(to) => self.set_display_use(qh, to),
            WidgetAction::SetPrimaryOutput(idx) => self.set_primary_output(qh, idx),
            WidgetAction::SelectOutput(idx) => {
                self.settings.display_pages = crate::settings_view::DisplayPages {
                    output: idx,
                    ..Default::default()
                };
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            WidgetAction::ArrangeOutput(side) => {
                self.arrange_output(qh, self.settings.display_pages.output, |places, index| {
                    crate::output_layout::beside(places, index, side)
                });
            }
            WidgetAction::SetOutputScale(millis) => {
                let output = self.settings.display_pages.output;
                self.change_output(qh, output, |setup| setup.scale = f64::from(millis) / 1000.0);
            }
            WidgetAction::SetOutputTransform(turn) => {
                let output = self.settings.display_pages.output;
                let transform = crate::display_settings::transform_from(Some(turn));
                self.change_output(qh, output, |setup| setup.transform = transform);
            }
            WidgetAction::KeepOutputChange => self.keep_output_change(qh),
            WidgetAction::RevertOutputChange => self.revert_output_change(qh),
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
                self.page.settings.nav.widget_focus = None;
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
                self.page.settings.nav.widget_focus = None;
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
        self.draw_settings(qh, RepaintReason::Pointer);
    }
}
