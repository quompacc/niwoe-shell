impl NiwoeShell {
    pub(crate) fn launcher_geometry(&self) -> niwoe_tokens::Launcher {
        niwoe_tokens::Launcher::HUB
    }

    pub(crate) fn launcher_content_size(&self) -> (u32, u32) {
        let (width, height) = self.launcher_fitted_size();
        if self.control_center_visible() {
            niwoe_tokens::ControlCenter::DEFAULT.canvas_size(width, height)
        } else if crate::bar_place::compact() {
            niwoe_tokens::StartMenu::DEFAULT.canvas_size(width, height)
        } else {
            niwoe_tokens::Hub::DEFAULT.canvas_size(width, height)
        }
    }

    /// Where the card sits on the layer: x, y, w, h. The Hub and the
    /// settings both float as a card; settings in the work area's centre.
    pub(crate) fn launcher_card_rect(&self) -> (i32, i32, u32, u32) {
        if self.control_center_visible() {
            crate::bar_place::settings_rect(
                self.surfaces.launcher.width,
                self.surfaces.launcher.height,
            )
        } else {
            crate::bar_place::hub_rect(
                self.surfaces.launcher.width,
                self.surfaces.launcher.height,
            )
        }
    }

    pub(crate) fn launcher_fitted_size(&self) -> (u32, u32) {
        if self.launcher.is_fullscreen {
            let (_, _, width, height) = self.launcher_card_rect();
            (width, height)
        } else {
            let geometry = self.launcher_geometry();
            (geometry.width as u32, geometry.height as u32)
        }
    }

    pub(crate) fn draw_launcher(&mut self, qh: &QueueHandle<Self>, reason: RepaintReason) {
        let control_center_visible = self.control_center_visible();
        if self.launcher.is_fullscreen {
            let (x, y, _, _) = self.launcher_card_rect();
            self.launcher.visual_x = x;
            self.launcher.visual_y = y;
        }
        debug!(
            "draw_launcher: reason={:?} open={} configured={} launcher_dirty={} commit_expected={}",
            reason,
            self.launcher.state.open,
            self.surfaces.launcher.configured,
            self.launcher.dirty,
            self.surfaces.launcher.configured && self.launcher.state.open
        );
        if !self.surfaces.launcher.configured || !self.launcher.state.open {
            if !self.launcher.state.open {
                self.panel_preview.clear();
            }
            // open=true configured=false means the layer configure never arrived.
            debug!(
                "draw_launcher skipped: reason={:?} open={} configured={}",
                reason, self.launcher.state.open, self.surfaces.launcher.configured
            );
            return;
        }
        if reason == RepaintReason::Pointer {
            // The pointer reports far more often than the monitor shows.
            if !self.launcher.pace.wants_drawing() {
                return;
            }
            // Part of the commit that the drawing ends with.
            let surface = self.surfaces.launcher.layer.wl_surface();
            surface.frame(qh, surface.clone());
        }
        let _scale = self.surfaces.launcher.enter();
        self.prepare_hub();
        self.stats.repaint.record_launcher(reason);

        let (width, height) = self.launcher_surface_size();
        debug!(
            "draw_launcher size: configured={}x{} effective={}x{} desired={}x{}",
            self.surfaces.launcher.width,
            self.surfaces.launcher.height,
            width,
            height,
            LAUNCHER_WIDTH,
            LAUNCHER_HEIGHT
        );
        self.stats.render.launcher.renders += 1;

        let Some(card) = self.paint_launcher_card(control_center_visible) else {
            return;
        };
        self.present_launcher(reason, width, height, &card);
    }

    /// The buffer size: the output when full-screen, else the fixed card.
    fn launcher_surface_size(&self) -> (u32, u32) {
        let width = if self.launcher.is_fullscreen {
            self.surfaces.launcher.width
        } else {
            LAUNCHER_WIDTH
        };
        let height = if self.launcher.is_fullscreen {
            self.surfaces.launcher.height
        } else {
            LAUNCHER_HEIGHT
        };
        (width, height)
    }

    /// Paints the card: the page, its overlays, scaled to the fitted size
    /// with rounded corners. `None` when the scaling failed.
    fn paint_launcher_card(&mut self, control_center_visible: bool) -> Option<LauncherCard> {
        let (content_width, content_height) = self.launcher_content_size();
        let (fitted_width, fitted_height) = self.launcher_fitted_size();
        let sidebar_focus = self
            .settings
            .control_center_nav
            .sidebar_focus
            .filter(|_| control_center_visible)
            .map(|index| {
                crate::control_center::entry_rect(
                    content_height,
                    self.control_center_page().area(),
                    index,
                )
            });
        let hub_results = if self.hub_listing() {
            self.hub_results()
        } else {
            Vec::new()
        };
        let panel_preview = self.launcher_panel_preview(content_width);

        // Draw and hit-test the same card fitted to the logical layer size.
        let mut content = crate::render_scratch::canvas(content_width, content_height);
        self.paint_launcher_page(
            &mut content,
            (content_width, content_height),
            panel_preview.as_deref(),
            &hub_results,
        );
        self.paint_launcher_overlays(&mut content, content_width, content_height, sidebar_focus);
        // Event-driven resize only: no animation, extra capture or idle work.
        // The pointer path applies the exact inverse canvas/fitted ratio.
        let (lw, lh) = (fitted_width as usize, fitted_height as usize);
        if (content_width, content_height) != (fitted_width, fitted_height) {
            // Only below the minimum canvas size; this path allocates.
            let scale = niwoe_ui::scale::current();
            let source = image::ImageBuffer::<image::Rgba<u8>, &[u8]>::from_raw(
                scale.len(content_width),
                scale.len(content_height),
                content.as_slice(),
            )?;
            *content = image::imageops::resize(
                &source,
                scale.len(fitted_width),
                scale.len(fitted_height),
                image::imageops::FilterType::Triangle,
            )
            .into_raw();
        }
        let launcher_radius = crate::ui::tokens::surface_radius_from_config(
            &self.theme,
            niwoe_config::ThemeSurface::Launcher,
        );
        let launcher_radius = if control_center_visible {
            launcher_radius
        } else {
            crate::bar_place::hub_radius(launcher_radius)
        };
        round_buffer_corners(&mut content, lw, lh, launcher_radius);
        Some(LauncherCard {
            pixels: content,
            width: lw,
            height: lh,
            radius: launcher_radius,
        })
    }

    /// The bar preview of the Leiste page, or none (and the cache dropped)
    /// when that page is not shown.
    fn launcher_panel_preview(
        &mut self,
        content_width: u32,
    ) -> Option<std::sync::Arc<tiny_skia::Pixmap>> {
        if self.panel_settings_visible() {
            let c = niwoe_tokens::ControlCenter::DEFAULT;
            let preview_width =
                content_width.saturating_sub((c.outer_pad * 2 + c.sidebar_width) as u32);
            self.panel_form_preview(preview_width)
        } else {
            self.panel_preview.clear();
            None
        }
    }

    /// The page under the overlays: the Leiste page, the settings or the Hub.
    fn paint_launcher_page(
        &self,
        content: &mut [u8],
        (content_width, content_height): (u32, u32),
        panel_preview: Option<&tiny_skia::Pixmap>,
        hub_results: &[crate::hub_state::ResultRow],
    ) {
        // Draw first, then take the shm buffer: drawing only borrows the
        // shell, while the buffer's canvas borrows it mutably.
        let active = self.settings.preview_widget_state.as_ref();
        let state_fn = |path: &[usize]| -> niwoe_ui::WidgetState {
            match active {
                Some((p, s)) if p.as_slice() == path => *s,
                _ => niwoe_ui::WidgetState::Idle,
            }
        };
        if self.panel_settings_visible() {
            crate::control_center::panel_page::draw(
                content,
                content_width,
                content_height,
                &self.settings.panel_settings,
                panel_preview,
                &self.theme,
            );
        } else if self.store.open {
            crate::store_view::draw_store(
                content,
                (content_width, content_height),
                &self.store_state(),
                self.settings.control_center_nav.widget_focus,
                &self.theme,
                &state_fn,
            );
        } else if self.launcher.settings_open {
            crate::settings_view::draw_settings_launcher(
                content,
                content_width,
                content_height,
                &self.settings_state(),
                self.settings.control_center_nav.widget_focus,
                &self.theme,
                &state_fn,
            );
        } else {
            let store_note = crate::store::hub_note(&self.settings.updates);
            let input = crate::hub_view::HubInput {
                pinned: &self.bar.pinned_apps,
                windows: &self.compositor.windows,
                focused_window: self.compositor.focused_window_id.as_deref(),
                hardware: self
                    .launcher
                    .hub_hardware
                    .as_ref()
                    .map_or(&[], |h| h.parts.as_slice()),
                apps: &self.launcher.state.apps,
                icons: &self.icon_cache,
                selected: self.hub.selected,
                hovered: self.launcher.hub_hovered,
                searching: self.hub_listing(),
                query: &self.launcher.search_query,
                results: hub_results,
                shortcuts: self.settings.shortcuts.shown(),
                store_note: &store_note,
                clipboard: self.hub.clipboard.then_some(&self.clipboard.history),
                start: self.start_input(),
            };
            crate::hub_view::draw_hub(content, content_width, content_height, &input, &self.theme);
        }
    }

    /// The keyboard focus ring of the sidebar, the app context menu and the
    /// window picker, over the page.
    fn paint_launcher_overlays(
        &self,
        content: &mut [u8],
        content_width: u32,
        content_height: u32,
        sidebar_focus: Option<niwoe_ui::Rect>,
    ) {
        if let Some(area) = sidebar_focus {
            let focus_theme = crate::ui::tokens::theme_from_config(&self.theme);
            let focus_color = crate::ui::tokens::bgra_color(focus_theme.palette.border_focus());
            let focus_radius = focus_theme.radius.sm;
            if let Some(mut pm) = niwoe_ui::scale::canvas(content, content_width, content_height) {
                niwoe_ui::effect::paint_focus(&mut pm, area, focus_color, focus_radius);
            }
        }
        if let Some(ref cm) = self.launcher.context_menu {
            let items = crate::context_menu::item_list(
                cm.is_terminal,
                cm.is_pinned,
                cm.running_window_id.is_some(),
            );
            crate::context_menu::draw_overlay(
                content,
                content_width,
                content_height,
                cm,
                crate::context_menu::MenuRows {
                    items: &items,
                    icons: &[],
                    submenu_arrows: &[],
                },
                &self.theme,
            );
        }

        self.draw_program_menu(content, content_width, content_height);
        if let Some(picker) = &self.launcher.window_picker {
            crate::window_picker::draw(
                content,
                content_width,
                content_height,
                picker,
                &self.compositor.windows,
                &self.workspace_popup.state.entries,
                &self.theme,
            );
        }
    }

    /// Puts the card into the launcher's buffer (floating with its shadow
    /// when full-screen), sets the glass and commits.
    fn present_launcher(
        &mut self,
        reason: RepaintReason,
        width: u32,
        height: u32,
        card: &LauncherCard,
    ) {
        let Some((buf, canvas)) = self
            .surfaces
            .launcher
            .buffer
            .canvas(&self.shm, width, height)
        else {
            warn!(
                "launcher buffer unavailable: reason={:?} width={} height={}",
                reason, width, height
            );
            return;
        };

        if self.launcher.is_fullscreen {
            let at = (
                self.launcher.visual_x.max(0) as usize,
                self.launcher.visual_y.max(0) as usize,
            );
            let is_light = crate::ui::tokens::palette_from_config(&self.theme).is_light();
            blit_floating_card(canvas, (width, height), at, card, is_light);
        } else {
            canvas[..card.pixels.len()].copy_from_slice(&card.pixels);
        }

        // The hub card when it floats, else the whole surface.
        let glass = if self.launcher.is_fullscreen {
            super::glass::GlassShape {
                x: self.launcher.visual_x.max(0),
                y: self.launcher.visual_y.max(0),
                w: card.width as i32,
                h: card.height as i32,
                r: card.radius,
            }
        } else {
            super::glass::GlassShape {
                x: 0,
                y: 0,
                w: width as i32,
                h: height as i32,
                r: 0,
            }
        };
        self.glass
            .set(&mut self.glass_surfaces.launcher, std::iter::once(glass));
        if let Err(err) = buf.attach_to(self.surfaces.launcher.layer.wl_surface()) {
            warn!(
                "launcher buffer attach failed: reason={:?} width={} height={} error={}",
                reason, width, height, err
            );
            return;
        }
        self.surfaces.launcher.show(width, height);
        self.commit_launcher(Self::commit_reason_from_repaint(reason, false));
        debug!(
            "draw_launcher committed: reason={:?} width={} height={}",
            reason, width, height
        );
        self.launcher.dirty = false;
    }

    pub(crate) fn unmap_launcher(&mut self, reason: CommitReason) {
        self.panel_preview.clear();
        self.launcher.pace.reset();
        debug!(
            "unmap_launcher: reason={:?} open={} configured={} surface=launcher attach_none=true commit=true",
            reason,
            self.launcher.state.open,
            self.surfaces.launcher.configured
        );
        self.surfaces.launcher.layer.wl_surface().attach(None, 0, 0);
        self.commit_launcher(reason);
        // The null buffer is committed: give the full-screen memory back.
        self.surfaces.launcher.buffer.release();
        crate::render_scratch::release_large();
        // See unmap_layer_surface: the reset surface would come back on the
        // Background layer, behind every window.
        self.surfaces
            .launcher
            .layer
            .set_layer(smithay_client_toolkit::shell::wlr_layer::Layer::Top);
        // The unmap also reset anchors and size: no anchors with width 0
        // would make the next commit (a second close, as locking does) a
        // protocol error that ends the shell. Keep a valid state pending.
        self.surfaces.launcher.layer.set_anchor(
            smithay_client_toolkit::shell::wlr_layer::Anchor::TOP
                | smithay_client_toolkit::shell::wlr_layer::Anchor::BOTTOM
                | smithay_client_toolkit::shell::wlr_layer::Anchor::LEFT
                | smithay_client_toolkit::shell::wlr_layer::Anchor::RIGHT,
        );
        self.surfaces.launcher.layer.set_size(0, 0);
        self.launcher.dirty = false;
    }
}

