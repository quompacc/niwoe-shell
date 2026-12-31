impl NiwoeShell {
    fn apply_output_mode_selection(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        output_index: usize,
        mode_index: usize,
    ) {
        let Some(mode) = self
            .compositor.output_workspaces
            .get(output_index)
            .and_then(|output| output.modes.get(mode_index))
            .filter(|mode| mode.width > 0 && mode.height > 0)
            .cloned()
        else {
            return;
        };
        let wanted = (
            mode.width as u16,
            mode.height as u16,
            mode.refresh_millihz.unwrap_or(0).max(0) as u32,
        );
        self.change_output(qh, output_index, |setup| setup.mode = Some(wanted));
    }

    pub(crate) fn dispatch_power_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        let id = match action {
            WidgetAction::PowerOff => "power-off",
            WidgetAction::PowerRestart => "power-restart",
            WidgetAction::PowerSleep => "power-sleep",
            WidgetAction::PowerLock => "power-lock",
            WidgetAction::PowerLogout => "power-logout",
            _ => unreachable!("non power action routed to power dispatcher"),
        };
        // Locking loses nothing: it runs at once, as in the status menu.
        if matches!(action, WidgetAction::PowerLock) {
            self.close_launcher_after_launch(qh, RepaintReason::Pointer);
            self.lock_session();
            return;
        }
        if !self.try_consume_armed_power(id) {
            self.arm_power(qh, id);
            return;
        }

        self.close_launcher_after_launch(qh, RepaintReason::Pointer);

        if let Some(action) = system_power_action(action) {
            tracing::info!(?action, "power: request through platform session service");
            if !crate::system_power::request(action) {
                tracing::warn!(?action, "power: worker thread creation failed");
                self.arm_power(qh, id);
            }
            return;
        }

        tracing::info!("power: logout requested - asking niri to quit");
        if !self.niri_quit() {
            tracing::warn!("power: logout request failed - niri unavailable");
            self.arm_power(qh, id);
        }
    }

    pub(crate) fn handle_desktop_context_menu_action(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        action: DesktopContextMenuAction,
    ) {
        match action {
            DesktopContextMenuAction::Terminal => {
                match crate::launcher::terminal_program() {
                    Some(terminal) => {
                        crate::spawn::detached_logged(
                            std::process::Command::new(&terminal),
                            &terminal,
                        );
                    }
                    None => self.shell_notice(qh, crate::launcher::terminal_missing()),
                }
            }
            DesktopContextMenuAction::Launcher => {
                if !self.launcher.state.open {
                    self.handle_panel_click(qh, crate::wayland::ClickAction::ToggleLauncher);
                }
            }
            DesktopContextMenuAction::FileManager => {
                let (program, args) = crate::default_apps::pick_file_manager();
                tracing::info!(
                    "desktop menu: launching file manager {} {:?}",
                    program,
                    args
                );
                if let Some(cmd) = crate::launcher::app_command(&program, &args, false) {
                    crate::spawn::detached_logged(cmd, &program);
                }
            }
            DesktopContextMenuAction::Settings => {
                self.open_settings_category(qh, crate::settings_view::SettingsCategory::Cursor);
            }
            DesktopContextMenuAction::LockScreen => {
                self.lock_session();
            }
        }
    }

    pub(crate) fn handle_settings_sub_action(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        action: crate::context_menu::SettingsSubAction,
    ) {
        use crate::context_menu::SettingsSubAction;
        let cat = match action {
            SettingsSubAction::Display => crate::settings_view::SettingsCategory::Display,
            SettingsSubAction::Wallpaper => crate::settings_view::SettingsCategory::Theme,
            SettingsSubAction::Theme => crate::settings_view::SettingsCategory::Cursor,
            SettingsSubAction::Sound => crate::settings_view::SettingsCategory::Sound,
            SettingsSubAction::Network => crate::settings_view::SettingsCategory::Network,
            SettingsSubAction::Power => crate::settings_view::SettingsCategory::Power,
        };
        self.open_settings_category(qh, cat);
    }
}
