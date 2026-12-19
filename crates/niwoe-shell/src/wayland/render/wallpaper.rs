impl NiwoeShell {
    /// Ask for the wallpaper at the desktop's size. Cheap when nothing
    /// changed: the renderer drops a request equal to the last one.
    pub(crate) fn request_wallpaper(&mut self) {
        if !self.desktop_configured {
            return;
        }
        self.wallpaper.request(crate::wallpaper_render::Request {
            path: self.wallpaper_path.clone(),
            mode: self.wallpaper_mode,
            theme_name: self.theme_name.clone(),
            width: self.desktop_width,
            height: self.desktop_height,
            background: self.theme.colors.background,
        });
    }

    /// Put a finished wallpaper on the background surface.
    pub(crate) fn show_wallpaper(&mut self, qh: &QueueHandle<Self>) {
        let Some(frame) = self.wallpaper.take() else {
            return;
        };
        self.backdrop = frame.backdrop;
        self.bar_backdrop = frame.bar_backdrop;
        self.update_glass(qh);
        if (frame.width, frame.height) != (self.desktop_width, self.desktop_height) {
            // The desktop was resized meanwhile; a newer request is running.
            return;
        }
        let stride = buffer::shm_buffer_stride(frame.width);
        for attempt in 0..CANVAS_RETRY_ATTEMPTS {
            let Some(buf) = buffer::buffer_for(
                &mut self.pool,
                &mut self.desktop_buffer,
                frame.width,
                frame.height,
                stride,
            ) else {
                warn!("wallpaper buffer unavailable");
                return;
            };
            let Some(canvas) = buf.canvas(&mut self.pool) else {
                // Still held by the compositor: take a fresh buffer.
                self.desktop_buffer = None;
                if attempt + 1 < CANVAS_RETRY_ATTEMPTS {
                    continue;
                }
                warn!("wallpaper canvas unavailable after retry");
                return;
            };
            canvas.copy_from_slice(&frame.pixels);
            if let Err(err) = buf.attach_to(self.desktop_layer.wl_surface()) {
                warn!("wallpaper attach failed: {err}");
                return;
            }
            self.desktop_layer
                .wl_surface()
                .damage_buffer(0, 0, frame.width as i32, frame.height as i32);
            self.desktop_layer.commit();
            self.desktop_mapped = true;
            info!("wallpaper shown: {}x{}", frame.width, frame.height);
            return;
        }
    }

    /// The glass cover over `backdrop` for the current mode and blur.
    fn glass_cover(&self, backdrop: niwoe_tokens::Backdrop) -> f32 {
        let backdrop = if self.glass.blur() {
            backdrop
        } else {
            niwoe_tokens::Backdrop::Unblurred
        };
        let palette = crate::ui::tokens::palette_from_config(&self.theme);
        f32::from(niwoe_tokens::glass_alpha(palette, backdrop)) / 255.0
    }

    /// Put the covers into the theme: one for the bar, measured behind the
    /// bar alone, one for every card, which may open anywhere. Returns
    /// whether either changed.
    pub(crate) fn set_glass_covers(&mut self) -> bool {
        let cards = self.glass_cover(self.backdrop);
        let bar = Some(self.glass_cover(self.bar_backdrop));
        let decorations = &mut self.theme.decorations;
        if (decorations.glass_alpha - cards).abs() < f32::EPSILON
            && decorations.bar_glass_alpha == bar
        {
            return false;
        }
        decorations.glass_alpha = cards;
        decorations.bar_glass_alpha = bar;
        true
    }

    /// Set the glass covers and redraw the glass if they changed.
    pub(crate) fn update_glass(&mut self, qh: &QueueHandle<Self>) {
        if !self.set_glass_covers() {
            return;
        }
        info!(
            "glass cover: cards {:.0} % ({:?}), bar {:.0} % ({:?})",
            self.theme.decorations.glass_alpha * 100.0,
            self.backdrop,
            self.theme.decorations.bar_glass_alpha.unwrap_or_default() * 100.0,
            self.bar_backdrop
        );
        self.launcher_dirty = true;
        self.calendar_dirty = true;
        self.workspace_dirty = true;
        self.network_dirty = true;
        self.audio_dirty = true;
        self.draw_panel(qh, crate::wayland::RepaintReason::Ipc);
        if self.launcher_state.open {
            self.draw_launcher(qh, crate::wayland::RepaintReason::Ipc);
        }
    }
}
