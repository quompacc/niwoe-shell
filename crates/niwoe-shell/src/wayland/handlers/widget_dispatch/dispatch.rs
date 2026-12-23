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
        }

        // Whatever is chosen closes an open list.
        let open_list = self.settings.form.open.take();

        match action {
            WidgetAction::ToggleList(list) => {
                self.settings.form.open = (open_list != Some(list)).then_some(list);
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::OpenControlCenter(page) => self.navigate_control_center_page(qh, page),
            WidgetAction::LaunchApp { .. } | WidgetAction::LaunchExec(_) => {
                self.dispatch_launch_action(qh, action);
            }
            WidgetAction::Store(action) => self.dispatch_store_action(qh, action),
            WidgetAction::ToggleCalendar
            | WidgetAction::ToggleNetworkPopup
            | WidgetAction::ToggleWorkspacePopup => self.dispatch_popup_action(qh, action),
            WidgetAction::ToggleSettings
            | WidgetAction::ReturnToHub
            | WidgetAction::ApplyThemeByIndex(_)
            | WidgetAction::ApplyWallpaperByIndex(_)
            | WidgetAction::SetWallpaperMode(_)
            | WidgetAction::SetWallpaperOnLogin(_)
            | WidgetAction::SetCursorSize(_)
            | WidgetAction::ApplyCursorThemeByIndex(_)
            | WidgetAction::SetIdleTimeout(_)
            | WidgetAction::SetLockOnIdle(_)
            | WidgetAction::Access(_)
            | WidgetAction::SetLayout(_)
            | WidgetAction::SetLanguage(_)
            | WidgetAction::SetInput(_)
            | WidgetAction::KeepOutputChange
            | WidgetAction::RevertOutputChange
            | WidgetAction::SetDefaultSinkVolume(_)
            | WidgetAction::ToggleDefaultSinkMute
            | WidgetAction::SetDefaultAudioOutput(_)
            | WidgetAction::SetDefaultAudioInput(_)
            | WidgetAction::ActivateConnection(_)
            | WidgetAction::WifiConnect(_)
            | WidgetAction::ToggleBluetoothPower
            | WidgetAction::ToggleBluetoothScan
            | WidgetAction::BluetoothDevice(_)
            | WidgetAction::SetDefaultPrinter(_)
            | WidgetAction::PrintTestPage
            | WidgetAction::SearchPrinters
            | WidgetAction::BrowseWallpaper
            | WidgetAction::SetPrimaryOutput(_)
            | WidgetAction::CycleOutputScale(_)
            | WidgetAction::SelectOutput(_)
            | WidgetAction::ArrangeOutput(_)
            | WidgetAction::CycleOutputTransform(_)
            | WidgetAction::ToggleOutputModeDropdown(_)
            | WidgetAction::PageDisplay { .. }
            | WidgetAction::PageProviders { .. }
            | WidgetAction::SetOutputMode { .. }
            | WidgetAction::DefaultAppsToggleGroup(_)
            | WidgetAction::DefaultAppsToggleType(_)
            | WidgetAction::DefaultAppsPick(_)
            | WidgetAction::DefaultAppsStore(_)
            | WidgetAction::DefaultAppsTypes
            | WidgetAction::DefaultAppsReset
            | WidgetAction::DefaultAppsClosePicker => self.dispatch_settings_action(qh, action),
            WidgetAction::PageDefaultApps { choices, forward } => {
                self.page_default_apps(qh, choices, forward)
            }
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
            WidgetAction::Restore(action) => {
                crate::updates::restore::act(action);
                self.settings.updates = crate::updates::view();
                self.settings.control_center_nav.widget_focus = None;
                self.launcher.dirty = true;
                self.draw_launcher(qh, RepaintReason::Pointer);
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
                self.launcher.dirty = true;
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
        }
    }

    fn dispatch_launch_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        match action {
            WidgetAction::LaunchApp { program, args } => {
                if let Some(cmd) = crate::launcher::app_command(&program, &args, false) {
                    crate::spawn::detached_logged(cmd, &program);
                }
            }
            WidgetAction::LaunchExec(exec) => {
                if let Some(cmd) = crate::launcher::app_command(&exec, &[], false) {
                    crate::spawn::detached_logged(cmd, &exec);
                }
            }
            _ => unreachable!("non launch action routed to launch dispatcher"),
        }
        // Mirror handle_launcher_click's behavior: any launch via a widget
        // click should dismiss the launcher so the new window is not occluded.
        // No-op when launcher is closed (close_launcher_after_launch checks).
        self.close_launcher_after_launch(qh, RepaintReason::Pointer);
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
                self.toggle_network_popup(CommitReason::Input);
                self.draw_panel(qh, RepaintReason::Pointer);
                if self.shared_popup.is_network() {
                    self.draw_network_popup(qh, RepaintReason::Pointer);
                }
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
            WidgetAction::ReturnToHub => self.return_to_hub(qh),
            WidgetAction::ToggleSettings => {
                if self.launcher.settings_open {
                    self.close_settings(qh);
                } else {
                    self.settings.search.clear();
                    self.open_settings_category(qh, self.settings.category);
                }
            }
            WidgetAction::ApplyThemeByIndex(_)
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
            | WidgetAction::SetLockOnIdle(_) => self.dispatch_system_action(qh, action),
            WidgetAction::SetDefaultSinkVolume(_)
            | WidgetAction::ToggleDefaultSinkMute
            | WidgetAction::SetDefaultAudioOutput(_)
            | WidgetAction::SetDefaultAudioInput(_) => self.dispatch_audio_action(action),
            WidgetAction::ActivateConnection(_)
            | WidgetAction::WifiConnect(_)
            | WidgetAction::ToggleBluetoothPower
            | WidgetAction::ToggleBluetoothScan
            | WidgetAction::BluetoothDevice(_) => self.dispatch_network_action(qh, action),
            WidgetAction::SetDefaultPrinter(_)
            | WidgetAction::PrintTestPage
            | WidgetAction::SearchPrinters => self.dispatch_printer_action(qh, action),
            WidgetAction::SetPrimaryOutput(_)
            | WidgetAction::CycleOutputScale(_)
            | WidgetAction::SelectOutput(_)
            | WidgetAction::ArrangeOutput(_)
            | WidgetAction::CycleOutputTransform(_)
            | WidgetAction::KeepOutputChange
            | WidgetAction::RevertOutputChange
            | WidgetAction::PageProviders { .. }
            | WidgetAction::PageDisplay { .. }
            | WidgetAction::ToggleOutputModeDropdown(_)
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
