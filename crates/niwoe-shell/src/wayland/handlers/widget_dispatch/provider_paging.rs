impl NiwoeShell {
    fn page_providers(&mut self, qh: &QueueHandle<NiwoeShell>, forward: bool) {
        use crate::settings_view::SettingsCategory;
        let category = self.effective_settings_category();
        let (width, height) = self.launcher_content_size();
        let content_height = crate::settings_view::page_body_height(height);
        let pages = |count: usize| {
            let slots = crate::settings_view::provider_page_size(category, content_height);
            count.div_ceil(slots).max(1)
        };
        let pages = match category {
            SettingsCategory::Network => pages(
                self.network
                    .profiles
                    .len()
                    .min(8)
                    .max(self.network.wifi_networks.len().min(10)),
            ),
            SettingsCategory::Sound => pages(
                self.audio
                    .snapshot
                    .outputs
                    .len()
                    .max(self.audio.snapshot.inputs.len())
                    .min(8),
            ),
            SettingsCategory::Bluetooth => pages(self.network.bluetooth.devices.len().min(8)),
            // The shortcut pages hold whole columns; the page counts them.
            SettingsCategory::Shortcuts => crate::settings_view::shortcut_page_count(
                self.settings.shortcuts.shown(),
                width.saturating_sub(niwoe_tokens::ControlCenter::DEFAULT.sidebar_width as u32),
                content_height,
            ),
            _ => return,
        };
        let last = pages - 1;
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
