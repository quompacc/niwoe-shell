//! The weather and the event loop: when it is asked for, its button in the
//! bar and its card.

use smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity;

use super::*;
use crate::bar_place::Along;
use crate::clock_settings::{Edit, Search};
use crate::settings_view::SettingsCategory;
use crate::weather::{card, News};
use niwoe_sys::local_time;

impl NiwoeShell {
    /// Ask for a report when one is due and there is a net.
    pub(crate) fn ask_weather(&mut self) {
        let state = self.network.controller.state();
        if matches!(state, crate::network::NetworkState::Connected { .. }) {
            self.weather.ask(local_time::unix_now());
        }
    }

    pub(crate) fn weather_in_bar(&self) -> Option<(niwoe_ui::effect::Symbol, String)> {
        self.weather.in_bar(local_time::unix_now())
    }

    /// What the workers brought.
    pub(crate) fn poll_weather(&mut self, qh: &QueueHandle<Self>) {
        while let Some(news) = self.weather.news() {
            match news {
                News::Report(place, report) => {
                    let words = local_time::now().map(|t| local_time::clock(t.3, t.4));
                    let now = (local_time::unix_now(), words.unwrap_or_default());
                    if !self.weather.take(&place, report, now) {
                        self.ask_weather();
                    }
                    self.draw_panel(qh, RepaintReason::Ipc);
                    self.draw_weather(RepaintReason::Ipc);
                }
                News::Places(asked, found) => {
                    if let Some(Edit::Place { typed, search }) = &mut self.settings.clock_edit {
                        if *typed == asked {
                            *search = found.map_or(Search::Failed, Search::Found);
                            self.draw_settings(qh, RepaintReason::Ipc);
                        }
                    }
                }
            }
        }
    }

    pub(crate) fn choose_weather(&mut self, qh: &QueueHandle<Self>, choice: niwoe_config::Weather) {
        niwoe_config::NiwoeConfig::save_weather(&choice);
        self.weather.choose(choice);
        self.ask_weather();
        self.close_weather(CommitReason::Input);
        self.draw_panel(qh, RepaintReason::Pointer);
    }

    pub(super) fn toggle_weather(&mut self, qh: &QueueHandle<Self>) {
        if !self.close_weather(CommitReason::Input) {
            self.open_weather();
        }
        self.draw_panel(qh, RepaintReason::Pointer);
        self.draw_weather(RepaintReason::Pointer);
    }

    /// Over its button, as the menu of a program is.
    fn open_weather(&mut self) {
        self.close_shared_popup(CommitReason::Input);
        self.place_popup(Popup::Shared);
        let button = self.popup_screen().and_then(|screen| {
            let mut zones = screen.clicks.iter();
            let zone = zones.find(|zone| matches!(zone.action, ClickAction::ToggleWeather))?;
            Some((zone.rect.x, screen.panel.width as i32))
        });
        let (x, width) = button.unwrap_or_default();
        let gap = niwoe_tokens::Taskbar::DEFAULT.edge_gap;
        let left = x.clamp(gap, (width - card::SIZE.0 as i32 - gap).max(gap));
        let along = Along::Left(left - crate::POPUP_SHADOW_PAD);
        self.shared_popup = SharedPopup::Weather(along);
        self.place_weather(along);
        let layer = &self.surfaces.network.layer;
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
        if !self.surfaces.network.configured {
            layer.commit();
        }
    }

    /// The card's place and size; sent before its map and with a configure.
    pub(crate) fn place_weather(&mut self, along: Along) {
        let layer = &self.surfaces.network.layer;
        crate::bar_place::popup(layer, along);
        layer.set_exclusive_zone(0);
        layer.set_size(
            crate::popup_surface_w(card::SIZE.0),
            crate::popup_surface_h(card::SIZE.1),
        );
    }

    /// True when it was open.
    pub(crate) fn close_weather(&mut self, reason: CommitReason) -> bool {
        if !self.shared_popup.is_weather() {
            return false;
        }
        self.shared_popup = SharedPopup::None;
        let layer = &self.surfaces.network.layer;
        layer.set_keyboard_interactivity(KeyboardInteractivity::OnDemand);
        self.unmap_network_popup(reason);
        true
    }

    /// A press on the card: only the line that names the source does
    /// something.
    pub(crate) fn weather_pressed(&mut self, (x, y): (f64, f64)) {
        if card::on_source(x, y) {
            let mut command = std::process::Command::new("xdg-open");
            command.arg(crate::weather::SOURCE);
            crate::spawn::detached_logged(command, "xdg-open");
            self.close_weather(CommitReason::Input);
        }
    }

    /// Look for the place typed on the page "Time and weather".
    pub(crate) fn search_place(&mut self) {
        if let Some(Edit::Place { typed, search }) = &mut self.settings.clock_edit {
            if !typed.trim().is_empty() {
                *search = Search::Asking;
                self.weather.search(typed.clone());
            }
        }
    }

    /// One of the places found.
    pub(crate) fn take_place(&mut self, qh: &QueueHandle<Self>, index: usize) {
        let Some(Edit::Place {
            search: Search::Found(found),
            ..
        }) = &self.settings.clock_edit
        else {
            return;
        };
        if let Some(place) = found.get(index).map(|found| found.place.clone()) {
            self.settings.clock_edit = None;
            let choice = niwoe_config::Weather {
                on: true,
                place: Some(place),
            };
            self.choose_weather(qh, choice);
            self.request_settings_refresh(SettingsCategory::Clock);
        }
    }
}
