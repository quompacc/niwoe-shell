impl NiwoeShell {
    /// The side panel or, with `session`, the session menu. They share one
    /// surface: with one open, the other's button shows the other.
    pub(crate) fn toggle_status_menu(&mut self, qh: &QueueHandle<Self>, session: bool) {
        if self.bar.session_menu != session {
            self.close_network_popup(CommitReason::Input);
            self.power.armed = None;
            self.bar.session_menu = session;
        }
        self.toggle_network_popup(CommitReason::Input);
        if self.side_panel_open() {
            self.side_panel_opened(qh);
        }
        if self.shared_popup.is_network() {
            self.draw_network_popup(qh, RepaintReason::Pointer);
        }
        self.draw_panel(qh, RepaintReason::Pointer);
    }

    /// Which buttons of a screen's bar have their window open, on that
    /// screen.
    pub(crate) fn open_buttons(
        &self,
        screen: &crate::wayland::screens::Screen,
    ) -> crate::panel_view::OpenButtons {
        let s = &self.surfaces;
        let here = |output: &Option<wayland_client::protocol::wl_output::WlOutput>| {
            output
                .as_ref()
                .is_none_or(|output| *output == screen.output)
        };
        let hub = self.hub_visible() && !self.hub.central && here(&s.launcher.output);
        let shared = here(&s.network.output);
        let menu = shared && self.shared_popup.is_network();
        crate::panel_view::OpenButtons {
            hub,
            clock: self.calendar.open && here(&s.calendar.output),
            status: (menu && !self.bar.session_menu)
                || (shared && self.shared_popup.is_audio()),
            session: menu && self.bar.session_menu,
            recording: self.capture.recording_seconds(),
        }
    }

    /// Redraw the bar when a button's window opened or closed since it was
    /// last drawn, whatever opened or closed it.
    pub(crate) fn sync_panel_open_state(&mut self, qh: &QueueHandle<Self>) {
        if self
            .screens
            .iter()
            .any(|screen| self.open_buttons(screen) != screen.drawn_open)
        {
            self.draw_panel(qh, RepaintReason::Pointer);
        }
    }

    pub(crate) fn handle_panel_click(&mut self, qh: &QueueHandle<Self>, action: ClickAction) {
        self.close_popups_left_by(&action);
        match action {
            ClickAction::WorkspacePage(_) => {}
            ClickAction::SwitchWorkspace(workspace) => {
                self.set_active_workspace(workspace, "panel click");
                self.draw_panel(qh, RepaintReason::Pointer);
            }
            ClickAction::Task(index) => self.click_task(qh, index),
            ClickAction::LaunchPinnedApp(idx) => self.launch_or_focus_pinned_app(qh, idx),
            ClickAction::ToggleLauncher => self.toggle_launcher_from_panel(qh),
            ClickAction::ToggleWorkspacePopup => {
                self.toggle_workspace_popup(CommitReason::Input);
                let open = self.workspace_popup.open;
                self.draw_panel_and_popup(qh, open, Self::draw_workspace_popup);
            }
            ClickAction::ToggleNetworkPopup => self.toggle_status_menu(qh, false),
            ClickAction::ToggleSessionMenu => self.toggle_status_menu(qh, true),
            ClickAction::ToggleAudioPopup => {
                self.toggle_audio_popup(CommitReason::Input);
                let open = self.shared_popup.is_audio();
                self.draw_panel_and_popup(qh, open, Self::draw_audio_popup);
            }
            ClickAction::CyclePowerProfile => self.cycle_power_profile(qh),
            ClickAction::OpenSoundSettings => {
                self.open_sound_settings_from_tray(CommitReason::Input);
                self.draw_panel_and_launcher(qh);
            }
            ClickAction::CloseStatusNotifierMenu => {
                self.close_status_notifier_menu(CommitReason::Input);
            }
            ClickAction::ActivateStatusNotifierItem(idx) => self.activate_tray_item(idx),
            ClickAction::Clock => {
                self.toggle_calendar_popup(CommitReason::Input);
                let open = self.calendar.open;
                self.draw_panel_and_popup(qh, open, Self::draw_calendar_popup);
            }
            ClickAction::OpenUpdates => {
                // The taskbar stays clickable beside the open window.
                if self.launcher.state.open && self.on_updates_page() {
                    self.close_launcher_after_launch(qh, RepaintReason::Pointer);
                } else {
                    self.open_store(qh, crate::store::Section::Updates);
                }
            }
            ClickAction::TakeScreenshot => {
                // Opens the tool, or ends a running recording.
                if let Err(error) = self.screenshot(niwoe_ctl::screenshot::Start::Area) {
                    self.shell_notice(qh, (t!("Screenshot not possible"), &error));
                }
            }
            ClickAction::ToggleSettings => {
                self.open_settings_category(qh, self.settings.category);
            }
        }
    }

    fn on_updates_page(&self) -> bool {
        self.store.open && self.store.section == crate::store::Section::Updates
    }

    /// The bar's button at `(x, y)`, in output coordinates.
    fn bar_action_at(&self, x: f64, y: f64) -> Option<ClickAction> {
        let y = y - f64::from(crate::bar_place::surface_top(self.surfaces.launcher.height as i32));
        self.screen_on(self.surfaces.launcher.output.as_ref())
            .or_else(|| self.screens.first())?
            .clicks
            .iter()
            .find(|zone| zone.rect.contains(x, y))
            .map(|zone| zone.action.clone())
    }

    /// The full-screen Hub lies above the bar, so a press on a bar button
    /// while the Hub is open reaches the Hub, outside its card. That press
    /// closes the Hub and then does what the button does, unless the button
    /// itself opens the Hub (then closing is all). `(x, y)` in output
    /// coordinates.
    pub(crate) fn bar_action_below_hub(&self, x: f64, y: f64) -> Option<ClickAction> {
        self.bar_action_at(x, y)
            .filter(|action| !opens_the_hub(action))
            // On the updates' page its symbol only closes, like the others.
            .filter(|action| {
                !matches!(action, ClickAction::OpenUpdates) || !self.on_updates_page()
            })
    }

    /// A press that still goes to the closed Hub: niri tells the bar that
    /// the pointer is on it only when the pointer moves again.
    pub(crate) fn press_after_hub(&mut self, qh: &QueueHandle<Self>, (x, y): (f64, f64)) {
        if let Some(action) = self.bar_action_at(x, y) {
            self.handle_panel_click(qh, action);
        }
    }

    /// A click on the bar closes every bar popup except the one it toggles.
    fn close_popups_left_by(&mut self, action: &ClickAction) {
        if self.calendar.open && !click_keeps(action, BarPopup::Calendar) {
            self.close_calendar_popup(CommitReason::Input);
        }
        if self.workspace_popup.open && !click_keeps(action, BarPopup::Workspaces) {
            self.close_workspace_popup(CommitReason::Input);
        }
        if self.shared_popup.is_network() && !click_keeps(action, BarPopup::StatusMenu) {
            self.close_network_popup(CommitReason::Input);
        }
        if self.shared_popup.is_audio() && !click_keeps(action, BarPopup::Audio) {
            self.close_audio_popup(CommitReason::Input);
        }
    }

    /// Switch niri to `workspace` and mark the bar's indicator for a redraw
    /// when that changes the active one; `source` names the click in the log.
    fn set_active_workspace(&mut self, workspace: u8, source: &str) {
        if self.compositor.active_workspace != workspace {
            debug!(
                "active workspace changed: old={} new={} ({})",
                self.compositor.active_workspace, workspace, source
            );
            self.compositor.workspace_indicator_dirty = true;
        }
        self.compositor.active_workspace = workspace;
        self.niri_focus_workspace(workspace);
    }

    /// A pinned app brings back its minimized window on this workspace, or
    /// starts anew.
    fn launch_or_focus_pinned_app(&mut self, qh: &QueueHandle<Self>, idx: usize) {
        let Some(app) = self.bar.pinned_apps.get(idx).cloned() else {
            return;
        };
        let ws = self.panel_active_workspace();
        if let Some(id) = first_minimized_pinned_app_window_id(&app, &self.compositor.windows, ws) {
            self.niri_focus_window(&id);
            return;
        }
        self.start_pinned(qh, &app);
    }

    /// Start a pinned program, or say that it is missing.
    pub(crate) fn start_pinned(&mut self, qh: &QueueHandle<Self>, app: &crate::panel::PinnedApp) {
        if !crate::spawn::is_executable_available(&app.program) {
            let notice = if app.program == crate::launcher::TERMINAL {
                crate::launcher::terminal_missing()
            } else {
                (
                    t!("App missing"),
                    t!("The pinned app is not installed."),
                )
            };
            self.shell_notice(qh, notice);
            return;
        }
        self.make_way_for(&app.program, &app.args, app.terminal);
        if let Some(cmd) = crate::launcher::app_command(&app.program, &app.args, app.terminal) {
            crate::spawn::detached_logged(cmd, &app.program);
        }
    }

    fn toggle_launcher_from_panel(&mut self, qh: &QueueHandle<Self>) {
        tracing::info!("panel click: ToggleLauncher (registered)");
        self.toggle_launcher();
        self.draw_panel(qh, RepaintReason::Pointer);
        if self.launcher.state.open {
            self.draw_launcher(qh, RepaintReason::Pointer);
        } else {
            self.unmap_launcher(CommitReason::Input);
        }
    }

    /// After a bar button toggled its popup: the bar shows the button's new
    /// state, and the popup is drawn if it is now open.
    fn draw_panel_and_popup(
        &mut self,
        qh: &QueueHandle<Self>,
        popup_open: bool,
        draw_popup: fn(&mut Self, &QueueHandle<Self>, RepaintReason),
    ) {
        self.draw_panel(qh, RepaintReason::Pointer);
        if popup_open {
            draw_popup(self, qh, RepaintReason::Pointer);
        }
    }

    fn draw_panel_and_launcher(&mut self, qh: &QueueHandle<Self>) {
        self.draw_panel(qh, RepaintReason::Pointer);
        self.draw_launcher(qh, RepaintReason::Pointer);
    }

    /// Step to the next power profile; the OSD shows the one in effect.
    fn cycle_power_profile(&mut self, qh: &QueueHandle<Self>) {
        use crate::power_profile::{self, PowerProfile};
        let current = power_profile::current().unwrap_or(PowerProfile::Standard);
        let next = current.next();
        let applied = if power_profile::set(next) {
            next
        } else {
            current
        };
        self.power.profile = Some(applied);
        self.show_power_profile_osd(qh, applied.label().to_string());
    }

    fn activate_tray_item(&mut self, idx: usize) {
        let Some(item) = self.tray.items.get(idx) else {
            return;
        };
        let point = self.tray_activation_point();
        tracing::info!(
            idx,
            service = %item.service,
            x = point.x,
            y = point.y,
            "status-notifier: panel item clicked"
        );
        status_notifier::activate_item(item.clone(), point, self.tray.tx.clone());
    }

    pub(crate) fn handle_workspace_click(&mut self, qh: &QueueHandle<Self>, action: ClickAction) {
        if let ClickAction::WorkspacePage(step) = action {
            self.workspace_popup
                .state
                .select_relative(step as isize * crate::workspaces::page_size() as isize);
            self.workspace_popup.hover_idx = None;
            self.draw_workspace_popup(qh, RepaintReason::Pointer);
            return;
        }
        if let ClickAction::SwitchWorkspace(workspace) = action {
            self.set_active_workspace(workspace, "workspace popup click");
            self.close_workspace_popup(CommitReason::Input);
            self.draw_panel(qh, RepaintReason::Pointer);
        }
    }

    pub(crate) fn handle_status_notifier_secondary_activate(&mut self, idx: usize) {
        if let Some(item) = self.tray.items.get(idx) {
            let point = self.tray_activation_point();
            tracing::info!(
                idx,
                service = %item.service,
                x = point.x,
                y = point.y,
                "status-notifier: panel item secondary-clicked"
            );
            status_notifier::secondary_activate_item(item.clone(), point);
        }
    }

    pub(crate) fn handle_status_notifier_context_menu(&mut self, idx: usize) {
        if let Some(item) = self.tray.items.get(idx) {
            let point = self.tray_activation_point();
            tracing::info!(
                idx,
                service = %item.service,
                x = point.x,
                y = point.y,
                "status-notifier: panel item context-menu requested"
            );
            status_notifier::context_menu_item(item.clone(), point, self.tray.tx.clone());
        }
    }

    /// Where the pointer is on its monitor, for a program that places its
    /// own menu.
    fn tray_activation_point(&self) -> status_notifier::ActivationPoint {
        let height = self.popup_screen().map_or(0, |s| s.desktop.height as i32);
        panel_global_activation_point(self.seat.pointer_position, height)
    }

    pub(crate) fn handle_launcher_click(&mut self, qh: &QueueHandle<Self>, action: ClickAction) {
        match action {
            ClickAction::WorkspacePage(_) => {}
            ClickAction::LaunchPinnedApp(_) => {}
            ClickAction::Task(_) => {}
            ClickAction::SwitchWorkspace(_) => {}
            ClickAction::ToggleLauncher => {}
            ClickAction::ToggleWorkspacePopup => {}
            ClickAction::ToggleNetworkPopup => {}
            ClickAction::ToggleSessionMenu => {}
            ClickAction::ToggleAudioPopup => {}
            ClickAction::OpenSoundSettings => {}
            ClickAction::ActivateStatusNotifierItem(_) => {}
            ClickAction::CloseStatusNotifierMenu => {}
            ClickAction::Clock => {}
            ClickAction::TakeScreenshot => {}
            ClickAction::OpenUpdates => {}
            ClickAction::CyclePowerProfile => {}
            ClickAction::ToggleSettings => {
                self.open_settings_category(qh, self.settings.category);
            }
        }
    }

    pub(crate) fn update_occupied_workspaces(&mut self) {
        let next = compute_occupied_workspaces(&self.compositor.workspace_window_counts);
        if next != self.compositor.occupied_workspaces {
            self.compositor.occupied_workspaces = next;
            self.compositor.workspace_indicator_dirty = true;
            if self.workspace_popup.open {
                self.workspace_popup.dirty = true;
            }
            debug!(
                "occupied workspaces recalculated from snapshot: {:?}",
                self.compositor.occupied_workspaces
            );
        }
    }

    fn maybe_log_repaint_stats(&mut self, now: Instant) {
        if !self.stats.repaint_enabled {
            return;
        }
        if now.duration_since(self.stats.last_repaint_log) < Duration::from_secs(1) {
            return;
        }
        self.stats.last_repaint_log = now;
        if !self.stats.repaint.has_activity() {
            return;
        }
        info!(
            "shell repaint summary: panel_draws={} launcher_draws={} panel(ipc={} clock={} layer={} pointer={} keyboard={} frame={} other={}) launcher(ipc={} layer={} pointer={} keyboard={} toggle={} frame={} other={})",
            self.stats.repaint.panel_draws,
            self.stats.repaint.launcher_draws,
            self.stats.repaint.panel_ipc,
            self.stats.repaint.panel_clock,
            self.stats.repaint.panel_layer_configure,
            self.stats.repaint.panel_pointer,
            self.stats.repaint.panel_keyboard,
            self.stats.repaint.panel_compositor_frame,
            self.stats.repaint.panel_other,
            self.stats.repaint.launcher_ipc,
            self.stats.repaint.launcher_layer_configure,
            self.stats.repaint.launcher_pointer,
            self.stats.repaint.launcher_keyboard,
            self.stats.repaint.launcher_toggle,
            self.stats.repaint.launcher_compositor_frame,
            self.stats.repaint.launcher_other
        );
        self.stats.repaint.reset();
    }

    fn maybe_log_commit_stats(&mut self, now: Instant) {
        if !self.stats.commit_enabled {
            return;
        }
        if now.duration_since(self.stats.last_commit_log) < Duration::from_secs(1) {
            return;
        }
        self.stats.last_commit_log = now;
        if !self.stats.commit.has_activity() {
            return;
        }
        info!(
            "shell commit summary: total={} panel(configure_ack={} draw_panel={} draw_launcher={} event_loop_tick={} input={} other={}) launcher(configure_ack={} draw_panel={} draw_launcher={} event_loop_tick={} input={} other={})",
            self.stats.commit.total(),
            self.stats.commit.panel.configure_ack,
            self.stats.commit.panel.draw_panel,
            self.stats.commit.panel.draw_launcher,
            self.stats.commit.panel.event_loop_tick,
            self.stats.commit.panel.input,
            self.stats.commit.panel.unknown_other,
            self.stats.commit.launcher.configure_ack,
            self.stats.commit.launcher.draw_panel,
            self.stats.commit.launcher.draw_launcher,
            self.stats.commit.launcher.event_loop_tick,
            self.stats.commit.launcher.input,
            self.stats.commit.launcher.unknown_other
        );
        self.stats.commit.reset();
    }

    fn maybe_log_render_stats(&mut self, now: Instant) {
        if !self.stats.render_enabled {
            return;
        }
        if now.duration_since(self.stats.last_render_log) < Duration::from_secs(1) {
            return;
        }
        self.stats.last_render_log = now;
        if !self.stats.render.has_activity() {
            return;
        }
        info!(
            "shell render summary: panel(renders={} skips={} commits={}) launcher(renders={} skips={} commits={})",
            self.stats.render.panel.renders,
            self.stats.render.panel.skips,
            self.stats.render.panel.commits,
            self.stats.render.launcher.renders,
            self.stats.render.launcher.skips,
            self.stats.render.launcher.commits
        );
        self.stats.render.reset();
    }
}

