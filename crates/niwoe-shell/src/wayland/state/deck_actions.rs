impl NiwoeShell {
    pub(crate) fn start_deck_audio(&mut self, change: crate::deck_mutation::AudioChange) {
        if let Some(device) = self.audio.snapshot.default_output.as_ref() {
            self.deck_mutation
                .audio(crate::deck_mutation::AudioRequest {
                    device: device.id,
                    change,
                });
            self.network.dirty = true;
        }
    }

    pub(crate) fn poll_deck_mutations(&mut self, qh: &QueueHandle<Self>) {
        let audio = self.deck_mutation.poll_audio();
        let power = self.deck_mutation.power.poll();
        let session = self.deck_mutation.session.poll();
        let changed = audio.is_some() || power.is_some() || session.is_some();
        if let Some(Some(observed)) = audio {
            self.audio.snapshot = observed;
            self.draw_audio_popup(qh, RepaintReason::Clock);
            if self.shared_popup.is_osd() {
                self.draw_volume_osd(qh, RepaintReason::Clock);
            }
        }
        if let Some(Some(observed)) = power {
            self.power.profile = observed;
        }
        if let Some(Some(observed)) = session {
            if self.power.session != observed {
                self.power.session = observed;
                if self.launcher.state.open {
                    self.draw_launcher(qh, RepaintReason::Clock);
                }
            }
        }
        if changed {
            self.draw_network_popup(qh, RepaintReason::Clock);
            self.draw_panel(qh, RepaintReason::Clock);
        }
    }

    pub(crate) fn launch_default_app(
        &mut self,
        qh: &QueueHandle<Self>,
        category: Option<crate::default_apps::DefaultAppCategory>,
    ) {
        let app = match category {
            None => crate::launcher::terminal_program().map(|program| {
                crate::launcher::DesktopApp::new("Terminal".into(), vec![program], false)
            }),
            Some(category) => {
                let preferred = crate::default_apps::query_default(category.representative_mime());
                let apps = &self.launcher.state.apps;
                preferred
                    .as_ref()
                    .and_then(|id| apps.iter().find(|app| &app.desktop_id == id))
                    .or_else(|| {
                        category
                            .preferred_desktop_ids()
                            .iter()
                            .find_map(|id| apps.iter().find(|app| app.desktop_id == *id))
                    })
                    .cloned()
            }
        };
        if let Some(app) = app {
            crate::launcher::LauncherState::launch_desktop_app(app);
        } else if category.is_none() {
            self.shell_notice(qh, crate::launcher::TERMINAL_MISSING);
        } else {
            tracing::warn!(?category, "no installed default application found");
        }
    }

    pub(crate) fn dispatch_deck_action(
        &mut self,
        qh: &QueueHandle<Self>,
        hit: crate::quick_settings_popup::QuickSettingsHit,
    ) {
        use crate::quick_settings_popup::QuickSettingsHit;
        match hit {
            QuickSettingsHit::Bluetooth => {
                self.open_settings_category(qh, crate::settings_view::SettingsCategory::Bluetooth)
            }
            QuickSettingsHit::Display => {
                self.open_settings_category(qh, crate::settings_view::SettingsCategory::Display)
            }
            QuickSettingsHit::Settings => self
                .open_settings_category(qh, crate::settings_view::SettingsCategory::SystemOverview),
            QuickSettingsHit::Workspace => {
                self.handle_panel_click(qh, crate::wayland::ClickAction::ToggleLauncher)
            }
            QuickSettingsHit::Network => {
                self.switch_network_tab(qh, crate::network_popup::NetworkTab::Wifi);
            }
            QuickSettingsHit::AudioMute => {
                self.start_deck_audio(crate::deck_mutation::AudioChange::Mute(
                    !self
                        .audio
                        .snapshot
                        .default_output
                        .as_ref()
                        .is_some_and(|d| d.muted),
                ));
                self.draw_network_popup(qh, RepaintReason::Pointer);
            }
            QuickSettingsHit::Volume(volume) => {
                self.start_deck_audio(crate::deck_mutation::AudioChange::Volume(volume.min(100)));
                self.draw_network_popup(qh, RepaintReason::Pointer);
            }
            QuickSettingsHit::PowerProfile => {
                use crate::power_profile::PowerProfile;
                if let Some(current) = self.power.profile {
                    let idx = PowerProfile::ALL
                        .iter()
                        .position(|p| *p == current)
                        .unwrap_or(0);
                    self.deck_mutation
                        .power(PowerProfile::ALL[(idx + 1) % PowerProfile::ALL.len()]);
                    self.draw_network_popup(qh, RepaintReason::Pointer);
                }
            }
            QuickSettingsHit::Lock => {
                self.close_network_popup(crate::wayland::CommitReason::Input);
                self.lock_session();
            }
            QuickSettingsHit::Sleep => {
                self.dispatch_widget_action(qh, crate::widget_action::WidgetAction::PowerSleep);
                if self.power.armed.is_none() {
                    // Confirmed: the menu is not open when the machine wakes.
                    self.close_network_popup(crate::wayland::CommitReason::Input);
                    self.draw_panel(qh, RepaintReason::Pointer);
                } else if self.shared_popup.is_network() {
                    self.draw_network_popup(qh, RepaintReason::Pointer);
                }
            }
            QuickSettingsHit::Restart => {
                self.dispatch_widget_action(qh, crate::widget_action::WidgetAction::PowerRestart);
                if self.shared_popup.is_network() {
                    self.draw_network_popup(qh, RepaintReason::Pointer);
                }
            }
            QuickSettingsHit::Logout => {
                self.dispatch_widget_action(qh, crate::widget_action::WidgetAction::PowerLogout);
                if self.shared_popup.is_network() {
                    self.draw_network_popup(qh, RepaintReason::Pointer);
                }
            }
            QuickSettingsHit::PowerOff => {
                self.dispatch_widget_action(qh, crate::widget_action::WidgetAction::PowerOff);
                if self.shared_popup.is_network() {
                    self.draw_network_popup(qh, RepaintReason::Pointer);
                }
            }
            QuickSettingsHit::Card => {}
        }
    }
}
