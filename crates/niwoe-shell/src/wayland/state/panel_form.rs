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
            modules: self.settings.panel_settings.effective(),
            unread: self.notifications.center.unread(),
            dnd: self.notifications.center.dnd(),
            restart_pending: false,
            open: self.open_buttons(screen),
            tasks: &screen.tasks,
        }
    }
    pub(crate) fn panel_form_preview(
        &mut self,
        width: u32,
    ) -> Option<std::sync::Arc<tiny_skia::Pixmap>> {
        use crate::wayland::panel_preview::{PanelPreviewCache, PreviewKey};
        let width = PanelPreviewCache::fitted_width(width);
        let height = crate::bar_place::surface_height();
        let key = PreviewKey {
            width,
            scale: niwoe_ui::scale::current(),
            active_workspace: self.panel_active_workspace(),
            workspaces: self.workspace_popup.state.entries.clone(),
            window_counts: self.compositor.workspace_window_counts,
            clock: self.bar.last_clock.clone(),
            network_icon: self.network.controller.state().icon_name(),
            audio_icon: self.audio.snapshot.icon_name(),
            audio_label: self.audio.snapshot.panel_label(),
            notifier_items: self
                .tray
                .items
                .iter()
                .map(|item| {
                    (
                        item.key(),
                        item.title.clone(),
                        item.icon_name.clone(),
                        item.menu_path.clone(),
                    )
                })
                .collect(),
            battery: self.power.battery.clone(),
            modules: self.settings.panel_settings.effective().to_vec(),
            theme: self.theme_render_signature(),
            layout: crate::bar_place::layout(),
            tasks: self
                .popup_screen()
                .map(|screen| screen.tasks.clone())
                .unwrap_or_default(),
            icon_loader: self.icon_cache.loader_config(),
            icon_generation: self.icon_cache.generation(),
        };
        if let Some(image) = self.panel_preview.get(&key) {
            return Some(image);
        }
        let size = tiny_skia::IntSize::from_wh(
            niwoe_ui::scale::len(width),
            niwoe_ui::scale::len(height),
        )?;
        let mut pixels = vec![0; niwoe_ui::scale::canvas_bytes(width, height)];
        let screen = self
            .screen_on(self.surfaces.launcher.output.as_ref())
            .or_else(|| self.popup_screen())?;
        let window_entries = self.panel_window_entries(self.compositor.view(&screen.name));
        let input = crate::panel_view::PanelInputs {
            width,
            open: Default::default(),
            ..self.panel_inputs(
                screen,
                &window_entries,
                Self::panel_screenshot_icon(&self.icon_cache),
            )
        };
        crate::panel_view::draw_panel_ui(
            &mut pixels,
            height,
            input,
            &self.theme,
            &|_| niwoe_ui::WidgetState::Idle,
            &mut Vec::new(),
        );
        for pixel in pixels.as_chunks_mut::<4>().0 {
            pixel.swap(0, 2);
        }
        let image = tiny_skia::Pixmap::from_vec(pixels, size)?;
        Some(self.panel_preview.insert(key, image))
    }
    /// Show the Leiste page. A draft kept while visiting a settings page
    /// survives; a fresh open starts from the saved modules.
    pub(crate) fn open_panel_form(&mut self, qh: &QueueHandle<Self>) {
        if !self.control_center_visible() {
            self.show_control_center_layer(qh);
        }
        self.launcher.settings_open = false;
        self.store.open = false;
        self.launcher.hub_search_active = false;
        self.launcher.search_query.clear();
        self.launcher.hub_hovered = None;
        let state = &mut self.settings.panel_settings;
        if !state.open {
            state.load_from(&niwoe_config::panel_preferences::PanelPreferences::default_path());
            state.open = true;
            state.draft = state.saved.clone();
            state.draft_revision = state.revision;
            state.focus = 0;
            if state.ready {
                state.message.clear();
            }
        }
        self.launcher.dirty = true;
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
    pub(crate) fn panel_form_action(&mut self, qh: &QueueHandle<Self>, index: usize) {
        let state = &mut self.settings.panel_settings;
        if !crate::control_center::panel_page::enabled(state, index) {
            return;
        }
        state.focus = index;
        match index {
            0..=11 => crate::control_center::panel_modules::change_module(&mut state.draft, index),
            12 => {
                state.save_to(&niwoe_config::panel_preferences::PanelPreferences::default_path());
            }
            13 => {
                state.draft = state.saved.clone();
                self.panel_preview.clear();
                self.return_to_hub(qh);
                return;
            }
            _ => {}
        }
        self.invalidate_bars();
        self.draw_panel(qh, RepaintReason::Pointer);
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
    pub(crate) fn panel_form_key(
        &mut self,
        qh: &QueueHandle<Self>,
        key: smithay_client_toolkit::seat::keyboard::Keysym,
    ) -> bool {
        use smithay_client_toolkit::seat::keyboard::Keysym;
        if key == Keysym::F7 {
            self.open_panel_form(qh);
            return true;
        }
        if !self.settings.panel_settings.open {
            return false;
        }
        let state = &mut self.settings.panel_settings;
        match key {
            Keysym::Escape => self.panel_form_action(qh, 13),
            Keysym::Tab | Keysym::ISO_Left_Tab => {
                let order = crate::control_center::panel_page::focus_order(state);
                if let Some(position) = order.iter().position(|index| *index == state.focus) {
                    let next = if key == Keysym::Tab {
                        position + 1
                    } else {
                        position + order.len() - 1
                    };
                    state.focus = order[next % order.len()];
                } else if let Some(first) = order.first() {
                    state.focus = *first;
                }
                self.draw_launcher(qh, RepaintReason::Keyboard);
            }
            Keysym::Return | Keysym::KP_Enter | Keysym::space => {
                let focus = state.focus;
                self.panel_form_action(qh, focus);
            }
            _ => {}
        }
        true
    }
}
