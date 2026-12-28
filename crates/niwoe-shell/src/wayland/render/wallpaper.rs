impl NiwoeShell {
    /// Ask for the wallpaper at the size of every screen. Cheap when nothing
    /// changed: the renderer drops a request equal to the last one.
    pub(crate) fn request_wallpaper(&mut self) {
        let mut sizes = Vec::with_capacity(self.screens.len());
        for screen in self.screens.iter().filter(|s| s.desktop.alive) {
            if !screen.desktop.configured {
                // Its configure asks again, then for all at once.
                return;
            }
            let size = screen_size(&screen.desktop);
            if !sizes.contains(&size) {
                sizes.push(size);
            }
        }
        if sizes.is_empty() {
            return;
        }
        self.desktop
            .wallpaper
            .request(crate::wallpaper_render::Request {
                path: self.appearance.wallpaper_path.clone(),
                mode: self.appearance.wallpaper_mode,
                theme_name: self.appearance.theme_name.clone(),
                sizes,
                background: self.theme.colors.background,
                login: true,
                square: niwoe_tokens::corners::square(),
                login_picture: self.appearance.wallpaper_on_login,
            });
    }

    /// Put a finished wallpaper on the background of every screen.
    pub(crate) fn show_wallpaper(&mut self, qh: &QueueHandle<Self>) {
        let Some(frames) = self.desktop.wallpaper.take() else {
            return;
        };
        self.desktop.backdrops = frames
            .iter()
            .map(|f| (f.backdrop, f.bar_backdrop))
            .collect();
        self.update_glass(qh);
        for screen in self.screens.iter_mut().filter(|s| s.desktop.configured) {
            let _scale = screen.desktop.enter();
            let size = screen_size(&screen.desktop);
            // None: resized meanwhile; a newer request is running.
            let Some(frame) = frames
                .iter()
                .find(|f| (f.width, f.height) == (size.width, size.height))
            else {
                continue;
            };
            let (width, height) = (screen.desktop.width, screen.desktop.height);
            // A wallpaper still held by niri is not drawn over: it gets a
            // fresh pool and the old one goes once niri lets go of it.
            let Some((buf, canvas)) = screen.desktop.buffer.canvas(&self.shm, width, height) else {
                warn!("wallpaper buffer unavailable");
                continue;
            };
            canvas.copy_from_slice(&frame.pixels);
            if let Err(err) = buf.attach_to(screen.desktop.layer.wl_surface()) {
                warn!("wallpaper attach failed: {err}");
                continue;
            }
            screen.desktop.show(width, height);
            screen.desktop.layer.commit();
            screen.wallpaper_shown = true;
            info!(output = %screen.name, "wallpaper shown: {}x{}", frame.width, frame.height);
        }
        // The decoded frames are gone: give their heap back.
        drop(frames);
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
        crate::theme_export::export_terminal(&self.theme, self.backdrops().0);
    }

    /// What lies behind the cards and behind the bars. The covers are the
    /// same on every screen, so the backdrop that needs the most counts.
    fn backdrops(&self) -> (niwoe_tokens::Backdrop, niwoe_tokens::Backdrop) {
        let palette = crate::ui::tokens::palette_from_config(&self.theme);
        let most = |of: fn(
            &(niwoe_tokens::Backdrop, niwoe_tokens::Backdrop),
        ) -> niwoe_tokens::Backdrop,
                    cover: Cover| {
            let backdrops = self.desktop.backdrops.iter().map(of);
            backdrops
                .map(|backdrop| self.behind_glass(backdrop))
                .max_by_key(|backdrop| cover(palette, *backdrop))
                .unwrap_or(niwoe_tokens::Backdrop::Unblurred)
        };
        (
            most(|b| b.0, niwoe_tokens::glass_alpha),
            most(|b| b.1, bar_cover),
        )
    }

    /// The glass cover over `backdrop` for the current mode and blur.
    fn glass_cover(&self, backdrop: niwoe_tokens::Backdrop, cover: Cover) -> f32 {
        let palette = crate::ui::tokens::palette_from_config(&self.theme);
        f32::from(cover(palette, backdrop)) / 255.0
    }

    /// Put the covers into the theme: one for the bar, measured behind the
    /// bar alone, one for every card, which may open anywhere. Returns
    /// whether either changed.
    pub(crate) fn set_glass_covers(&mut self) -> bool {
        let (behind_cards, behind_bar) = self.backdrops();
        let cards = self.glass_cover(behind_cards, niwoe_tokens::glass_alpha);
        let bar = Some(self.glass_cover(behind_bar, bar_cover));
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
        let (behind_cards, behind_bar) = self.backdrops();
        info!(
            "glass cover: cards {:.0} % ({:?}), bar {:.0} % ({:?})",
            self.theme.decorations.glass_alpha * 100.0,
            behind_cards,
            self.theme.decorations.bar_glass_alpha.unwrap_or_default() * 100.0,
            behind_bar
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
        self.draw_pages(qh, crate::wayland::RepaintReason::Ipc);
    }
}

/// How much of its tint a glass surface needs.
type Cover = fn(niwoe_tokens::Palette, niwoe_tokens::Backdrop) -> u8;

/// The bar's: thinner glass for the flat one of the compact layout.
fn bar_cover(palette: niwoe_tokens::Palette, backdrop: niwoe_tokens::Backdrop) -> u8 {
    if crate::bar_place::compact() {
        niwoe_tokens::Taskbar::DEFAULT.glass_alpha(palette, backdrop)
    } else {
        niwoe_tokens::glass_alpha(palette, backdrop)
    }
}

/// The physical size of a screen's wallpaper.
fn screen_size(
    desktop: &super::layer_slot::LayerSlot<crate::surface_memory::SurfaceMemory>,
) -> crate::wallpaper_render::Size {
    let scale = desktop.drawing_scale();
    let height = scale.len(desktop.height);
    let bar = scale.len(crate::bar_place::reservation());
    crate::wallpaper_render::Size {
        width: scale.len(desktop.width),
        height,
        bar: if crate::bar_place::compact() {
            (height.saturating_sub(bar), height)
        } else {
            (0, bar)
        },
        scale,
    }
}
