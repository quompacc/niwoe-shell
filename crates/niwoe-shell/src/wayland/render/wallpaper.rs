impl NiwoeShell {
    /// Ask for the wallpaper at the desktop's size. Cheap when nothing
    /// changed: the renderer drops a request equal to the last one.
    pub(crate) fn request_wallpaper(&mut self) {
        if !self.surfaces.desktop.configured {
            return;
        }
        let scale = Scale::from_steps(self.surfaces.desktop.scale.steps());
        self.desktop.wallpaper.request(crate::wallpaper_render::Request {
            path: self.appearance.wallpaper_path.clone(),
            mode: self.appearance.wallpaper_mode,
            theme_name: self.appearance.theme_name.clone(),
            width: scale.len(self.surfaces.desktop.width),
            height: scale.len(self.surfaces.desktop.height),
            bar_height: scale.len(niwoe_tokens::Panel::DEFAULT.window_reservation()),
            background: self.theme.colors.background,
            login: true,
            login_picture: self.appearance.wallpaper_on_login,
        });
    }

    /// Put a finished wallpaper on the background surface.
    pub(crate) fn show_wallpaper(&mut self, qh: &QueueHandle<Self>) {
        let Some(frame) = self.desktop.wallpaper.take() else {
            return;
        };
        self.desktop.backdrop = frame.backdrop;
        self.desktop.bar_backdrop = frame.bar_backdrop;
        self.update_glass(qh);
        let (width, height) = (self.surfaces.desktop.width, self.surfaces.desktop.height);
        let _scale = self.surfaces.desktop.enter();
        if (frame.width, frame.height) != (niwoe_ui::scale::len(width), niwoe_ui::scale::len(height)) {
            // The desktop was resized meanwhile; a newer request is running.
            return;
        }
        {
            // A wallpaper still held by niri is not drawn over: it gets a
            // fresh pool and the old one goes once niri lets go of it.
            let Some((buf, canvas)) =
                self.surfaces.desktop.buffer
                    .canvas(&self.shm, width, height)
            else {
                warn!("wallpaper buffer unavailable");
                return;
            };
            canvas.copy_from_slice(&frame.pixels);
            if let Err(err) = buf.attach_to(self.surfaces.desktop.layer.wl_surface()) {
                warn!("wallpaper attach failed: {err}");
                return;
            }
            self.surfaces.desktop.show(width, height);
            self.surfaces.desktop.layer.commit();
            self.desktop.mapped = true;
            info!("wallpaper shown: {}x{}", frame.width, frame.height);
        }
        // The decoded frame is gone: give its heap back.
        drop(frame.pixels);
        crate::render_scratch::trim_heap();
    }

    /// What lies behind the glass: `backdrop`, or anything without blur.
    fn behind_glass(&self, backdrop: niwoe_tokens::Backdrop) -> niwoe_tokens::Backdrop {
        if self.glass.blur() {
            backdrop
        } else {
            niwoe_tokens::Backdrop::Unblurred
        }
    }

    /// Hand the cards' glass to the terminal (kitty), which wears it too.
    pub(crate) fn export_terminal(&self) {
        crate::theme_export::export_terminal(&self.theme, self.behind_glass(self.desktop.backdrop));
    }

    /// The glass cover over `backdrop` for the current mode and blur.
    fn glass_cover(&self, backdrop: niwoe_tokens::Backdrop) -> f32 {
        let backdrop = self.behind_glass(backdrop);
        let palette = crate::ui::tokens::palette_from_config(&self.theme);
        f32::from(niwoe_tokens::glass_alpha(palette, backdrop)) / 255.0
    }

    /// Put the covers into the theme: one for the bar, measured behind the
    /// bar alone, one for every card, which may open anywhere. Returns
    /// whether either changed.
    pub(crate) fn set_glass_covers(&mut self) -> bool {
        let cards = self.glass_cover(self.desktop.backdrop);
        let bar = Some(self.glass_cover(self.desktop.bar_backdrop));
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
        self.export_terminal();
        info!(
            "glass cover: cards {:.0} % ({:?}), bar {:.0} % ({:?})",
            self.theme.decorations.glass_alpha * 100.0,
            self.desktop.backdrop,
            self.theme.decorations.bar_glass_alpha.unwrap_or_default() * 100.0,
            self.desktop.bar_backdrop
        );
        self.launcher.dirty = true;
        self.calendar.dirty = true;
        self.workspace_popup.dirty = true;
        self.network.dirty = true;
        self.audio.dirty = true;
        self.draw_panel(qh, crate::wayland::RepaintReason::Ipc);
        if self.launcher.state.open {
            self.draw_launcher(qh, crate::wayland::RepaintReason::Ipc);
        }
    }
}
