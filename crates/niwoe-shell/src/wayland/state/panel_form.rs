impl NiwoeShell {
    pub(crate) fn panel_screenshot_icon(
        icons: &crate::icons::IconCache,
    ) -> Option<tiny_skia::Pixmap> {
        icons
            .lookup(
                "camera-photo-symbolic",
                niwoe_tokens::Panel::DEFAULT.status_icon_size as u32,
            )
            .and_then(crate::icons::icon_image_to_pixmap)
    }
    pub(crate) fn panel_form_preview(
        &mut self,
        width: u32,
    ) -> Option<std::sync::Arc<tiny_skia::Pixmap>> {
        use crate::wayland::panel_preview::{PanelPreviewCache, PreviewKey};
        let width = PanelPreviewCache::fitted_width(width);
        let height = crate::PANEL_SURFACE_HEIGHT;
        let key = PreviewKey {
            width,
            active_workspace: self.panel_active_workspace(),
            rooms: self
                .workspace_state
                .rooms
                .snapshot
                .rooms
                .iter()
                .map(|room| (room.id, room.workspace, room.name.clone()))
                .collect(),
            occupied: self.occupied_workspaces,
            clock: self.last_clock.clone(),
            network_icon: self.network_controller.state().icon_name(),
            audio_icon: self.audio_snapshot.icon_name(),
            audio_label: self.audio_snapshot.panel_label(),
            notifier_items: self
                .status_notifier_items
                .iter()
                .map(|item| {
                    (
                        item.service.clone(),
                        item.title.clone(),
                        item.icon_name.clone(),
                        item.menu_path.clone(),
                    )
                })
                .collect(),
            battery: self.battery_snapshot.clone(),
            modules: self.panel_settings.effective().to_vec(),
            theme: self.theme_render_signature(),
            icon_loader: self.icon_cache.loader_config(),
            icon_generation: self.icon_cache.generation(),
        };
        if let Some(image) = self.panel_preview.get(&key) {
            return Some(image);
        }
        let size = tiny_skia::IntSize::from_wh(width, height)?;
        let mut pixels = vec![0; width as usize * height as usize * 4];
        crate::panel_view::draw_panel_ui(
            &mut pixels,
            width,
            height,
            &self.pinned_apps,
            &self.panel_window_entries(self.panel_active_workspace()),
            self.network_controller.state(),
            &self.audio_snapshot,
            &self.status_notifier_items,
            false,
            false,
            &self.battery_snapshot,
            self.power_profile,
            self.panel_active_workspace(),
            self.workspace_state.rooms.snapshot.rooms.len() as u8,
            &self.workspace_state.rooms.snapshot.rooms,
            &self.occupied_workspaces,
            &self.last_clock,
            &self.icon_cache,
            Self::panel_screenshot_icon(&self.icon_cache),
            self.panel_settings.effective(),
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
        self.room_management_open = false;
        self.room_configuration_id = None;
        self.workspace_state.rooms.edit = None;
        self.launcher_settings_open = false;
        self.settings_return_to_room_management = false;
        self.hub_search_active = false;
        self.search_query.clear();
        self.hovered_bento_idx = None;
        self.room_keyboard_focus = None;
        let state = &mut self.panel_settings;
        if !state.open {
            state.open = true;
            state.draft = state.saved.clone();
            state.draft_revision = state.revision;
            state.focus = 0;
            state.message.clear();
            self.ipc.send(&niwoe_ipc::ShellCommand::PanelPreferences {
                request_id: "panel-read".into(),
                action: niwoe_ipc::PanelAction::Get,
            });
        }
        self.launcher_dirty = true;
        self.draw_launcher(qh, RepaintReason::Pointer);
    }
    pub(crate) fn panel_form_action(&mut self, qh: &QueueHandle<Self>, index: usize) {
        let state = &mut self.panel_settings;
        if !crate::control_center::panel_page::enabled(state, index) {
            return;
        }
        state.focus = index;
        match index {
            0..=11 => crate::control_center::panel_modules::change_module(&mut state.draft, index),
            12 => {
                let id = format!(
                    "panel-{}-{}",
                    std::process::id(),
                    std::time::SystemTime::now()
                        .duration_since(std::time::UNIX_EPOCH)
                        .unwrap_or_default()
                        .as_nanos()
                );
                if self.ipc.send(&niwoe_ipc::ShellCommand::PanelPreferences {
                    request_id: id.clone(),
                    action: niwoe_ipc::PanelAction::Save {
                        expected_revision: state.draft_revision,
                        modules: state.draft.clone(),
                    },
                }) {
                    state.pending = Some((id, std::time::Instant::now()));
                    state.message = "Wird gespeichert …".into();
                } else {
                    state.message = "Keine Verbindung; nicht gespeichert.".into();
                }
            }
            13 => {
                state.draft = state.saved.clone();
                self.panel_preview.clear();
                self.return_to_hub(qh);
                return;
            }
            _ => {}
        }
        self.panel_last_signature = None;
        self.panel_dirty = true;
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
        if !self.panel_settings.open {
            return false;
        }
        let state = &mut self.panel_settings;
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
