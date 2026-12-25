impl NiwoeShell {
    /// Read the outputs from niri for the display page.
    pub(crate) fn refresh_outputs(&mut self) {
        match crate::display_settings::outputs() {
            Ok(outputs) => {
                let here = self
                    .screen_on(self.surfaces.launcher.output.as_ref())
                    .map(|screen| screen.name.clone());
                let sides = self.compositor.band.sides.as_ref();
                let primary = sides.map(|sides| sides.main.name.as_str());
                self.compositor.output_workspaces = crate::display_settings::states(&outputs, primary, here.as_deref());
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
        self.preview_outputs(qh, idx, |setups, index| {
            crate::display_settings::change(setups, index, change);
        });
    }

    /// Preview output `idx` at another place.
    fn arrange_output(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        idx: usize,
        arrange: impl FnOnce(&[crate::output_layout::Place], usize) -> Vec<crate::output_layout::Place>,
    ) {
        self.preview_outputs(qh, idx, |setups, index| {
            crate::display_settings::arrange(setups, |places| arrange(places, index));
        });
    }

    fn preview_outputs(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        idx: usize,
        change: impl FnOnce(&mut crate::display_settings::Setups, usize),
    ) {
        let Some(name) = self.compositor.output_workspaces.get(idx).and_then(|o| o.output_name.clone()) else {
            return;
        };
        let current = match crate::display_settings::outputs() {
            Ok(outputs) => crate::display_settings::setups_of(&outputs),
            Err(error) => {
                tracing::warn!("output change skipped: {error}");
                return;
            }
        };
        let Some(index) = current.iter().position(|(output, _)| *output == name) else {
            return;
        };
        let mut wanted = current.clone();
        change(&mut wanted, index);
        if wanted == current {
            self.draw_launcher(qh, RepaintReason::Pointer);
            return;
        }
        // Further changes belong to the same preview.
        let previous = self
            .settings.display_trial
            .take()
            .map_or(current, |trial| trial.previous);
        // Written before the change, so a crash at any point can undo it.
        crate::display_trial::remember(&previous);
        if let Err(error) = crate::display_settings::apply(&wanted) {
            tracing::warn!("output preview failed: {error}");
            if crate::display_settings::apply(&previous).is_ok() {
                crate::display_trial::forget();
            }
            self.refresh_outputs();
            self.draw_launcher(qh, RepaintReason::Pointer);
            return;
        }
        tracing::info!("outputs previewed: {wanted:?}");
        self.settings.display_trial = Some(crate::display_settings::Trial {
            previous,
            wanted,
            deadline: std::time::Instant::now() + crate::display_settings::CONFIRM_TIMEOUT,
        });
        self.reschedule_tick();
        // The question whether to keep it is at the top.
        self.settings.form = Default::default();
        self.refresh_outputs();
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// "Behalten": save the previewed setup and hand it to niri's config.
    pub(crate) fn keep_output_change(&mut self, qh: &QueueHandle<NiwoeShell>) {
        let Some(trial) = self.settings.display_trial.take() else {
            return;
        };
        for (output, setup) in &trial.wanted {
            save_output_setup(output, setup);
        }
        self.arrange_sides();
        crate::display_trial::forget();
        tracing::info!("outputs kept: {:?}", trial.wanted);
        self.refresh_outputs();
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// "Zurücknehmen", or the timeout: put the previous setup back.
    pub(crate) fn revert_output_change(&mut self, qh: &QueueHandle<NiwoeShell>) {
        let Some(trial) = self.settings.display_trial.take() else {
            return;
        };
        self.settings.display_pages.drag = None;
        if let Err(error) = crate::display_settings::apply(&trial.previous) {
            // The record stays: the next shell start tries again.
            tracing::warn!("outputs not reverted: {error}");
        } else {
            crate::display_trial::forget();
            tracing::info!("outputs reverted: {:?}", trial.previous);
        }
        self.arrange_sides();
        self.refresh_outputs();
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// Dragging a monitor in the picture. `over` is the widget under the
    /// pointer. True when nothing else is to act on the event.
    pub(crate) fn drag_output(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        event: &niwoe_ui::Event,
        over: Option<&str>,
    ) -> bool {
        use niwoe_ui::{Event, PointerButton};
        let left = PointerButton::Left;
        match event {
            Event::PointerPress { position, button } if *button == left => {
                let Some(crate::widget_action::WidgetAction::SelectOutput(output)) =
                    over.and_then(crate::widget_action::action_for_id)
                else {
                    return false;
                };
                self.settings.display_pages.output = output;
                self.settings.display_pages.drag = Some(crate::settings_view::DisplayDrag {
                    output,
                    start: (position.x, position.y),
                    dx: 0,
                    dy: 0,
                });
                false
            }
            Event::PointerMove { position } => {
                let Some(drag) = &mut self.settings.display_pages.drag else {
                    return false;
                };
                drag.dx = position.x - drag.start.0;
                drag.dy = position.y - drag.start.1;
                self.draw_launcher(qh, RepaintReason::Pointer);
                true
            }
            Event::PointerRelease { button, .. } if *button == left => {
                let Some(drag) = self.settings.display_pages.drag.take() else {
                    return false;
                };
                if !drag.moved() {
                    return false;
                }
                self.settings.preview_widget_state = None;
                let placed = crate::settings_view::placed_outputs(&self.compositor.output_workspaces);
                let (width, _) = self.launcher_content_size();
                let content_width =
                    width.saturating_sub(niwoe_tokens::ControlCenter::DEFAULT.sidebar_width as u32);
                let factor = crate::settings_view::display_map_frame(
                    &placed,
                    content_width,
                )
                .factor;
                self.arrange_output(qh, drag.output, |places, index| {
                    let x = places[index].x + (drag.dx as f32 / factor) as i32;
                    let y = places[index].y + (drag.dy as f32 / factor) as i32;
                    crate::output_layout::dropped(places, index, x, y)
                });
                true
            }
            _ => false,
        }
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

    /// Go on with the windows on the next display, or show the same picture.
    pub(crate) fn set_display_use(&mut self, qh: &QueueHandle<NiwoeShell>, to: niwoe_config::DisplayUse) {
        if self.settings.display_trial.is_some() {
            return;
        }
        niwoe_config::NiwoeConfig::save_display_use(to);
        self.arrange_sides();
        self.tend_band();
        self.refresh_outputs();
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// Mark the main display. Needs no preview.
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
            for (output, setup) in crate::display_settings::setups_of(&outputs) {
                save_output_setup(&output, &setup);
            }
        }
        niwoe_config::NiwoeConfig::save_primary_output(&name);
        self.arrange_sides();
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
    if let Some((x, y)) = setup.position {
        niwoe_config::NiwoeConfig::save_output_position(name, x, y);
    }
}
