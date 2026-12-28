use smithay_client_toolkit::output::{OutputHandler, OutputState};
use wayland_client::{protocol::wl_output, Connection, QueueHandle};

use crate::wayland::NiwoeShell;

impl OutputHandler for NiwoeShell {
    fn output_state(&mut self) -> &mut OutputState {
        &mut self.output_state
    }

    fn new_output(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        self.add_screen(&output);
        self.outputs_changed(qh);
    }

    fn update_output(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        _output: wl_output::WlOutput,
    ) {
        self.outputs_changed(qh);
    }

    fn output_destroyed(
        &mut self,
        _conn: &Connection,
        qh: &QueueHandle<Self>,
        output: wl_output::WlOutput,
    ) {
        self.remove_screen(&output);
        self.outputs_changed(qh);
    }
}

impl NiwoeShell {
    /// A monitor came, went or changed: refresh the display page if shown.
    fn outputs_changed(&mut self, qh: &QueueHandle<Self>) {
        self.arrange_sides();
        self.tend_band();
        self.fit_zoom(qh);
        if self.page.settings.is_open()
            && self.settings.category == crate::settings_view::SettingsCategory::Display
        {
            self.refresh_outputs();
            self.draw_settings(qh, crate::wayland::RepaintReason::Ipc);
        }
    }
}
