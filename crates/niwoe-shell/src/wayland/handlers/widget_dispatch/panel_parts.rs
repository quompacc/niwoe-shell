impl NiwoeShell {
    fn toggle_panel_part(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        module: niwoe_config::panel_preferences::PanelModule,
    ) {
        let parts = &mut self.settings.panel_settings;
        parts.modules = crate::control_center::panel_modules::toggled(&parts.modules, module);
        self.save_panel_parts();
        self.show_panel_parts(qh);
    }

    /// Dragging a module by its grip: the others make room at once, letting
    /// go saves. True when nothing else is to act on the event.
    pub(crate) fn drag_panel_part(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        event: &niwoe_ui::Event,
        over: Option<(&str, niwoe_ui::Rect)>,
    ) -> bool {
        use niwoe_ui::{Event, PointerButton};
        let left = PointerButton::Left;
        let row = niwoe_tokens::Form::DEFAULT.row_height;
        match event {
            Event::PointerPress { button, .. } if *button == left => {
                let Some((module, area)) = over.and_then(|(id, area)| {
                    let module = crate::control_center::panel_modules::gripped_by(id)?;
                    Some((module, area))
                }) else {
                    return false;
                };
                let modules = &self.settings.panel_settings.modules;
                let at = modules.iter().position(|other| *other == module);
                self.settings.panel_drag = at.map(|at| crate::control_center::panel_modules::PanelDrag {
                    module,
                    top: area.y + area.height / 2 - row / 2 - at as i32 * row,
                });
                true
            }
            Event::PointerMove { position } => {
                let Some(drag) = self.settings.panel_drag else {
                    return false;
                };
                let to = (position.y - drag.top).max(0) / row;
                self.move_panel_part(qh, drag.module, to as usize);
                true
            }
            Event::PointerRelease { button, .. } if *button == left => {
                if self.settings.panel_drag.take().is_none() {
                    return false;
                }
                self.save_panel_parts();
                self.draw_launcher(qh, RepaintReason::Pointer);
                true
            }
            _ => false,
        }
    }

    /// Let go outside the page. True when a module was being dragged.
    pub(crate) fn drop_panel_part(&mut self) -> bool {
        let dragged = self.settings.panel_drag.take().is_some();
        if dragged {
            self.save_panel_parts();
        }
        dragged
    }

    /// An arrow key on a focused grip.
    pub(crate) fn step_panel_part(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        module: niwoe_config::panel_preferences::PanelModule,
        later: bool,
    ) {
        let modules = &self.settings.panel_settings.modules;
        let Some(at) = modules.iter().position(|other| *other == module) else {
            return;
        };
        let to = if later { at + 1 } else { at.saturating_sub(1) };
        self.move_panel_part(qh, module, to);
        self.save_panel_parts();
    }

    fn move_panel_part(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        module: niwoe_config::panel_preferences::PanelModule,
        to: usize,
    ) {
        let parts = &mut self.settings.panel_settings;
        let next = crate::control_center::panel_modules::moved(&parts.modules, module, to);
        if next != parts.modules {
            parts.modules = next;
            // Another row is under the pointer now.
            self.settings.preview_widget_state = None;
            self.show_panel_parts(qh);
        }
    }

    pub(crate) fn save_panel_parts(&mut self) {
        let path = niwoe_config::panel_preferences::PanelPreferences::default_path();
        self.settings.panel_settings.save_to(&path);
    }

    fn show_panel_parts(&mut self, qh: &QueueHandle<NiwoeShell>) {
        self.invalidate_bars();
        self.draw_panel(qh, RepaintReason::Pointer);
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
}
