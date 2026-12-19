impl NiwoeShell {
    pub(crate) fn effective_settings_category(&self) -> crate::settings_view::SettingsCategory {
        crate::settings_view::effective_settings_category(
            self.settings_category,
            &self.settings_search,
            &self.available_themes,
            &self.available_wallpapers,
        )
    }

    pub(crate) fn edit_settings_search(&mut self, edit: impl FnOnce(&mut String)) {
        let previous = self.effective_settings_category();
        edit(&mut self.settings_search);
        self.wallpaper_page = 0;
        self.provider_page = 0;
        self.control_center_nav.widget_focus = None;
        let current = self.effective_settings_category();
        if current != previous {
            self.default_apps_picker_open = None;
            self.default_apps_page = 0;
            self.display_mode_dropdown_open = None;
            self.display_pages = Default::default();
            self.ui_preview_widget_state = None;
            // Only category transitions request I/O; typing within the same
            // page never starts repeated queries after its worker completes.
            self.request_settings_refresh(current);
        }
    }

    pub(crate) fn control_center_visible(&self) -> bool {
        self.launcher_settings_open || self.panel_settings.open
    }

    /// The Leiste page is in front: open and not covered by a settings page.
    pub(crate) fn panel_settings_visible(&self) -> bool {
        self.panel_settings.open && !self.launcher_settings_open
    }

    pub(crate) fn control_center_page(&self) -> crate::control_center::Page {
        use crate::control_center::Page;
        if self.launcher_settings_open {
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
            if let Some(index) =
                crate::control_center::panel_page::hit(&self.panel_settings, x, y, width, height)
            {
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
        let back = crate::control_center::back_rect(height);
        if x >= back.x && x < back.x + back.width && y >= back.y && y < back.y + back.height {
            if self.panel_settings.open {
                self.panel_form_action(qh, 13);
            } else {
                self.return_to_hub(qh);
            }
        } else if let Some(page) = crate::control_center::hit(height, x, y) {
            self.navigate_control_center_page(qh, page);
        }
        true
    }
    pub(crate) fn navigate_control_center_page(
        &mut self,
        qh: &QueueHandle<Self>,
        page: crate::control_center::Page,
    ) {
        use crate::{control_center::Page, settings_view::SettingsCategory as Category};
        self.control_center_nav = Default::default();
        self.ui_preview_widget_state = None;
        self.settings_search.clear();
        match page {
            Page::Apps => self.open_settings_category(qh, Category::DefaultApps),
            Page::Users => self.open_settings_category(qh, Category::Users),
            Page::System => self.open_settings_category(qh, Category::SystemOverview),
            Page::Panel => self.open_panel_form(qh),
            Page::Updates => self.open_settings_category(qh, Category::Updates),
            Page::Settings => self.open_settings_category(qh, Category::Wallpaper),
        }
    }

    pub(crate) fn settings_widget_tree(
        &self,
        width: u32,
        height: u32,
    ) -> Box<dyn niwoe_ui::Widget> {
        crate::settings_view::build_settings_widget_tree(
            width,
            height,
            &self.settings_state(),
            &crate::ui::tokens::theme_from_config(&self.theme),
        )
    }

    /// Borrow what the settings pages show; one place for every caller.
    pub(crate) fn settings_state(&self) -> crate::settings_view::SettingsState<'_> {
        crate::settings_view::SettingsState {
            selected: self.settings_category,
            search: &self.settings_search,
            back_to_panel: self.settings_return_to_panel,
            available_themes: &self.available_themes,
            current_theme: &self.theme_name,
            available_wallpapers: &self.available_wallpapers,
            wallpaper_thumbnails: &self.wallpaper_thumbnails,
            wallpaper_page: self.wallpaper_page,
            current_wallpaper: self.wallpaper_path.as_deref(),
            wallpaper_mode: self.wallpaper_mode,
            cursor_size: self.cursor_size,
            cursor_previews: &self.cursor_previews,
            available_cursor_themes: &self.available_cursor_themes,
            current_cursor_theme: &self.cursor_theme,
            idle_timeout_secs: self.idle_timeout_secs,
            input: &self.input_config,
            touchpad_present: crate::input_settings::touchpad_present(),
            display_trial_seconds: self
                .display_trial
                .as_ref()
                .map(|t| t.seconds_left(std::time::Instant::now())),
            pinned_apps: &self.pinned_apps,
            output_workspaces: &self.output_workspaces,
            display_mode_dropdown_open: self.display_mode_dropdown_open,
            display_pages: self.display_pages,
            provider_page: self.provider_page,
            printer_snapshot: &self.printer_snapshot,
            audio_snapshot: &self.audio_snapshot,
            system_info: &self.system_info,
            user_accounts: &self.user_accounts,
            network_state: self.network_controller.state(),
            network_profiles: &self.network_profiles,
            network_list_status: self.network_list_status,
            bluetooth_snapshot: &self.bluetooth_snapshot,
            wifi_networks: &self.wifi_networks,
            pinned_adding: self.settings_pinned_adding,
            all_apps: &self.launcher_state.apps,
            icon_cache: &self.icon_cache,
            armed_power: self
                .armed_power
                .as_ref()
                .map(|(id, at)| (id.as_str(), at.elapsed().as_secs_f32())),
            default_apps_index: self.default_apps_index.as_ref(),
            default_apps_current: &self.default_apps_current,
            default_apps_picker_open: self.default_apps_picker_open,
            default_apps_page: self.default_apps_page,
            default_apps_status: &self.default_apps_status,
        }
    }
}
