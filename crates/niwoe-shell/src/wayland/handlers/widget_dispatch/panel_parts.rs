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

    /// Dragging a row by its grip: the others make room at once, letting
    /// go saves. True when nothing else is to act on the event.
    pub(crate) fn drag_panel_part(
        &mut self,
        qh: &QueueHandle<NiwoeShell>,
        event: &niwoe_ui::Event,
        over: Option<(&str, niwoe_ui::Rect)>,
    ) -> bool {
        use crate::control_center::panel_modules::{Dragged, PanelDrag};
        use niwoe_ui::{Event, PointerButton};
        let left = PointerButton::Left;
        let row = niwoe_tokens::Form::DEFAULT.row_height;
        match event {
            Event::PointerPress { button, .. } if *button == left => {
                let Some((dragged, at, area)) = over.and_then(|(id, area)| {
                    if let Some(at) = crate::workspace_settings::gripped_by(id) {
                        return Some((Dragged::Workspace(at), at, area));
                    }
                    let module = crate::control_center::panel_modules::gripped_by(id)?;
                    let modules = &self.settings.panel_settings.modules;
                    let at = modules.iter().position(|other| *other == module)?;
                    Some((Dragged::Module(module), at, area))
                }) else {
                    return false;
                };
                self.settings.panel_drag = Some(PanelDrag {
                    row: dragged,
                    top: area.y + area.height / 2 - row / 2 - at as i32 * row,
                });
                true
            }
            Event::PointerMove { position } => {
                let Some(drag) = self.settings.panel_drag else {
                    return false;
                };
                let to = (position.y - drag.top).max(0) / row;
                match drag.row {
                    Dragged::Module(module) => self.move_panel_part(qh, module, to as usize),
                    Dragged::Workspace(from) => {
                        let last = self.workspace_settings.config.len().saturating_sub(1);
                        let to = (to as usize).min(last);
                        if to != from && self.move_workspace_row(qh, from, to, false) {
                            self.settings.panel_drag = Some(PanelDrag {
                                row: Dragged::Workspace(to),
                                ..drag
                            });
                        }
                    }
                }
                true
            }
            Event::PointerRelease { button, .. } if *button == left => {
                if !self.drop_panel_part(qh) {
                    return false;
                }
                self.draw_launcher(qh, RepaintReason::Pointer);
                true
            }
            _ => false,
        }
    }

    /// Let go outside the page. True when a row was being dragged.
    pub(crate) fn drop_panel_part(&mut self, qh: &QueueHandle<NiwoeShell>) -> bool {
        use crate::control_center::panel_modules::Dragged;
        let dragged = self.settings.panel_drag.take();
        match dragged.map(|drag| drag.row) {
            Some(Dragged::Module(_)) => self.save_panel_parts(),
            Some(Dragged::Workspace(_)) => self.save_workspaces(qh),
            None => {}
        }
        dragged.is_some()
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
