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
        view: &super::types::OutputView,
    ) -> Vec<panel::PanelWindowEntry> {
        let focused_window_id = self.compositor.focused_window_id.as_deref();
        self.compositor
            .windows
            .iter()
            .filter(|window| {
                window.workspace == view.active
                    && window.output.as_deref().unwrap_or_default() == view.output
            })
            .map(|window| panel::PanelWindowEntry {
                id: window.id.clone(),
                title: if window.title.trim().is_empty() {
                    t!("Window").to_string()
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
        screen: &super::screens::Screen,
        clock: &str,
        tasks: Vec<crate::tasks::Task>,
    ) -> PanelRenderSignature {
        let view = self.compositor.view(&screen.name);
        let window_entries = self.panel_window_entries(view);
        PanelRenderSignature {
            width: screen.panel.width,
            height: crate::bar_place::surface_height(),
            active_workspace: view.active,
            occupied_state_available: self.compositor.occupied_state_available,
            workspace_window_counts: view.counts,
            bell: (
                self.notifications.center.unread(),
                self.notifications.center.dnd(),
            ),
            restart_pending: self.power.session.restart.is_some(),
            updates: self.settings.updates.count() > 0,
            focused_title: self.compositor.focused_title.clone(),
            window_entries,
            clock: clock.to_string(),
            network_icon: self.network.controller.state().icon_name(),
            audio_label: self.audio.snapshot.panel_label(),
            audio_icon: self.audio.snapshot.icon_name(),
            status_notifier_items: self
                .tray
                .items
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
            weather: self.weather_in_bar(),
            hover_widget: screen
                .hover
                .as_ref()
                .map(|(path, state)| (path.as_slice().to_vec(), *state)),
            open: self.open_buttons(screen),
            theme: self.theme_render_signature(),
            pinned_apps: self
                .bar
                .pinned_apps
                .iter()
                .map(|p| p.program.clone())
                .collect(),
            tasks,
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

    fn record_commit(&mut self, surface_kind: CommitSurfaceKind, reason: CommitReason) {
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
    }

    pub(crate) fn commit_launcher(&mut self, reason: CommitReason) {
        self.record_commit(CommitSurfaceKind::Launcher, reason);
        self.surfaces.launcher.layer.commit();
    }

    /// Draw the bars that changed since they were last drawn.
    pub(crate) fn draw_panel(&mut self, _qh: &QueueHandle<Self>, reason: RepaintReason) {
        let clock = if self.bar.last_clock.is_empty() {
            time::formatted_time(self.appearance.clock)
        } else {
            self.bar.last_clock.clone()
        };
        for index in 0..self.screens.len() {
            self.draw_bar(index, reason, &clock);
        }
        self.compositor.workspace_indicator_dirty = false;
    }

    fn draw_bar(&mut self, index: usize, reason: RepaintReason, clock: &str) {
        let screen = &self.screens[index];
        if !screen.panel.configured || screen.panel.width == 0 {
            debug!(
                "draw_panel skipped: reason={:?} output={} configured={} width={}",
                reason, screen.name, screen.panel.configured, screen.panel.width
            );
            return;
        }
        let _scale = screen.panel.enter();
        let tasks = self.tasks_on(screen);
        if tasks.len() != screen.tasks.len() {
            // Clicks and hover look up what is drawn now.
            self.screens[index].tasks.clone_from(&tasks);
            self.hover_again(index);
        }
        let screen = &self.screens[index];
        let signature = self.panel_render_signature(screen, clock, tasks);
        self.stats.repaint.record_panel(reason);
        if self.panel_unchanged(index, reason, &signature) {
            return;
        }
        self.screens[index].tasks.clone_from(&signature.tasks);
        let Some(islands) = self.paint_panel(index, reason, clock) else {
            return;
        };
        self.set_panel_glass(index, &islands);
        if self.present_panel(index, reason) {
            self.screens[index].last_signature = Some(signature);
        }
    }

    /// True when the last drawn bar looked the same; counts the skip or the
    /// render either way.
    fn panel_unchanged(
        &mut self,
        index: usize,
        reason: RepaintReason,
        signature: &PanelRenderSignature,
    ) -> bool {
        if self.screens[index].last_signature.as_ref() == Some(signature) {
            self.stats.render.panel.skips += 1;
            debug!(
                "draw_panel skipped: reason={:?} commit=no signature_unchanged=true",
                reason
            );
            if self.stats.render_enabled {
                debug!("shell render skip: surface=panel reason=signature-unchanged");
            }
            tracing::trace!("draw_panel skipped: unchanged render signature");
            return true;
        }
        self.stats.render.panel.renders += 1;
        if self.stats.render_enabled {
            let old_sig = self.screens[index]
                .last_signature
                .as_ref()
                .map(Self::signature_hash)
                .unwrap_or(0);
            let new_sig = Self::signature_hash(signature);
            debug!(
                "shell render commit: surface=panel reason={:?} old_sig={} new_sig={}",
                reason, old_sig, new_sig
            );
        }
        false
    }

    /// Paint the bar into its shm buffer; the islands it drew, or `None`
    /// when no buffer could be had.
    fn paint_panel(
        &mut self,
        index: usize,
        reason: RepaintReason,
        clock: &str,
    ) -> Option<crate::panel_view::PanelIslands> {
        let height = crate::bar_place::surface_height();
        let screen = &self.screens[index];
        let width = screen.panel.width;
        let window_entries = self.panel_window_entries(self.compositor.view(&screen.name));
        let open = self.open_buttons(screen);
        let weather = self.weather_in_bar();
        let screen = &mut self.screens[index];
        let view = self.compositor.view(&screen.name);
        let canvas = panel_canvas(
            &mut self.pool,
            &mut screen.panel.buffer,
            width,
            height,
            reason,
        )?;
        let state_fn = |path: &[usize]| -> niwoe_ui::WidgetState {
            match screen.hover.as_ref() {
                Some((p, s)) if p.as_slice().starts_with(path) => *s,
                _ => niwoe_ui::WidgetState::Idle,
            }
        };
        // Field by field: the canvas borrows the pool out of `self`.
        let input = crate::panel_view::PanelInputs {
            width,
            window_entries: &window_entries,
            network_state: self.network.controller.state(),
            audio_snapshot: &self.audio.snapshot,
            status_notifier_items: &self.tray.items,
            battery: &self.power.battery,
            active_workspace: view.active,
            workspaces: &view.entries,
            window_counts: &view.counts,
            clock,
            weather: weather.as_ref(),
            icon_cache: &self.icon_cache,
            modules: &self.settings.panel_settings.modules,
            unread: self.notifications.center.unread(),
            dnd: self.notifications.center.dnd(),
            restart_pending: self.power.session.restart.is_some(),
            updates: self.settings.updates.count() > 0,
            open,
            tasks: &screen.tasks,
        };
        screen.drawn_open = open;
        Some(crate::panel_view::draw_panel_ui(
            canvas,
            height,
            input,
            &self.theme,
            &state_fn,
            &mut screen.clicks,
        ))
    }

    /// Blur behind each drawn island of the bar.
    fn set_panel_glass(&mut self, index: usize, islands: &crate::panel_view::PanelIslands) {
        let radius = crate::bar_place::island_radius();
        self.glass.set(
            &mut self.screens[index].glass,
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
    }

    /// Attach the painted buffer, damage it whole and commit. False when
    /// the buffer could not be attached.
    fn present_panel(&mut self, index: usize, reason: RepaintReason) -> bool {
        let panel = &self.screens[index].panel;
        let width = panel.width;
        let height = crate::bar_place::surface_height();
        let attached = match panel.buffer.as_ref() {
            Some(buf) => buf.attach_to(panel.layer.wl_surface()),
            None => return false,
        };
        if let Err(err) = attached {
            warn!(
                "panel buffer attach failed: reason={:?} width={} height={} error={}",
                reason, width, height, err
            );
            return false;
        }
        panel.show(width, height);
        panel.layer.commit();
        self.record_commit(
            CommitSurfaceKind::Panel,
            Self::commit_reason_from_repaint(reason, true),
        );
        debug!(
            "draw_panel committed: reason={:?} width={} height={}",
            reason, width, height
        );
        true
    }
}

/// The bar's shm canvas: its buffer, recreated once if the pool cannot hand
/// out the old one's memory.
fn panel_canvas<'pool>(
    pool: &'pool mut smithay_client_toolkit::shm::slot::SlotPool,
    buffer: &mut Option<smithay_client_toolkit::shm::slot::Buffer>,
    width: u32,
    height: u32,
    reason: RepaintReason,
) -> Option<&'pool mut [u8]> {
    for attempt in 0..CANVAS_RETRY_ATTEMPTS {
        let Some(buf) = buffer::buffer_for(pool, buffer, width, height) else {
            warn!(
                "panel buffer unavailable: reason={:?} width={} height={}",
                reason, width, height
            );
            return None;
        };
        if buf.canvas(pool).is_some() {
            // Taken again on the returning path only: a canvas borrowed
            // before the test would hold the pool across the retry.
            return buffer.as_ref().and_then(|buf| buf.canvas(pool));
        }
        *buffer = None;
        if attempt + 1 == CANVAS_RETRY_ATTEMPTS {
            warn!(
                "panel canvas unavailable after retry: reason={:?} width={} height={}",
                reason, width, height
            );
        }
    }
    None
}
