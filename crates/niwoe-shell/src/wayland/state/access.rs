//! High contrast and larger text: the choices of the page "Accessibility".

use wayland_client::QueueHandle;

use crate::access_settings::AccessAction;
use crate::ui_zoom::{self, Zoom};
use crate::wayland::zoomed_layer::ZoomedLayer;
use crate::wayland::{NiwoeShell, RepaintReason};

impl NiwoeShell {
    pub(crate) fn apply_access(&mut self, qh: &QueueHandle<Self>, action: AccessAction) {
        match action {
            AccessAction::TextSize(percent) => self.set_text_size(qh, percent),
            AccessAction::HighContrast(on) => self.set_high_contrast(qh, on),
            AccessAction::Magnify => {
                // A process of its own (`niwoe-screenshot`), as from the
                // shortcut. The page stays open: it is there to be seen.
                let mut command = std::process::Command::new("niwoe-screenshot");
                command.arg("--magnify").stdout(std::process::Stdio::null());
                if !self.capture.run_checked(command, |_, _| {}) {
                    tracing::warn!("the magnifier did not start");
                }
            }
        }
    }

    fn set_high_contrast(&mut self, qh: &QueueHandle<Self>, on: bool) {
        if self.appearance.access.high_contrast != on {
            self.appearance.access.high_contrast = on;
            niwoe_config::NiwoeConfig::save_high_contrast(on);
            self.apply_theme(qh, self.appearance.theme_name.clone());
        }
    }

    /// Text at `percent`: the shell and, through the exported settings, the
    /// programs.
    fn set_text_size(&mut self, qh: &QueueHandle<Self>, percent: u32) {
        let percent = niwoe_config::Access::known_text_size(percent);
        if self.appearance.access.text_percent != percent {
            self.appearance.access.text_percent = percent;
            niwoe_config::NiwoeConfig::save_text_size(percent);
            self.theme.fonts.text_percent = percent;
            crate::theme_export::export_theme(&self.theme, self.look(), self.cursor());
            self.export_terminal();
            self.fit_zoom(qh);
        }
        self.draw_settings(qh, RepaintReason::Pointer);
    }

    /// The factor for the user's text size on the monitors there are.
    fn wanted_zoom(&self) -> Zoom {
        let scalable = self.screens.iter().all(|s| s.panel.scale.free_size());
        if !scalable {
            return Zoom::NONE;
        }
        let sizes: Vec<(i32, i32)> = self
            .output_state
            .outputs()
            .filter_map(|output| self.output_state.info(&output)?.logical_size)
            .collect();
        ui_zoom::wanted(self.appearance.access.text_percent, &sizes)
    }

    /// Show the shell at the size that fits now; after a change of the text
    /// size or of the monitors.
    pub(crate) fn fit_zoom(&mut self, qh: &QueueHandle<Self>) {
        let zoom = self.wanted_zoom();
        if !ui_zoom::set(zoom) {
            return;
        }
        tracing::info!("the shell shows itself at {} %", zoom.percent());
        for screen in &mut self.screens {
            super::super::layers::place_panel(&screen.panel.layer);
            screen.glass.forget();
            screen.last_signature = None;
            screen.hover = None;
        }
        self.glass_surfaces.forget();
        crate::wayland::render::configure_notification_layer(&self.surfaces.notification.layer);
        let surfaces: Vec<_> = self
            .zoomed_layers()
            .filter_map(ZoomedLayer::last_configure)
            .collect();
        for (layer, size) in &surfaces {
            use smithay_client_toolkit::shell::WaylandSurface;
            self.load_icons_for_scale(layer.wl_surface());
            self.configure_layer(qh, layer, *size);
        }
        for area in crate::control_center::Area::ALL {
            self.rescale_page(qh, area);
        }
    }

    /// Every layer surface of the shell.
    pub(crate) fn zoomed_layers(&self) -> impl Iterator<Item = &ZoomedLayer> {
        self.screens
            .iter()
            .flat_map(|s| [&s.desktop.layer, &s.panel.layer])
            .chain(self.surfaces.layers())
    }
}
