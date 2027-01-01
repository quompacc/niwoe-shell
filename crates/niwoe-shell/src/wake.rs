//! Wakes the event loop when a background thread has a result ready.
//!
//! Workers send their result over a std channel and then call [`wake`]. The
//! ping source in the event loop collects every finished result at once, so
//! nothing polls the channels on a timer.

use std::sync::{Mutex, OnceLock};

use smithay_client_toolkit::reexports::calloop::ping::Ping;

static PING: OnceLock<Mutex<Ping>> = OnceLock::new();

/// Register the event loop's ping. Called once at startup.
pub(crate) fn install(ping: Ping) {
    let _ = PING.set(Mutex::new(ping));
}

/// Tell the event loop that a worker finished. Safe from any thread.
pub(crate) fn wake() {
    if let Some(ping) = PING.get() {
        if let Ok(ping) = ping.lock() {
            ping.ping();
        }
    }
}

/// Add the ping source that collects worker results when one finishes.
pub(crate) fn insert_source(
    event_loop: &mut smithay_client_toolkit::reexports::calloop::EventLoop<
        '_,
        crate::wayland::NiwoeShell,
    >,
    qh: wayland_client::QueueHandle<crate::wayland::NiwoeShell>,
) -> Result<(), Box<dyn std::error::Error>> {
    let (ping, source) = smithay_client_toolkit::reexports::calloop::ping::make_ping()?;
    install(ping);
    event_loop
        .handle()
        .insert_source(source, move |_, _, shell| shell.collect_worker_results(&qh))?;
    Ok(())
}

impl crate::wayland::NiwoeShell {
    /// Re-read a settings page's data if that page is on screen.
    pub(crate) fn refresh_settings_page_if_open(
        &mut self,
        category: crate::settings_view::SettingsCategory,
    ) {
        if self.page.settings.is_open() && self.settings.category == category {
            self.request_settings_refresh(category);
        }
    }

    /// Apply every finished background result. Each poll is a cheap
    /// `try_recv`, so collecting all of them on any wake costs nothing.
    fn collect_worker_results(&mut self, qh: &wayland_client::QueueHandle<Self>) {
        self.poll_launcher_apps_refresh(qh);
        self.poll_launcher_icons_warm(qh);
        self.poll_recent_files(qh);
        self.poll_settings_refresh(qh);
        self.poll_deck_mutations(qh);
        self.poll_network_read(qh);
        self.poll_weather(qh);
        self.show_wallpaper(qh);
        if crate::network::take_action_done() {
            self.refresh_settings_page_if_open(crate::settings_view::SettingsCategory::Network);
        }
        if let Some(news) = crate::bluetooth_pairing::take_news() {
            self.pairing_news(qh, news);
        }
        // News during a read waits for its end, which wakes again.
        let bluetooth = crate::settings_view::SettingsCategory::Bluetooth;
        if !self.settings.refresh_inflight.contains(&bluetooth)
            && crate::bluetooth::take_action_done()
        {
            if self.shared_popup.is_network() {
                self.request_settings_refresh(bluetooth);
            } else {
                self.refresh_settings_page_if_open(bluetooth);
            }
        }
        // While a slider is dragged the display is ahead of these news.
        let audio = crate::audio::take_changed().filter(|_| !self.turning_volume());
        if let Some(snapshot) = audio {
            let reason = crate::wayland::RepaintReason::Ipc;
            // Only what a person did is shown over the windows.
            let by_hand = !crate::audio::watch::is_rearranging();
            let turned = by_hand && snapshot.volume_differs(&self.audio.snapshot);
            let switched = by_hand && snapshot.microphone_switched(&self.audio.snapshot);
            self.audio.snapshot = snapshot;
            if turned {
                self.volume_changed_elsewhere(qh);
            } else if switched {
                self.microphone_switched(qh);
            }
            self.draw_panel(qh, reason);
            if self.shared_popup.is_network() {
                self.draw_network_popup(qh, reason);
            }
            if self.page.settings.is_open() {
                self.draw_settings(qh, crate::wayland::RepaintReason::Ipc);
            }
        }
        if let Some(path) = self.poll_wallpaper_picker() {
            let mode = self.appearance.wallpaper_mode;
            self.apply_wallpaper(qh, path, mode);
        }
        // The package service's news (one wake per burst); show it if visible.
        if crate::updates::take_ended() {
            // An update may have set the restart marker.
            self.deck_mutation.read_session();
            self.store_job_ended();
        }
        if crate::updates::take_changed() {
            self.settings.updates = crate::updates::view();
            // Its symbol comes and goes; an unchanged bar is not drawn.
            self.draw_panel(qh, crate::wayland::RepaintReason::Ipc);
            // The store's pages, and the Hub's store card with its count.
            // or the snapshots in the settings.
            let restore = self.page.settings.is_open()
                && self.settings.category == crate::settings_view::SettingsCategory::Restore;
            if self.page.store.is_open() || restore {
                self.draw_pages(qh, crate::wayland::RepaintReason::Ipc);
            }
            if self.hub_visible() {
                self.draw_launcher(qh, crate::wayland::RepaintReason::Ipc);
            }
        }
        self.poll_backup(qh);
        self.poll_store(qh);
        self.poll_clipboard(qh);
    }
}
