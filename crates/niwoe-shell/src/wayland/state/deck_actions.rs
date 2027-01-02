impl NiwoeShell {
    pub(crate) fn start_deck_audio(
        &mut self,
        flow: crate::audio::Flow,
        change: crate::deck_mutation::AudioChange,
    ) {
        if let Some(device) = self.audio.snapshot.default_of(flow) {
            self.deck_mutation
                .audio(crate::deck_mutation::AudioRequest {
                    flow,
                    device: device.id,
                    change,
                });
            self.network.dirty = true;
        }
    }

    /// The one way every slider and key of the shell sets a volume: at once,
    /// while it is dragged, without holding up the picture. What comes
    /// faster than it can be set is left out but for the last.
    pub(crate) fn turn_volume(&mut self, flow: crate::audio::Flow, percent: u8) {
        self.start_deck_audio(flow, crate::deck_mutation::AudioChange::Volume(percent));
        self.audio.snapshot.show_volume(flow, percent);
    }

    /// Whether a volume is being set here, so that news of it are our own.
    pub(crate) fn turning_volume(&self) -> bool {
        self.audio.volume_dragging
            || self.audio.quick_settings_volume_pending.is_some()
            || self.settings.slider_drag.is_some()
            || self.deck_mutation.asked_volume().is_some()
    }

    pub(crate) fn poll_deck_mutations(&mut self, qh: &QueueHandle<Self>) {
        let audio = self.deck_mutation.poll_audio();
        let power = self.deck_mutation.power.poll();
        let session = self.deck_mutation.session.poll();
        if let Some(observed) = self.deck_mutation.poll_brightness() {
            self.show_brightness(qh, observed);
        }
        let changed = audio.is_some() || power.is_some() || session.is_some();
        if let Some(Some(observed)) = audio {
            self.audio.snapshot = observed;
            // The next one is on its way: the slider does not jump back.
            if let Some((flow, percent)) = self.deck_mutation.asked_volume() {
                self.audio.snapshot.show_volume(flow, percent);
            }
            if self.shared_popup.is_osd() {
                self.draw_volume_osd(qh, RepaintReason::Clock);
            }
        }
        if let Some(Some(observed)) = power {
            self.power.profile = observed;
        }
        if let Some(Some(observed)) = session {
            if self.power.session != observed {
                let before = std::mem::replace(&mut self.power.session, observed);
                self.say_update_waits(qh, &before);
                if self.launcher.state.open {
                    self.draw_launcher(qh, RepaintReason::Clock);
                }
            }
        }
        if changed {
            let power = crate::settings_view::SettingsCategory::Power;
            if self.page.settings.is_open() && self.effective_settings_category() == power {
                self.draw_settings(qh, RepaintReason::Clock);
            }
            self.draw_network_popup(qh, RepaintReason::Clock);
            self.draw_panel(qh, RepaintReason::Clock);
        }
    }

    /// Once, when an update turns out to need a new login or a restart.
    fn say_update_waits(
        &mut self,
        qh: &QueueHandle<Self>,
        before: &crate::system_power::SessionAbilities,
    ) {
        let Some(need) = self.power.session.restart.as_ref() else {
            return;
        };
        if before.restart.as_ref().map(|old| old.relogin) == Some(need.relogin) {
            return;
        }
        let title = match need.relogin {
            true => t!("Please log in again"),
            false => t!("Please restart"),
        };
        let body = crate::session_menu::restart_note(need).to_owned();
        self.shell_notice(qh, (title, &body));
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
                crate::default_apps::installed_default(category, &self.launcher.state.apps).cloned()
            }
        };
        if let Some(app) = app {
            crate::launcher::LauncherState::launch_desktop_app(app);
        } else if category.is_none() {
            self.shell_notice(qh, crate::launcher::terminal_missing());
        } else {
            tracing::warn!(?category, "no installed default application found");
        }
    }

    /// A tile of the session menu.
    pub(crate) fn session_action(
        &mut self,
        qh: &QueueHandle<Self>,
        hit: crate::session_menu::SessionHit,
    ) {
        use crate::session_menu::SessionHit;
        use crate::widget_action::WidgetAction;
        match hit {
            SessionHit::Lock => {
                self.close_network_popup(crate::wayland::CommitReason::Input);
                self.lock_session();
                return;
            }
            SessionHit::Sleep => {
                self.dispatch_widget_action(qh, WidgetAction::PowerSleep);
                if self.power.armed.is_none() {
                    // Confirmed: the menu is not open when the machine wakes.
                    self.close_network_popup(crate::wayland::CommitReason::Input);
                    self.draw_panel(qh, RepaintReason::Pointer);
                }
            }
            SessionHit::Restart => self.dispatch_widget_action(qh, WidgetAction::PowerRestart),
            SessionHit::Logout => self.dispatch_widget_action(qh, WidgetAction::PowerLogout),
            SessionHit::PowerOff => self.dispatch_widget_action(qh, WidgetAction::PowerOff),
        }
        if self.shared_popup.is_network() {
            self.draw_network_popup(qh, RepaintReason::Pointer);
        }
    }
}
