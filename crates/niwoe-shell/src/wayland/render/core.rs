impl NiwoeShell {
    fn signature_hash<T: Hash>(value: &T) -> u64 {
        let mut hasher = std::collections::hash_map::DefaultHasher::new();
        value.hash(&mut hasher);
        hasher.finish()
    }

    pub(crate) fn theme_render_signature(&self) -> ThemeRenderSignature {
        let colors = [
            self.theme.colors.background,
            self.theme.colors.surface,
            self.theme.colors.surface_alt,
            self.theme.colors.accent,
            self.theme.colors.accent_alt,
            self.theme.colors.text,
            self.theme.colors.text_dim,
            self.theme.colors.border,
            self.theme.colors.error,
            self.theme.colors.warning,
            self.theme.colors.success,
        ];
        let mut bytes = [0; 44];
        for (idx, color) in colors.iter().enumerate() {
            let offset = idx * 4;
            bytes[offset] = color.r;
            bytes[offset + 1] = color.g;
            bytes[offset + 2] = color.b;
            bytes[offset + 3] = color.a;
        }
        ThemeRenderSignature {
            font_ui: self.theme.fonts.ui.clone(),
            colors: bytes,
            glass_cover: self
                .theme
                .decorations
                .shell_surface_fill_alpha(niwoe_config::ThemeSurface::Panel),
        }
    }

    pub(crate) fn panel_window_entries(
        &self,
        active_workspace: u8,
    ) -> Vec<panel::PanelWindowEntry> {
        let focused_window_id = self.compositor.focused_window_id.as_deref();
        self.compositor.windows
            .iter()
            .filter(|window| window.workspace == active_workspace)
            .map(|window| panel::PanelWindowEntry {
                id: window.id.clone(),
                title: if window.title.trim().is_empty() {
                    "Window".to_string()
                } else {
                    window.title.clone()
                },
                focused: focused_window_id.is_some_and(|id| id == window.id),
                minimized: window.minimized,
                app_id: window.app_id.clone(),
            })
            .collect()
    }

    fn panel_render_signature(
        &self,
        width: u32,
        height: u32,
        active_workspace: u8,
        clock: &str,
    ) -> PanelRenderSignature {
        let window_entries = self.panel_window_entries(active_workspace);
        PanelRenderSignature {
            width,
            height,
            active_workspace,
            occupied_state_available: self.compositor.occupied_state_available,
            workspace_window_counts: self.compositor.workspace_window_counts,
            bell: (
                self.notifications.center.unread(),
                self.notifications.center.dnd(),
                self.notifications.history_open,
            ),
            focused_title: self.compositor.focused_title.clone(),
            window_entries,
            clock: clock.to_string(),
            network_icon: self.network.controller.state().icon_name(),
            audio_label: self.audio.snapshot.panel_label(),
            audio_icon: self.audio.snapshot.icon_name(),
            status_notifier_items: self
                .tray.items
                .iter()
                .map(|item| {
                    format!(
                        "{}{}|{}|{}|{}",
                        item.service,
                        item.path,
                        item.title.as_deref().unwrap_or(""),
                        item.icon_name.as_deref().unwrap_or(""),
                        item.menu_path.as_deref().unwrap_or("")
                    )
                })
                .collect(),
            network_popup_open: self.shared_popup.is_network(),
            audio_popup_open: self.shared_popup.is_audio(),
            hover_widget: self
                .panel_widget_state
                .as_ref()
                .map(|(path, state)| (path.as_slice().to_vec(), *state)),
            open: self.open_buttons(),
            theme: self.theme_render_signature(),
            pinned_apps: self.pinned_apps.iter().map(|p| p.program.clone()).collect(),
        }
    }

    fn commit_surface_label(surface_kind: CommitSurfaceKind) -> &'static str {
        match surface_kind {
            CommitSurfaceKind::Panel => "panel",
            CommitSurfaceKind::Launcher => "launcher",
        }
    }

    fn commit_reason_label(reason: CommitReason) -> &'static str {
        match reason {
            CommitReason::InitialCreate => "initial_create",
            CommitReason::ConfigureAck => "configure_ack",
            CommitReason::DrawPanel => "draw_panel",
            CommitReason::DrawLauncher => "draw_launcher",
            CommitReason::EventLoopTick => "event_loop_tick",
            CommitReason::Input => "input",
            CommitReason::UnknownOther => "unknown_other",
        }
    }

    fn commit_reason_from_repaint(reason: RepaintReason, is_panel: bool) -> CommitReason {
        match reason {
            RepaintReason::LayerConfigure => CommitReason::ConfigureAck,
            RepaintReason::Pointer | RepaintReason::Keyboard => CommitReason::Input,
            RepaintReason::Ipc | RepaintReason::Clock => {
                if is_panel {
                    CommitReason::DrawPanel
                } else {
                    CommitReason::DrawLauncher
                }
            }
        }
    }

    pub(crate) fn commit_surface(&mut self, surface_kind: CommitSurfaceKind, reason: CommitReason) {
        self.stats.commit.record(surface_kind, reason);
        match surface_kind {
            CommitSurfaceKind::Panel => self.stats.render.panel.commits += 1,
            CommitSurfaceKind::Launcher => self.stats.render.launcher.commits += 1,
        }
        if self.stats.commit_enabled && std::time::Instant::now() <= self.stats.commit_info_until {
            info!(
                "shell commit: surface={} reason={}",
                Self::commit_surface_label(surface_kind),
                Self::commit_reason_label(reason)
            );
        }
        tracing::trace!(
            "shell surface commit: surface={:?} reason={:?}",
            surface_kind,
            reason
        );
        match surface_kind {
            CommitSurfaceKind::Panel => self.surfaces.panel.layer.commit(),
            CommitSurfaceKind::Launcher => self.surfaces.launcher.layer.commit(),
        }
    }
    pub(crate) fn draw_panel(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        debug!(
            "draw_panel: reason={:?} configured={} width={} launcher_open={} commit_expected={}",
            reason,
            self.surfaces.panel.configured,
            self.surfaces.panel.width,
            self.launcher.state.open,
            self.surfaces.panel.configured && self.surfaces.panel.width > 0
        );

        if !self.surfaces.panel.configured || self.surfaces.panel.width == 0 {
            debug!(
                "draw_panel skipped: reason={:?} configured={} width={}",
                reason, self.surfaces.panel.configured, self.surfaces.panel.width
            );
            return;
        }
        self.stats.repaint.record_panel(reason);

        let panel_active_workspace = self.panel_active_workspace();
        let panel_window_entries = self.panel_window_entries(panel_active_workspace);
        let width = self.surfaces.panel.width;
        let height = crate::PANEL_SURFACE_HEIGHT;
        let clock = if self.last_clock.is_empty() {
            time::formatted_time()
        } else {
            self.last_clock.clone()
        };
        let signature = self.panel_render_signature(width, height, panel_active_workspace, &clock);
        if self.panel_last_signature.as_ref() == Some(&signature) {
            self.stats.render.panel.skips += 1;
            debug!(
                "draw_panel skipped: reason={:?} commit=no signature_unchanged=true",
                reason
            );
            if self.stats.render_enabled {
                debug!("shell render skip: surface=panel reason=signature-unchanged");
            }
            tracing::trace!("draw_panel skipped: unchanged render signature");
            return;
        }
        self.stats.render.panel.renders += 1;
        if self.stats.render_enabled {
            let old_sig = self
                .panel_last_signature
                .as_ref()
                .map(Self::signature_hash)
                .unwrap_or(0);
            let new_sig = Self::signature_hash(&signature);
            debug!(
                "shell render commit: surface=panel reason={:?} old_sig={} new_sig={}",
                reason, old_sig, new_sig
            );
        }

        let open = self.open_buttons();
        let stride = buffer::shm_buffer_stride(width);
        for attempt in 0..CANVAS_RETRY_ATTEMPTS {
            let buf = buffer::buffer_for(
                &mut self.pool,
                &mut self.surfaces.panel.buffer,
                width,
                height,
                stride,
            );
            let Some(buf) = buf else {
                warn!(
                    "panel buffer unavailable: reason={:?} width={} height={}",
                    reason, width, height
                );
                return;
            };
            let Some(canvas) = buf.canvas(&mut self.pool) else {
                self.surfaces.panel.buffer = None;
                if attempt + 1 < CANVAS_RETRY_ATTEMPTS {
                    continue;
                }
                warn!(
                    "panel canvas unavailable after retry: reason={:?} width={} height={}",
                    reason, width, height
                );
                return;
            };

            let panel_active_w = panel_active_workspace;
            let state_fn = |path: &[usize]| -> niwoe_ui::WidgetState {
                match self.panel_widget_state.as_ref() {
                    Some((p, s)) if p.as_slice().starts_with(path) => *s,
                    _ => niwoe_ui::WidgetState::Idle,
                }
            };
            let screenshot_icon = Self::panel_screenshot_icon(&self.icon_cache);

            // Field by field: the buffer borrows `self` mutably.
            let input = crate::panel_view::PanelInputs {
                width,
                window_entries: &panel_window_entries,
                network_state: self.network.controller.state(),
                audio_snapshot: &self.audio.snapshot,
                status_notifier_items: &self.tray.items,
                battery: &self.power.battery,
                active_workspace: panel_active_w,
                workspaces: &self.workspace_popup.state.entries,
                window_counts: &self.compositor.workspace_window_counts,
                clock: &clock,
                icon_cache: &self.icon_cache,
                screenshot_icon,
                modules: self.settings.panel_settings.effective(),
                unread: self.notifications.center.unread(),
                dnd: self.notifications.center.dnd(),
                open,
            };
            self.panel_drawn_open = open;
            let islands = crate::panel_view::draw_panel_ui(
                canvas,
                height,
                input,
                &self.theme,
                &state_fn,
                &mut self.panel_state.clicks,
            );
            if self.compositor.workspace_indicator_dirty {
                tracing::debug!(
                    "panel workspace indicator updated: active_workspace={} legacy_active_workspace={}",
                    panel_active_workspace,
                    self.compositor.active_workspace
                );
                self.compositor.workspace_indicator_dirty = false;
            }

            let radius = niwoe_tokens::Panel::DEFAULT.edge_radius;
            self.glass.set(
                &mut self.glass_surfaces.panel,
                islands
                    .iter()
                    .filter(|island| island.w > 0)
                    .map(|island| super::glass::GlassShape {
                        x: island.x,
                        y: island.y,
                        w: island.w,
                        h: island.h,
                        r: radius,
                    }),
            );
            if let Err(err) = buf.attach_to(self.surfaces.panel.layer.wl_surface()) {
                warn!(
                    "panel buffer attach failed: reason={:?} width={} height={} error={}",
                    reason, width, height, err
                );
                return;
            }
            self.surfaces.panel.layer
                .wl_surface()
                .damage_buffer(0, 0, width as i32, height as i32);
            self.commit_surface(
                CommitSurfaceKind::Panel,
                Self::commit_reason_from_repaint(reason, true),
            );
            debug!(
                "draw_panel committed: reason={:?} width={} height={}",
                reason, width, height
            );
            self.panel_last_signature = Some(signature);
            return;
        }
    }
}