/// The bar popups a click can leave open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum BarPopup {
    Calendar,
    Workspaces,
    /// Side panel and session menu share one surface.
    StatusMenu,
    Audio,
}

/// Whether a click on the bar leaves `popup` open: only the click that
/// toggles it does.
fn click_keeps(action: &ClickAction, popup: BarPopup) -> bool {
    match popup {
        BarPopup::Calendar => matches!(action, ClickAction::Clock),
        BarPopup::Workspaces => matches!(action, ClickAction::ToggleWorkspacePopup),
        BarPopup::StatusMenu => matches!(
            action,
            ClickAction::ToggleNetworkPopup | ClickAction::ToggleSessionMenu
        ),
        BarPopup::Audio => matches!(action, ClickAction::ToggleAudioPopup),
    }
}

/// Bar buttons that open the Hub: pressed while it is open, they close it.
fn opens_the_hub(action: &ClickAction) -> bool {
    matches!(
        action,
        ClickAction::ToggleLauncher | ClickAction::ToggleSettings
    )
}

/// Bar buttons that work beside the open Hub.
pub(crate) fn keeps_the_hub(action: &ClickAction) -> bool {
    matches!(
        action,
        ClickAction::ToggleNetworkPopup | ClickAction::TakeScreenshot
    )
}

pub(crate) fn load_hidden_apps() -> std::collections::HashSet<String> {
    let path = hidden_apps_path();
    match std::fs::read_to_string(&path) {
        Ok(content) => content
            .lines()
            .filter(|l| !l.trim().is_empty())
            .map(|l| l.trim().to_string())
            .collect(),
        Err(_) => std::collections::HashSet::new(),
    }
}
