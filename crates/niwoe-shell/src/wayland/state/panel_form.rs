impl NiwoeShell {
    pub(crate) fn panel_screenshot_icon(
        icons: &crate::icons::IconCache,
    ) -> Option<tiny_skia::Pixmap> {
        crate::output_scale::icon(
            icons,
            "camera-photo-symbolic",
            niwoe_tokens::Panel::DEFAULT.status_icon_size as u32,
        )
    }
    /// What the panel shows, for a draw or a hit test.
    pub(crate) fn panel_inputs<'a>(
        &'a self,
        screen: &'a crate::wayland::screens::Screen,
        window_entries: &'a [crate::panel::PanelWindowEntry],
        screenshot_icon: Option<tiny_skia::Pixmap>,
    ) -> crate::panel_view::PanelInputs<'a> {
        let view = self.compositor.view(&screen.name);
        crate::panel_view::PanelInputs {
            width: screen.panel.width,
            window_entries,
            network_state: self.network.controller.state(),
            audio_snapshot: &self.audio.snapshot,
            status_notifier_items: &self.tray.items,
            battery: &self.power.battery,
            active_workspace: view.active,
            workspaces: &view.entries,
            window_counts: &view.counts,
            clock: &self.bar.last_clock,
            icon_cache: &self.icon_cache,
            screenshot_icon,
            modules: &self.settings.panel_settings.modules,
            unread: self.notifications.center.unread(),
            dnd: self.notifications.center.dnd(),
            restart_pending: false,
            open: self.open_buttons(screen),
            tasks: &screen.tasks,
        }
    }
}
