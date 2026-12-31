//! One screen per monitor: its bar and its wallpaper. Screens come and go
//! with the outputs, also while the shell runs. Everything else exists once
//! and is put on the monitor it is opened on ([`NiwoeShell::place_popup`]).

use smithay_client_toolkit::shell::WaylandSurface;
use tracing::{info, warn};
use wayland_client::{
    protocol::{wl_output::WlOutput, wl_surface::WlSurface},
    QueueHandle,
};

use super::glass::{GlassSurface, Input};
use super::layer_slot::LayerSlot;
use super::layers::{self, Popup};
use super::shell::PanelRenderSignature;
use super::zoomed_layer::ZoomedLayer;
use super::{ClickZone, NiwoeShell, RepaintReason};
use crate::surface_memory::{Reuse, SurfaceMemory};

/// Tries to build a screen's surfaces again after niri closed them while
/// the output stayed; after that the shell waits for a new output.
const MAX_ATTEMPTS: u8 = 3;

/// A monitor with what the shell always shows on it.
pub(crate) struct Screen {
    pub(crate) output: WlOutput,
    /// The connector, as niri names it ("DP-2").
    pub(crate) name: String,
    /// The bar; only its width is tracked.
    pub(crate) panel: LayerSlot<Option<smithay_client_toolkit::shm::slot::Buffer>>,
    pub(crate) glass: GlassSurface,
    /// Whether it shows the bar: only the main monitor does.
    pub(crate) with_bar: bool,
    /// The wallpaper. The size is the whole output.
    pub(crate) desktop: LayerSlot<SurfaceMemory>,
    /// Whether the background surface carries a wallpaper buffer.
    pub(crate) wallpaper_shown: bool,
    pub(crate) clicks: Vec<ClickZone>,
    /// The programs the bar last showed.
    pub(crate) tasks: Vec<crate::tasks::Task>,
    pub(crate) hover: Option<(niwoe_ui::WidgetPath, niwoe_ui::WidgetState)>,
    /// Where the pointer rests on the bar.
    pub(crate) pointer: Option<niwoe_ui::PointerPosition>,
    /// What the bar last showed as open, to redraw it when that changes.
    pub(crate) drawn_open: crate::panel_view::OpenButtons,
    pub(crate) last_signature: Option<PanelRenderSignature>,
    attempts: u8,
}

impl Screen {
    pub(crate) fn has_bar(&self, surface: &WlSurface) -> bool {
        self.panel.layer.wl_surface() == surface
    }

    pub(crate) fn has_desktop(&self, surface: &WlSurface) -> bool {
        self.desktop.layer.wl_surface() == surface
    }

    fn lost(&self) -> bool {
        !self.panel.alive || !self.desktop.alive
    }

    /// The bar was configured: this set of surfaces works.
    pub(crate) fn working(&mut self) {
        self.attempts = 0;
    }
}

/// Build a screen's surfaces again: they are gone, and the last tries did
/// not all end closed again.
fn should_rebuild(lost: bool, attempts: u8) -> bool {
    lost && attempts < MAX_ATTEMPTS
}

impl NiwoeShell {
    /// A monitor appeared: give it a bar and a wallpaper.
    pub(crate) fn add_screen(&mut self, output: &WlOutput) {
        if self.screens.iter().any(|s| s.output == *output) {
            return;
        }
        let name = self
            .output_state
            .info(output)
            .and_then(|info| info.name)
            .unwrap_or_default();
        info!(output = %name, "screen added");
        let screen = self.build_screen(output.clone(), name, 0);
        self.screens.push(screen);
        // The new surface needs a frame, also at a size already rendered.
        self.desktop.wallpaper.forget();
    }

    /// A monitor went: niri closed what was on it.
    pub(crate) fn remove_screen(&mut self, output: &WlOutput) {
        self.screens.retain(|s| s.output != *output);
        info!(left = self.screens.len(), "screen removed");
    }

