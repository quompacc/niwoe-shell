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

    fn dispatch_pinned_action(&mut self, qh: &QueueHandle<NiwoeShell>, action: WidgetAction) {
        match action {
            WidgetAction::PinnedMoveUp(idx) => {
                if idx > 0 && idx < self.bar.pinned_apps.len() {
                    self.bar.pinned_apps.swap(idx - 1, idx);
                    self.persist_pinned_apps_and_redraw(qh);
                }
            }
            WidgetAction::PinnedMoveDown(idx) => {
                if idx + 1 < self.bar.pinned_apps.len() {
                    self.bar.pinned_apps.swap(idx, idx + 1);
                    self.persist_pinned_apps_and_redraw(qh);
                }
            }
            WidgetAction::PinnedRemove(idx) => {
                if idx < self.bar.pinned_apps.len() {
                    self.bar.pinned_apps.remove(idx);
                    self.persist_pinned_apps_and_redraw(qh);
                }
            }
            WidgetAction::PinnedOpenAdd => {
                self.settings.pinned_adding = true;
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::PinnedCloseAdd => {
                self.settings.pinned_adding = false;
                self.draw_launcher(qh, RepaintReason::Pointer);
            }
            WidgetAction::PinnedAddApp(idx) => {
                self.add_pinned_app_by_addable_index(qh, idx);
            }
            _ => unreachable!("non pinned action routed to pinned dispatcher"),
        }
    }

    fn persist_pinned_apps_and_redraw(&mut self, qh: &QueueHandle<NiwoeShell>) {
        self.save_pinned_apps();
        self.draw_panel(qh, RepaintReason::Pointer);
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    fn add_pinned_app_by_addable_index(&mut self, qh: &QueueHandle<NiwoeShell>, idx: usize) {
        let pinned_programs: std::collections::HashSet<&str> = self
            .bar.pinned_apps
            .iter()
            .map(|p| p.program.as_str())
            .collect();
        let mut addable: Vec<&crate::launcher::DesktopApp> = self
            .launcher.state
            .apps
            .iter()
            .filter(|a| !pinned_programs.contains(a.program.as_str()))
            .collect();
        addable.sort_by(|a, b| a.name.cmp(&b.name));

        if let Some(app) = addable.get(idx) {
            self.bar.pinned_apps.push(crate::panel::PinnedApp {
                label: app.name.clone(),
                program: app.program.clone(),
                args: app.args.clone(),
                terminal: app.terminal,
                icon_name: app.icon_name.clone(),
            });
            self.save_pinned_apps();
            if let Some(ref icon_name) = app.icon_name {
                crate::output_scale::warm(&mut self.icon_cache, &[icon_name.as_str()], 22);
                crate::output_scale::warm(&mut self.icon_cache, &[icon_name.as_str()], 24);
            }
            self.settings.pinned_adding = false;
            self.draw_panel(qh, RepaintReason::Pointer);
            self.draw_launcher(qh, RepaintReason::Pointer);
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
                        self.make_way_for(&terminal, &[], false);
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
                self.make_way_for(&program, &args, false);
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

    pub(crate) fn handle_context_menu_action(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        action: ContextMenuAction,
        cm: &ContextMenuState,
    ) {
        match action {
            ContextMenuAction::Launch => {
                if let Some(ref wid) = cm.running_window_id {
                    self.niri_focus_window(wid);
                } else {
                    self.make_way_for(&cm.exec, &[], false);
                    if let Some(cmd) = crate::launcher::app_command(&cm.exec, &[], false) {
                        crate::spawn::detached_logged(cmd, &cm.exec);
                    }
                }
            }
            ContextMenuAction::NewWindow => {
                self.make_way_for(&cm.exec, &[], false);
                if let Some(cmd) = crate::launcher::app_command(&cm.exec, &[], false) {
                    crate::spawn::detached_logged(cmd, &cm.exec);
                }
            }
            ContextMenuAction::LaunchInTerminal => {
                self.make_way_for(&cm.exec, &[], true);
                if let Some(cmd) = crate::launcher::app_command(&cm.exec, &[], true) {
                    crate::spawn::detached_logged(cmd, &cm.exec);
                }
            }
            ContextMenuAction::PinToPanel => {
                if !self
                    .bar.pinned_apps
                    .iter()
                    .any(|p| p.program == cm.exec.as_ref())
                {
                    let icon_name = self
                        .launcher.state
                        .apps
                        .iter()
                        .find(|a| a.program == cm.exec.as_ref())
                        .and_then(|a| a.icon_name.clone());
                    self.bar.pinned_apps.push(PinnedApp {
                        label: cm.app_name.to_string(),
                        program: cm.exec.to_string(),
                        args: vec![],
                        terminal: false,
                        icon_name,
                    });
                    self.save_pinned_apps();
                    self.draw_panel(qh, crate::wayland::RepaintReason::Pointer);
                }
            }
            ContextMenuAction::UnpinFromPanel => {
                self.bar.pinned_apps.retain(|p| p.program != cm.exec.as_ref());
                self.save_pinned_apps();
                self.draw_panel(qh, crate::wayland::RepaintReason::Pointer);
            }
            ContextMenuAction::RemoveFromLauncher => {
                self.launcher.hidden_execs.insert(cm.exec.to_string());
                self.save_hidden_apps();
                self.draw_launcher(qh, crate::wayland::RepaintReason::Pointer);
            }
        }
    }
}
