impl NiwoeShell {
    pub(crate) fn dispatch_widget_action(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        action: WidgetAction,
    ) {
        // Cancel an armed power button on any non-power action — the user
        // changed their mind by clicking somewhere else. Power actions are
        // skipped here; their own handler arms or consumes the armed state.
        let is_power = matches!(
            action,
            WidgetAction::PowerOff
                | WidgetAction::PowerRestart
                | WidgetAction::PowerSleep
                | WidgetAction::PowerLock
                | WidgetAction::PowerLogout
        );
        if !is_power && self.power.armed.is_some() {
            self.power.armed = None;
            self.draw_launcher(qh, RepaintReason::Pointer);
            self.draw_settings(qh, RepaintReason::Pointer);
        }

        // Whatever is chosen closes an open list.
        // A list open in the settings is none of the store's.
        let of_store = matches!(action, WidgetAction::Store(_) | WidgetAction::Updates(_));
        let open_list = (!of_store).then(|| self.settings.form.open.take()).flatten();

        match action {
            WidgetAction::ToggleList(list) => {
                self.settings.form.open = (open_list != Some(list)).then_some(list);
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            WidgetAction::OpenControlCenter(page) => self.navigate_control_center_page(qh, page),
            WidgetAction::StepSettings { forward } => self.step_settings(qh, forward),
            WidgetAction::PageWindow(area, button) => self.press_page_button(area, button),
            WidgetAction::Store(action) => self.dispatch_store_action(qh, action),
            WidgetAction::ToggleCalendar
            | WidgetAction::ToggleNetworkPopup
            | WidgetAction::ToggleWorkspacePopup => self.dispatch_popup_action(qh, action),
            WidgetAction::ToggleSettings
            | WidgetAction::SetLookLight(_)
            | WidgetAction::SetWorld(_)
            | WidgetAction::ApplyWallpaperByIndex(_)
            | WidgetAction::SetWallpaperMode(_)
            | WidgetAction::SetWallpaperOnLogin(_)
            | WidgetAction::SetCursorSize(_)
            | WidgetAction::ApplyCursorThemeByIndex(_)
            | WidgetAction::SetIdleTimeout(_)
            | WidgetAction::SetLockOnIdle(_)
            | WidgetAction::SetSuspendAfter(_)
            | WidgetAction::SetPowerProfile(_)
            | WidgetAction::Access(_)
            | WidgetAction::SetLayout(_)
            | WidgetAction::SetFreeWindows(_)
            | WidgetAction::SetLanguage(_)
            | WidgetAction::SetInput(_)
            | WidgetAction::KeepOutputChange
            | WidgetAction::RevertOutputChange
            | WidgetAction::ToggleMute(_)
            | WidgetAction::TestMicrophone
            | WidgetAction::SetDefaultAudioOutput(_)
            | WidgetAction::SetDefaultAudioInput(_)
            | WidgetAction::ActivateConnection(_)
            | WidgetAction::WifiConnect(_)
            | WidgetAction::ToggleBluetoothPower
            | WidgetAction::ToggleBluetoothScan
            | WidgetAction::BluetoothDevice(_)
            | WidgetAction::SetDefaultPrinter(_)
            | WidgetAction::SetUpPrinter(_)
            | WidgetAction::RemovePrinter(_)
            | WidgetAction::PrintTestPage
            | WidgetAction::SearchPrinters
            | WidgetAction::PrinterWithDriver
            | WidgetAction::BrowseWallpaper
            | WidgetAction::SetPrimaryOutput(_)
            | WidgetAction::SetDisplayUse(_)
            | WidgetAction::SetOutputScale(_)
            | WidgetAction::SelectOutput(_)
            | WidgetAction::ArrangeOutput(_)
            | WidgetAction::SetOutputTransform(_)
            | WidgetAction::SetOutputMode { .. }
            | WidgetAction::DefaultAppsToggleGroup(_)
            | WidgetAction::DefaultAppsToggleType(_)
            | WidgetAction::DefaultAppsPick(_)
            | WidgetAction::DefaultAppsStore(_)
            | WidgetAction::DefaultAppsTypes
            | WidgetAction::DefaultAppsReset
            | WidgetAction::DefaultAppsClosePicker => self.dispatch_settings_action(qh, action),
            WidgetAction::PanelPart(module) => self.toggle_panel_part(qh, module),
            WidgetAction::PowerOff
            | WidgetAction::PowerRestart
            | WidgetAction::PowerSleep
            | WidgetAction::PowerLock
            | WidgetAction::PowerLogout => self.dispatch_power_action(qh, action),
            WidgetAction::PinnedMoveUp(_)
            | WidgetAction::PinnedMoveDown(_)
            | WidgetAction::PinnedRemove(_)
            | WidgetAction::PinnedOpenAdd
            | WidgetAction::PinnedCloseAdd
            | WidgetAction::PinnedAddApp(_) => self.dispatch_pinned_action(qh, action),
            WidgetAction::Workspace(action) => self.dispatch_workspace_action(qh, action),
            WidgetAction::Backup(action) => self.backup_action(qh, action),
            WidgetAction::User(action) => self.user_action(qh, action),
            WidgetAction::Clock(action) => self.clock_action(qh, action),
            WidgetAction::Restore(action) => {
                crate::updates::restore::act(action);
                self.settings.updates = crate::updates::view();
                self.page.settings.nav.widget_focus = None;
                self.draw_settings(qh, RepaintReason::Pointer);
            }
            WidgetAction::Updates(action) => {
                match action {
                    crate::widget_action::UpdatesAction::Check => crate::updates::check_now(),
                    crate::widget_action::UpdatesAction::Install => crate::updates::install_all(),
                    crate::widget_action::UpdatesAction::Cancel => crate::updates::cancel(),
                    crate::widget_action::UpdatesAction::ToggleLog => {
                        crate::updates::toggle_log()
                    }
                }
                // The page changes at once ("Warte auf Bestätigung …").
                self.draw_store(qh, RepaintReason::Pointer);
            }
        }
    }

    fn dispatch_popup_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        match action {
            WidgetAction::ToggleCalendar => {
                self.toggle_calendar_popup(CommitReason::Input);
                self.draw_panel(qh, RepaintReason::Pointer);
                if self.calendar.open {
                    self.draw_calendar_popup(qh, RepaintReason::Pointer);
                }
            }
            WidgetAction::ToggleNetworkPopup => {
                self.toggle_status_menu(qh, false);
            }
            WidgetAction::ToggleWorkspacePopup => {
                self.toggle_workspace_popup(CommitReason::Input);
                self.draw_panel(qh, RepaintReason::Pointer);
                if self.workspace_popup.open {
                    self.draw_workspace_popup(qh, RepaintReason::Pointer);
                }
            }
            _ => unreachable!("non popup action routed to popup dispatcher"),
        }
    }