    fn build_screen(&self, output: WlOutput, name: String, attempts: u8) -> Screen {
        let compositor = self.glass.compositor();
        let shell = &self.layer_shell;
        let panel = layers::create_panel(compositor, shell, &self.qh, &output);
        let desktop = layers::create_desktop(compositor, shell, &self.qh, &output);
        let glass = self
            .glass
            .surface(panel.wl_surface(), &self.qh, Input::GlassOnly);
        // Without its first commit niri never shows it.
        let with_bar = self.bar_belongs_on(&name);
        if with_bar {
            panel.commit();
        }
        desktop.commit();
        let scaled = |layer: ZoomedLayer| layers::scaled(layer, &self.scales, &self.qh);
        Screen {
            panel: LayerSlot::new(scaled(panel), None, (0, crate::bar_place::surface_height()))
                .on(&output),
            desktop: LayerSlot::new(
                scaled(desktop),
                SurfaceMemory::new(Reuse::FreshPool),
                (0, 0),
            )
            .on(&output),
            output,
            name,
            glass,
            with_bar,
            wallpaper_shown: false,
            clicks: Vec::new(),
            tasks: Vec::new(),
            hover: None,
            pointer: None,
            drawn_open: Default::default(),
            last_signature: None,
            attempts,
        }
    }

    /// Called after every dispatch: rebuild a screen whose surfaces niri
    /// closed although its output is still there.
    pub(crate) fn restore_screens(&mut self) {
        for index in 0..self.screens.len() {
            let screen = &self.screens[index];
            if !should_rebuild(screen.lost(), screen.attempts) {
                continue;
            }
            warn!(output = %screen.name, "rebuilding the surfaces of a screen");
            let (output, name) = (screen.output.clone(), screen.name.clone());
            let attempts = screen.attempts + 1;
            self.screens[index] = self.build_screen(output, name, attempts);
            self.desktop.wallpaper.forget();
        }
    }

    fn bar_belongs_on(&self, output: &str) -> bool {
        let sides = self.compositor.band.sides.as_ref();
        sides.is_none_or(|sides| sides.main.name == output)
    }

    /// Put the bar on the main monitor and take it off the others.
    pub(crate) fn place_bars(&mut self) {
        for index in 0..self.screens.len() {
            let screen = &self.screens[index];
            if screen.with_bar == self.bar_belongs_on(&screen.name) {
                continue;
            }
            let (output, name) = (screen.output.clone(), screen.name.clone());
            self.screens[index] = self.build_screen(output, name, 0);
            self.desktop.wallpaper.forget();
        }
        self.keep_hub_beside_bar();
    }

    pub(crate) fn screen_on(&self, output: Option<&WlOutput>) -> Option<&Screen> {
        output.and_then(|output| self.screens.iter().find(|s| s.output == *output))
    }

    /// The click targets of the bar drawn on `surface`; none for others.
    pub(crate) fn bar_clicks(&self, surface: &WlSurface) -> &[ClickZone] {
        self.screens
            .iter()
            .find(|s| s.has_bar(surface))
            .map_or(&[], |s| &s.clicks)
    }

    /// Draw every bar anew with the next [`Self::draw_panel`].
    pub(crate) fn invalidate_bars(&mut self) {
        for screen in &mut self.screens {
            screen.last_signature = None;
        }
    }

    /// Where a window of the shell opens now: beside the bar.
    pub(crate) fn popup_screen(&self) -> Option<&Screen> {
        let here = self.pointed_screen();
        here.filter(|screen| screen.with_bar)
            .or_else(|| self.screens.iter().find(|screen| screen.with_bar))
            .or(here)
    }

    /// The monitor the pointer just clicked, else the one niri has focused.
    pub(crate) fn pointed_screen(&self) -> Option<&Screen> {
        self.screen_on(self.seat.pointer_output.as_ref())
            .or_else(|| {
                let focused = self.compositor.focused_output.as_deref()?;
                self.screens.iter().find(|s| s.name == focused)
            })
            .or_else(|| self.screens.first())
    }

