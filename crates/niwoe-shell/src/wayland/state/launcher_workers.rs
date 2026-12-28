impl NiwoeShell {
    /// Warm the launcher grid's app icons (deferred from startup so the panel
    /// appears immediately). Runs once per cache build; the first launcher open
    /// pays the decode cost instead of every login.
    /// Kick an OFF-THREAD warm of the launcher grid icons (LAUNCH-3). Decoding
    /// every app icon at two sizes on the event-loop thread froze the launcher
    /// for ~0.5s on each open (and again after every background app refresh),
    /// which showed up as input lag / bursty scrolling. The worker decodes with
    /// a throwaway loader and posts ready buffers to `launcher_icons_rx`, which
    /// `tick()` drains via `poll_launcher_icons_warm`. No-op if already warmed
    /// or a warm is already in flight.
    pub(crate) fn warm_launcher_icons(&mut self) {
        if self.launcher.icons_warmed || self.launcher.icons_rx.is_some() {
            return;
        }
        let mut names: Vec<String> = self
            .launcher
            .state
            .apps
            .iter()
            .filter_map(|app| app.icon_name.clone())
            .filter(|name| !name.is_empty())
            .collect();
        names.extend(
            self.compositor
                .windows
                .iter()
                .filter_map(|w| w.app_id.clone()),
        );
        names.sort();
        names.dedup();
        if names.is_empty() {
            self.launcher.icons_warmed = true;
            return;
        }
        let (theme_name, symbolic_color) = self.icon_cache.loader_config();
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let batch = crate::icons::IconCache::load_batch(
                &theme_name,
                &symbolic_color,
                &names,
                // 16: the rows of the "Arbeitsflächen" page.
                &crate::output_scale::icon_sizes(&[
                    niwoe_tokens::Controls::SYMBOL_SIZE,
                    22,
                    24,
                    32,
                ]),
            );
            let _ = tx.send(batch);
            crate::wake::wake();
        });
        self.launcher.icons_rx = Some(rx);
        // Mark warmed now so re-opens before results arrive don't re-spawn; the
        // results are applied when the worker finishes.
        self.launcher.icons_warmed = true;
    }

    /// The icons are needed again (another output scale or
    /// theme): now if the Hub is
    /// open, else when it opens.
    pub(crate) fn reload_launcher_icons(&mut self) {
        self.launcher.icons_warmed = false;
        self.launcher.icons_rx = None;
        if self.launcher.state.open || self.page_open() {
            self.warm_launcher_icons();
        }
    }

    /// Apply a finished off-thread icon warm, if one has arrived. Called when a
    /// worker wakes the loop; cheap `try_recv`, never blocks. Redraws the launcher so the
    /// freshly-decoded icons appear the moment they land.
    pub(crate) fn poll_launcher_icons_warm(&mut self, qh: &QueueHandle<Self>) {
        let Some(rx) = self.launcher.icons_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(batch) => {
                self.launcher.icons_rx = None;
                for (name, size, image) in batch {
                    self.icon_cache.insert_loaded(name, size, image);
                }
                self.draw_launcher(qh, RepaintReason::Ipc);
                self.draw_pages(qh, RepaintReason::Ipc);
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.launcher.icons_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }

    /// Kick a background rescan of the desktop-entry app list (LAUNCH-2).
    /// Scanning every applications dir is hundreds of fs reads + TryExec stats;
    /// doing it on the event-loop thread froze the UI on every launcher open.
    /// The worker thread posts the fresh list to `launcher_apps_rx`, which
    /// `tick()` swaps in. No-op if a rescan is already in flight.
    pub(crate) fn request_launcher_apps_refresh(&mut self) {
        if self.launcher.apps_rx.is_some() {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(crate::launcher::DesktopApp::load_system());
            crate::wake::wake();
        });
        self.launcher.apps_rx = Some(rx);
    }

    /// Apply a finished background app-list rescan, if one has arrived. Called
    /// when a worker wakes the loop; cheap `try_recv`, never blocks.
    pub(crate) fn poll_launcher_apps_refresh(&mut self, qh: &QueueHandle<Self>) {
        let Some(rx) = self.launcher.apps_rx.as_ref() else {
            return;
        };
        match rx.try_recv() {
            Ok(apps) => {
                self.launcher.apps_rx = None;
                self.launcher.state.apps = apps;
                self.list_start_programs();
                // The store knows which programs have a desktop entry.
                self.store.stale = true;
                self.store.rebuild(&self.launcher.state.apps);
                self.pin_bound_programs();
                self.warm_task_icons();
                // Windows may have found their program.
                if crate::bar_place::compact() {
                    self.draw_panel(qh, RepaintReason::Ipc);
                }
                // New app list → the old warm is stale. Cancel any in-flight
                // warm and re-request so the fresh apps get their icons.
                self.launcher.icons_warmed = false;
                self.launcher.icons_rx = None;
                if self.launcher.state.open || self.page_open() {
                    self.warm_launcher_icons();
                    self.draw_launcher(qh, RepaintReason::Ipc);
                    self.draw_pages(qh, RepaintReason::Ipc);
                }
            }
            Err(std::sync::mpsc::TryRecvError::Disconnected) => {
                self.launcher.apps_rx = None;
            }
            Err(std::sync::mpsc::TryRecvError::Empty) => {}
        }
    }
}
