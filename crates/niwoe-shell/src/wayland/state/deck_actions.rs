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
                crate::default_apps::installed_default(category, &self.launcher.state.apps).cloned()
            }
        };
        if let Some(app) = app {
            self.make_way_for(&app.program, &app.args, app.terminal);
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