    /// Give a monitor the focus, with the workspace it shows. Not niri's
    /// `FocusMonitor`: that takes the pointer along. niri is asked anew: the
    /// model still lacks a switch from a moment ago, and would undo it.
    pub(super) fn focus_monitor(&self, output: &str) {
        // There the pointer stays where it is.
        if crate::session_env::on_niwoe() {
            let output = output.to_owned();
            self.niri_action(niwoe_niri::Action::FocusMonitor { output });
            return;
        }
        let path = niwoe_niri::socket_path();
        let all = path.and_then(|path| niwoe_niri::workspaces(&path));
        let all = all.unwrap_or_default();
        let shown = super::band::shown_on(&all, output);
        if let Some(shown) = shown.filter(|shown| !shown.is_focused) {
            self.niri_action(niwoe_niri::Action::FocusWorkspace {
                reference: niwoe_niri::WorkspaceReferenceArg::Id(shown.id),
                skip_animation: false,
            });
        }
    }

    /// Bring the keys to the monitor with the bar: what opens there gets
    /// them only while niri has the focus on it.
    pub(crate) fn focus_bar_monitor(&self) {
        if let Some(screen) = self.popup_screen() {
            self.focus_monitor(&screen.name);
        }
    }

    /// Put `popup` on the monitor it opens on. A layer surface stays on its
    /// output for life, so another monitor (or a surface niri closed) means
    /// a new one, not configured yet. True when it is new.
    pub(crate) fn place_popup(&mut self, popup: Popup) -> bool {
        let screen = match popup {
            Popup::DesktopMenu => self.pointed_screen(),
            _ => self.popup_screen(),
        };
        let target = screen.map(|s| s.output.clone());
        if popup == Popup::Launcher {
            self.focus_bar_monitor();
        }
        let (alive, output) = self.surfaces.place_of(popup);
        if alive && (target.is_none() || *output == target) {
            return false;
        }
        let layer = layers::create(
            popup,
            self.glass.compositor(),
            &self.layer_shell,
            &self.qh,
            target.as_ref(),
        );
        // The old blur object goes before the surface it belongs to.
        *self.glass_surfaces.of(popup) =
            self.glass
                .surface(layer.wl_surface(), &self.qh, popup.input());
        let layer = layers::scaled(layer, &self.scales, &self.qh);
        self.surfaces.adopt(popup, layer, target);
        true
    }

    /// The output one of the shell's surfaces is on, as far as known.
    pub(crate) fn output_of(&self, surface: &WlSurface) -> Option<WlOutput> {
        self.screens
            .iter()
            .find(|s| s.has_bar(surface) || s.has_desktop(surface))
            .map(|s| s.output.clone())
            .or_else(|| self.surfaces.output_of(surface))
    }

    /// A press on a bar: niri focuses that monitor. Do the same at once, so
    /// what the click opens shows that monitor's workspaces, and close what
    /// is open on another one.
    pub(crate) fn enter_clicked_screen(&mut self, qh: &QueueHandle<Self>) {
        let Some(output) = self.seat.pointer_output.clone() else {
            return;
        };
        let elsewhere = |slot: Option<&WlOutput>| slot.is_some_and(|o| *o != output);
        let s = &self.surfaces;
        let (hub, calendar, workspace, shared) = (
            elsewhere(s.launcher.output.as_ref()),
            elsewhere(s.calendar.output.as_ref()),
            elsewhere(s.workspace.output.as_ref()),
            elsewhere(s.network.output.as_ref()),
        );
        let reason = super::CommitReason::Input;
        if calendar {
            self.close_calendar_popup(reason);
        }
        if workspace {
            self.close_workspace_popup(reason);
        }
        if shared && !self.shared_popup.is_osd() {
            self.close_shared_popup(reason);
        }
        if hub {
            self.close_launcher_after_launch(qh, RepaintReason::Pointer);
        }
        let Some(name) = self.screen_on(Some(&output)).map(|s| s.name.clone()) else {
            return;
        };
        if self.compositor.focused_output.as_ref() != Some(&name)
            && self.compositor.views.iter().any(|v| v.output == name)
        {
            self.compositor.focused_output = Some(name);
            self.compositor.switched_by_click = true;
            self.show_focused_view();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn repeated_failures_stop_until_an_output_appears() {
        assert!(!should_rebuild(false, 0));
        assert!(should_rebuild(true, 0));
        assert!(should_rebuild(true, MAX_ATTEMPTS - 1));
        assert!(!should_rebuild(true, MAX_ATTEMPTS));
    }
}
