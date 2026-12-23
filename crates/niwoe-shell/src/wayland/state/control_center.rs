impl NiwoeShell {
    pub(crate) fn effective_settings_category(&self) -> crate::settings_view::SettingsCategory {
        crate::settings_view::effective_settings_category(
            self.settings.category,
            &self.settings.search,
            &self.appearance.themes,
            &self.appearance.wallpapers,
        )
    }

    pub(crate) fn edit_settings_search(&mut self, edit: impl FnOnce(&mut String)) {
        let previous = self.effective_settings_category();
        edit(&mut self.settings.search);
        self.settings.control_center_nav.widget_focus = None;
        let current = self.effective_settings_category();
        if current != previous {
            self.default_apps.reset_view();
            self.settings.display_pages = Default::default();
            self.settings.preview_widget_state = None;
            // Only category transitions request I/O; typing within the same
            // page never starts repeated queries after its worker completes.
            self.request_settings_refresh(current);
        }
    }

    pub(crate) fn control_center_visible(&self) -> bool {
        self.launcher.settings_open || self.settings.panel_settings.open || self.store.open
    }

    /// The Leiste page is in front: open and not covered by a settings page.
    pub(crate) fn panel_settings_visible(&self) -> bool {
        self.settings.panel_settings.open && !self.launcher.settings_open && !self.store.open
    }

    pub(crate) fn control_center_page(&self) -> crate::control_center::Page {
        use crate::control_center::Page;
        if self.store.open {
            Page::Store(self.store.section)
        } else if self.launcher.settings_open {
            Page::for_settings(self.effective_settings_category())
        } else {
            Page::Panel
        }
    }

    pub(crate) fn control_center_click(
        &mut self,
        qh: &QueueHandle<Self>,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) {
        if self.control_center_sidebar_click(qh, x, y, height) {
            return;
        }
        if self.panel_settings_visible() {
            if let Some(index) = crate::control_center::panel_page::hit(
                &self.settings.panel_settings,
                x,
                y,
                width,
                height,
            ) {
                self.panel_form_action(qh, index);
            }
        }
    }
    pub(crate) fn control_center_sidebar_click(
        &mut self,
        qh: &QueueHandle<Self>,
        x: i32,
        y: i32,
        height: u32,
    ) -> bool {
        let c = niwoe_tokens::ControlCenter::DEFAULT;
        if x < 0 || x >= c.sidebar_width {
            return false;
        }
        if let Some(page) = crate::control_center::hit(height, self.control_center_page().area(), x, y) {
            self.navigate_control_center_page(qh, page);
        }
        true
    }
    pub(crate) fn navigate_control_center_page(
        &mut self,
        qh: &QueueHandle<Self>,
        page: crate::control_center::Page,
    ) {
        use crate::control_center::Page;
        self.settings.control_center_nav = Default::default();
        self.settings.preview_widget_state = None;
        self.settings.search.clear();
        match page {
            Page::Settings(category) => self.open_settings_category(qh, category),
            Page::Panel => self.open_panel_form(qh),
            Page::Store(section) => self.open_store(qh, section),
        }
    }

    pub(crate) fn settings_widget_tree(
        &self,
        width: u32,
        height: u32,
    ) -> Box<dyn niwoe_ui::Widget> {
        if self.store.open {
            return crate::store_view::build_store_widget_tree(
                width,
                height,
                &self.store_state(),
                &crate::glass_kit::glass_theme(&self.theme),
            );
        }
        crate::settings_view::build_settings_widget_tree(
            width,
            height,
            &self.settings_state(),
            &crate::ui::tokens::theme_from_config(&self.theme),
        )
    }

    /// The wheel (in notches) or two fingers (in pixels) on a page.
    pub(crate) fn scroll_settings(
        &mut self,
        qh: &QueueHandle<Self>,
        (notches, pixels): (i32, f64),
    ) {
        self.scroll_settings_by(qh, |_| match notches {
            0 => pixels.round() as i32,
            notches => notches * niwoe_tokens::Form::DEFAULT.scroll_step,
        });
    }

    /// The page keys: as much as is shown, less a row to keep the place.
    pub(crate) fn scroll_settings_page(&mut self, qh: &QueueHandle<Self>, down: bool) {
        self.scroll_settings_by(qh, |height| {
            let by = height - niwoe_tokens::Form::DEFAULT.row_height;
            if down {
                by
            } else {
                -by
            }
        });
    }

    /// Scroll by what `by` says for the height of the page's view.
    fn scroll_settings_by(&mut self, qh: &QueueHandle<Self>, by: impl FnOnce(i32) -> i32) {
        let (width, height) = self.launcher_content_size();
        let tree = self.settings_widget_tree(width, height);
        let size = niwoe_ui::PixelSize { width, height };
        let Some(view) = niwoe_ui::compute_layout(tree.as_ref(), size)
            .ok()
            .and_then(|layout| crate::widget_traversal::scroll_view(tree.as_ref(), &layout))
        else {
            return;
        };
        let by = by(view.area.height);
        let scroll = (self.settings.form.scroll + by).clamp(0, view.limit);
        if scroll != self.settings.form.scroll {
            self.settings.form.scroll = scroll;
            self.settings.preview_widget_state = None;
            self.draw_launcher(qh, crate::wayland::RepaintReason::Pointer);
        }
    }

    /// Borrow what the settings pages show; one place for every caller.
    pub(crate) fn settings_state(&self) -> crate::settings_view::SettingsState<'_> {
        crate::settings_view::SettingsState {
            selected: self.settings.category,
            search: &self.settings.search,
            form: self.settings.form,
            volume: self
                .settings
                .volume_drag
                .map(|(_, percent)| percent)
                .or(self.deck_mutation.requested_volume),
            glass_border: crate::ui::tokens::glass_border_from_config(&self.theme),
            place: crate::control_center::place_line(self.control_center_page()),
            available_themes: &self.appearance.themes,
            current_theme: &self.appearance.theme_name,
            access: self.appearance.access,
            shell_percent: crate::ui_zoom::current().percent(),
            available_wallpapers: &self.appearance.wallpapers,
            wallpaper_thumbnails: &self.appearance.wallpaper_thumbnails,
            current_wallpaper: self.appearance.wallpaper_path.as_deref(),
            wallpaper_mode: self.appearance.wallpaper_mode,
            wallpaper_on_login: self.appearance.wallpaper_on_login,
            cursor_size: self.appearance.cursor_size,
            cursor_previews: &self.appearance.cursor_previews,
            available_cursor_themes: &self.appearance.cursor_themes,
            current_cursor_theme: &self.appearance.cursor_theme,
            idle_timeout_secs: self.power.idle_timeout_secs,
            lock_on_idle: self.power.lock_on_idle,
            language: self.settings.language,
            input: &self.settings.input_config,
            touchpad_present: crate::input_settings::touchpad_present(),
            display_trial_seconds: self
                .settings
                .display_trial
                .as_ref()
                .map(|t| t.seconds_left(std::time::Instant::now())),
            pinned_apps: &self.bar.pinned_apps,
            output_workspaces: &self.compositor.output_workspaces,
            display_pages: self.settings.display_pages,
            printer_snapshot: &self.settings.printers,
            audio_snapshot: &self.audio.snapshot,
            system_info: &self.settings.system_info,
            user_accounts: &self.settings.user_accounts,
            network_state: self.network.controller.state(),
            network_profiles: &self.network.profiles,
            network_list_status: self.network.list_status,
            bluetooth_snapshot: &self.network.bluetooth,
            wifi_networks: &self.network.wifi_networks,
            pinned_adding: self.settings.pinned_adding,
            all_apps: &self.launcher.state.apps,
            icon_cache: &self.icon_cache,
            armed_power: self
                .power
                .armed
                .as_ref()
                .map(|(id, at)| (id.as_str(), at.elapsed().as_secs_f32())),
            default_apps: &self.default_apps,
            workspaces: crate::settings_view::WorkspacesView {
                list: &self.workspace_settings.config,
                open: self.workspace_settings.open,
                page: self.workspace_settings.page,
                rename: self.workspace_settings.rename.as_deref(),
            },
            shortcuts: &self.settings.shortcuts,
            updates: &self.settings.updates,
        }
    }
}
