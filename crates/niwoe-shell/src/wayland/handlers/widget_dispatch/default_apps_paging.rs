impl NiwoeShell {
    fn page_default_apps(&mut self, qh: &QueueHandle<Self>, forward: bool) {
        let (Some(category), Some(index)) = (
            self.default_apps.picker_open,
            self.default_apps.index.as_ref(),
        ) else {
            return;
        };
        let count = index
            .apps_for_mime(category.representative_mime())
            .len()
            .min(crate::default_apps::MAX_APPS_PER_CATEGORY);
        let (_, height) = self.launcher_content_size();
        let content_height = crate::settings_view::page_body_height(height);
        let pages = count
            .div_ceil(crate::settings_view::default_apps_page_size(content_height))
            .max(1);
        self.default_apps.page = if forward {
            self.default_apps.page.saturating_add(1).min(pages - 1)
        } else {
            self.default_apps.page.saturating_sub(1)
        };
        self.settings.control_center_nav.widget_focus = Some(focus_after_paging(
            forward,
            self.default_apps.page,
            pages - 1,
            ("default-apps-previous", "default-apps-next"),
        ));
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
}
