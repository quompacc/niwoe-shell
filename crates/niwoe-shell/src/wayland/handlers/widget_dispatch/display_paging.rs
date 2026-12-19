impl NiwoeShell {
    fn page_display(&mut self, qh: &QueueHandle<NiwoeShell>, modes: bool, forward: bool) {
        let count = self.compositor.output_workspaces.len().min(16);
        if count == 0 {
            return;
        }
        self.settings.display_pages.output = self.settings.display_pages.output.min(count - 1);
        let (current, pages) = if modes {
            let (_, height) = self.launcher_content_size();
            let content_height = crate::settings_view::page_body_height(height);
            let indices = crate::settings_view::display_mode_indices(
                &self.compositor.output_workspaces[self.settings.display_pages.output],
            );
            let slots = crate::settings_view::display_mode_page_size(content_height);
            (
                self.settings.display_pages.modes,
                indices.len().div_ceil(slots).max(1),
            )
        } else {
            (self.settings.display_pages.output, count)
        };
        let next = if forward {
            current.saturating_add(1).min(pages - 1)
        } else {
            current.saturating_sub(1)
        };
        if modes {
            self.settings.display_pages.modes = next;
        } else {
            self.settings.display_pages.output = next;
            self.settings.display_pages.modes = 0;
            self.settings.display_mode_dropdown_open = None;
        }
        self.settings.control_center_nav.widget_focus = Some(match (modes, next > 0) {
            (true, true) => "display-modes-previous",
            (true, false) => "display-modes-next",
            (false, true) => "display-outputs-previous",
            (false, false) => "display-outputs-next",
        });
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
}
