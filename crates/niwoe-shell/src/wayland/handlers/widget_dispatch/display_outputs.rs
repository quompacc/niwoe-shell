impl NiwoeShell {
    /// Read the outputs from niri for the display page.
    pub(crate) fn refresh_outputs(&mut self) {
        match crate::display_settings::outputs() {
            Ok(outputs) => {
                let config = niwoe_config::NiwoeConfig::load();
                let primary = config.outputs.iter().find(|o| o.primary).map(|o| o.name.as_str());
                self.compositor.output_workspaces = crate::display_settings::states(&outputs, primary);
                let count = self.compositor.output_workspaces.len().max(1);
                self.settings.display_pages.output = self.settings.display_pages.output.min(count - 1);
            }
            Err(error) => tracing::warn!("outputs not read from niri: {error}"),
        }
    }

    /// Preview a change to output `idx`; it lasts only if confirmed.
    fn change_output(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        idx: usize,
        change: impl FnOnce(&mut crate::display_settings::OutputSetup),
    ) {
        let Some(name) = self.compositor.output_workspaces.get(idx).and_then(|o| o.output_name.clone()) else {
            return;
        };
        if self.settings.display_trial.as_ref().is_some_and(|t| t.output != name) {
            // One output at a time: settle the other one first.
            self.revert_output_change(qh);
        }
        let outputs = match crate::display_settings::outputs() {
            Ok(outputs) => outputs,
            Err(error) => {
                tracing::warn!("output change skipped: {error}");
                return;
            }
        };
        let Some(output) = outputs.iter().find(|o| o.name == name) else {
            return;
        };
        let current = crate::display_settings::setup_of(output);
        let previous = self
            .settings.display_trial
            .take()
            .map_or_else(|| current.clone(), |trial| trial.previous);
        let mut wanted = current;
        change(&mut wanted);
        // Written before the change, so a crash at any point can undo it.
        crate::display_trial::remember(&name, &previous);
        if let Err(error) = crate::display_settings::apply(&name, &wanted) {
            tracing::warn!("output {name} preview failed: {error}");
            if crate::display_settings::apply(&name, &previous).is_ok() {
                crate::display_trial::forget();
            }
            self.refresh_outputs();
            self.draw_launcher(qh, RepaintReason::Pointer);
            return;
        }
        tracing::info!("output {name} previewed: {wanted:?}");
        self.settings.display_trial = Some(crate::display_settings::Trial {
            output: name,
            previous,
            wanted,
            deadline: std::time::Instant::now() + crate::display_settings::CONFIRM_TIMEOUT,
        });
        self.reschedule_tick();
        self.settings.display_mode_dropdown_open = None;
        self.refresh_outputs();
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// "Behalten": save the previewed setup and hand it to niri's config.
    pub(crate) fn keep_output_change(&mut self, qh: &QueueHandle<NiwoeShell>) {
        let Some(trial) = self.settings.display_trial.take() else {
            return;
        };
        save_output_setup(&trial.output, &trial.wanted);
        write_outputs_kdl();
        crate::display_trial::forget();
        tracing::info!("output {} kept: {:?}", trial.output, trial.wanted);
        self.refresh_outputs();
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// "Zurücknehmen", or the timeout: put the previous setup back.
    pub(crate) fn revert_output_change(&mut self, qh: &QueueHandle<NiwoeShell>) {
        let Some(trial) = self.settings.display_trial.take() else {
            return;
        };
        if let Err(error) = crate::display_settings::apply(&trial.output, &trial.previous) {
            // The record stays: the next shell start tries again.
            tracing::warn!("output {} not reverted: {error}", trial.output);
        } else {
            crate::display_trial::forget();
            tracing::info!("output {} reverted: {:?}", trial.output, trial.previous);
        }
        self.refresh_outputs();
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// From the tick: revert when time is up, else show the countdown.
    pub(crate) fn tick_output_trial(&mut self, qh: &QueueHandle<NiwoeShell>) {
        let Some(trial) = &self.settings.display_trial else {
            return;
        };
        if std::time::Instant::now() >= trial.deadline {
            self.revert_output_change(qh);
        } else if self.launcher.settings_open
            && self.settings.category == crate::settings_view::SettingsCategory::Display
        {
            self.draw_launcher(qh, RepaintReason::Ipc);
        }
    }

    /// Mark the output niri focuses at startup. Needs no preview.
    fn set_primary_output(&mut self, qh: &QueueHandle<NiwoeShell>, idx: usize) {
        if self.settings.display_trial.is_some() {
            return;
        }
        let Some(name) = self.compositor.output_workspaces.get(idx).and_then(|o| o.output_name.clone()) else {
            return;
        };
        // outputs.kdl states every value of an output it lists, so record
        // each output's current setup before listing them.
        if let Ok(outputs) = crate::display_settings::outputs() {
            for output in &outputs {
                save_output_setup(&output.name, &crate::display_settings::setup_of(output));
            }
        }
        niwoe_config::NiwoeConfig::save_primary_output(&name);
        write_outputs_kdl();
        self.refresh_outputs();
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
}

fn save_output_setup(name: &str, setup: &crate::display_settings::OutputSetup) {
    use niwoe_niri::Transform;
    if let Some((width, height, millihz)) = setup.mode {
        niwoe_config::NiwoeConfig::save_output_mode(
            name,
            width as i32,
            height as i32,
            Some(millihz as i32),
        );
    }
    niwoe_config::NiwoeConfig::save_output_scale(name, setup.scale);
    let transform = match setup.transform {
        Transform::_90 => Some("90"),
        Transform::_180 => Some("180"),
        Transform::_270 => Some("270"),
        _ => None,
    };
    niwoe_config::NiwoeConfig::save_output_transform(name, transform);
}

fn write_outputs_kdl() {
    let entries = niwoe_config::NiwoeConfig::load().outputs;
    crate::niri_settings::write("outputs", crate::display_settings::outputs_kdl(&entries));
}