    fn dispatch_settings_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        match action {
            WidgetAction::ToggleSettings => {
                if self.page.settings.is_open() {
                    self.close_page(crate::control_center::Area::Settings);
                } else {
                    self.settings.search.clear();
                    self.open_settings_category(qh, self.settings.category);
                }
            }
            WidgetAction::SetLookLight(_)
            | WidgetAction::SetWorld(_)
            | WidgetAction::ApplyWallpaperByIndex(_)
            | WidgetAction::SetWallpaperMode(_)
            | WidgetAction::SetWallpaperOnLogin(_)
            | WidgetAction::SetCursorSize(_)
            | WidgetAction::ApplyCursorThemeByIndex(_)
            | WidgetAction::BrowseWallpaper => self.dispatch_appearance_action(qh, action),
            WidgetAction::SetInput(_)
            | WidgetAction::SetIdleTimeout(_)
            | WidgetAction::SetLanguage(_)
            | WidgetAction::Access(_)
            | WidgetAction::SetLayout(_)
            | WidgetAction::SetFreeWindows(_)
            | WidgetAction::SetLockOnIdle(_)
            | WidgetAction::SetSuspendAfter(_)
            | WidgetAction::SetPowerProfile(_) => self.dispatch_system_action(qh, action),
            WidgetAction::ToggleMute(_)
            | WidgetAction::TestMicrophone
            | WidgetAction::SetDefaultAudioOutput(_)
            | WidgetAction::SetDefaultAudioInput(_) => self.dispatch_audio_action(action),
            WidgetAction::ActivateConnection(_)
            | WidgetAction::WifiConnect(_)
            | WidgetAction::ToggleBluetoothPower
            | WidgetAction::ToggleBluetoothScan
            | WidgetAction::BluetoothDevice(_) => self.dispatch_network_action(qh, action),
            WidgetAction::SetDefaultPrinter(_)
            | WidgetAction::SetUpPrinter(_)
            | WidgetAction::RemovePrinter(_)
            | WidgetAction::PrintTestPage
            | WidgetAction::SearchPrinters
            | WidgetAction::PrinterWithDriver => self.dispatch_printer_action(qh, action),
            WidgetAction::SetPrimaryOutput(_)
            | WidgetAction::SetDisplayUse(_)
            | WidgetAction::SetOutputScale(_)
            | WidgetAction::SelectOutput(_)
            | WidgetAction::ArrangeOutput(_)
            | WidgetAction::SetOutputTransform(_)
            | WidgetAction::KeepOutputChange
            | WidgetAction::RevertOutputChange
            | WidgetAction::SetOutputMode { .. } => self.dispatch_display_action(qh, action),
            WidgetAction::DefaultAppsToggleGroup(_)
            | WidgetAction::DefaultAppsToggleType(_)
            | WidgetAction::DefaultAppsPick(_)
            | WidgetAction::DefaultAppsStore(_)
            | WidgetAction::DefaultAppsTypes
            | WidgetAction::DefaultAppsReset
            | WidgetAction::DefaultAppsClosePicker => self.dispatch_default_apps_action(qh, action),
            _ => unreachable!("non settings action routed to settings dispatcher"),
        }
    }
}
