impl NiwoeShell {
    fn page_providers(&mut self, qh: &QueueHandle<NiwoeShell>, forward: bool) {
        use crate::settings_view::SettingsCategory;
        let category = self.effective_settings_category();
        let count = match category {
            SettingsCategory::Network => self
                .network
                .profiles
                .len()
                .min(8)
                .max(self.network.wifi_networks.len().min(10)),
            SettingsCategory::Sound => self
                .audio
                .snapshot
                .outputs
                .len()
                .max(self.audio.snapshot.inputs.len())
                .min(8),
            SettingsCategory::Bluetooth => self.network.bluetooth.devices.len().min(8),
            _ => return,
        };
        let (_, height) = self.launcher_content_size();
        let content_height = crate::settings_view::page_body_height(height);
        let slots = crate::settings_view::provider_page_size(category, content_height);
        let last = count.div_ceil(slots).max(1) - 1;
        let current = self.settings.provider_page.min(last);
        self.settings.provider_page = if forward {
            current.saturating_add(1).min(last)
        } else {
            current.saturating_sub(1)
        };
        self.settings.control_center_nav.widget_focus = Some(if self.settings.provider_page > 0 {
            "provider-page-previous"
        } else {
            "provider-page-next"
        });
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
}