/// The painted Hub or Control Center card, premultiplied BGRA.
struct LauncherCard {
    pixels: crate::render_scratch::Bytes,
    width: usize,
    height: usize,
    radius: i32,
}

/// Blits the card into the full-screen canvas at `at`, over a soft drop
/// shadow. Sizes and place are logical.
fn blit_floating_card(
    canvas: &mut [u8],
    (width, height): (u32, u32),
    (vx, vy): (usize, usize),
    card: &LauncherCard,
    is_light: bool,
) {
    let scale = niwoe_ui::scale::current();
    let physical = |v: usize| scale.len(v as u32) as usize;
    let (lw, lh) = (physical(card.width), physical(card.height));
    let (vx, vy) = (scale.px(vx as i32) as usize, scale.px(vy as i32) as usize);
    let (fw, fh) = (scale.len(width) as usize, scale.len(height) as usize);
    canvas.fill(0);
    // Soft drop shadow around the rounded glass launcher. Keep the
    // card interior clear so its transparent body cannot reveal a
    // dark shadow veil over the compositor-owned glass backdrop.
    let shadow = niwoe_tokens::Elevation::CARD;
    niwoe_ui::effect::draw_soft_shadow_px(
        canvas,
        (fw as i32, fh as i32),
        niwoe_ui::Rect {
            x: vx as i32,
            y: vy as i32,
            width: lw as i32,
            height: lh as i32,
        },
        card.radius as f32 * scale.factor(),
        shadow.blur * scale.factor(),
        shadow.alpha(is_light),
        scale.px(shadow.offset_y),
        true,
    );
    // Composite the (premultiplied) content over the shadow so the
    // transparent rounded corners reveal the shadow underneath.
    for y in 0..lh {
        let src = &card.pixels[y * lw * 4..(y + 1) * lw * 4];
        let dst_off = (vy + y) * fw * 4 + vx * 4;
        if dst_off + lw * 4 > canvas.len() {
            continue;
        }
        let dst = &mut canvas[dst_off..dst_off + lw * 4];
        for x in 0..lw {
            let s = &src[x * 4..x * 4 + 4];
            let sa = s[3] as u32;
            if sa == 255 {
                dst[x * 4..x * 4 + 4].copy_from_slice(s);
            } else if sa != 0 {
                let inv = 255 - sa;
                for k in 0..4 {
                    dst[x * 4 + k] = (s[k] as u32 + dst[x * 4 + k] as u32 * inv / 255) as u8;
                }
            }
        }
    }
}
