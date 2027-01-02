impl NiwoeShell {
    /// The one way every slider of the shell sets the light of the built-in
    /// screen: shown at once, set on a worker.
    pub(crate) fn turn_brightness(&mut self, percent: u8) {
        let percent = niwoe_ctl::backlight::allowed(percent);
        self.power.brightness = Some(percent);
        self.deck_mutation.brightness(percent);
    }

    /// Its keys were pressed; `niwoe-ctl` has set it already.
    pub(crate) fn brightness_changed(&mut self, qh: &QueueHandle<Self>, percent: u8) {
        self.power.brightness = Some(percent);
        if self.brightness_in_view() {
            self.draw_settings(qh, RepaintReason::Ipc);
        } else {
            self.show_osd(qh, SharedPopup::BrightnessOsd);
        }
    }

    /// What was read after a change, or when its page opened. A slider that
    /// is being dragged stays under the pointer.
    fn show_brightness(&mut self, qh: &QueueHandle<Self>, observed: Option<u8>) {
        let dragged = self.audio.volume_dragging || self.settings.slider_drag.is_some();
        if dragged || observed == self.power.brightness {
            return;
        }
        self.power.brightness = observed;
        if self.brightness_in_view() {
            self.draw_settings(qh, RepaintReason::Ipc);
        }
        if self.shared_popup == SharedPopup::BrightnessOsd {
            self.draw_volume_osd(qh, RepaintReason::Ipc);
        }
    }

    fn brightness_in_view(&self) -> bool {
        let display = crate::settings_view::SettingsCategory::Display;
        self.page.settings.is_open()
            && self.effective_settings_category() == display
            && crate::settings_view::brightness_in_view(
                &self.compositor.output_workspaces,
                self.settings.display_pages.output,
            )
    }
}
