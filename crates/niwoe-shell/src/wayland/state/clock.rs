//! The page "Time and weather" and the event loop: clicks, typing, and changes
//! of the system on their worker.

use smithay_client_toolkit::seat::keyboard::Keysym;

use super::*;
use crate::clock_settings::{Action, Change, ClockState, Edit, Search};
use crate::settings_view::SettingsCategory;

impl NiwoeShell {
    pub(crate) fn clock_action(&mut self, qh: &QueueHandle<Self>, action: Action) {
        self.page.settings.nav.widget_focus = None;
        let mut style = self.appearance.clock;
        match action {
            Action::TwelveHours(on) => style.twelve_hours = on,
            Action::PanelDate(date) => style.panel_date = date,
            Action::Network(on) => self.change_clock(Change::Network(on)),
            Action::EditZone => self.settings.clock_edit = Some(Edit::zone()),
            Action::EditTime => self.settings.clock_edit = Some(Edit::time()),
            Action::Weather(on) => {
                let mut choice = self.weather.choice.clone();
                choice.on = on;
                // Without a place there is nothing to ask for.
                let search = on && choice.place.is_none();
                self.settings.clock_edit = search.then(Edit::place);
                self.choose_weather(qh, choice);
            }
            Action::EditPlace => self.settings.clock_edit = Some(Edit::place()),
            Action::Found(index) => {
                self.take_zone(index);
                self.take_place(qh, index);
            }
            Action::Save => self.save_clock_edit(qh),
            Action::Cancel => self.settings.clock_edit = None,
        }
        if style != self.appearance.clock {
            self.appearance.clock = style;
            niwoe_config::NiwoeConfig::save_clock(style);
            niwoe_sys::local_time::set_twelve_hours(style.twelve_hours);
            self.show_clock_again(qh);
        }
        self.draw_settings(qh, RepaintReason::Pointer);
    }

    /// The panel's clock after its style, the zone or the time changed.
    pub(crate) fn show_clock_again(&mut self, qh: &QueueHandle<Self>) {
        niwoe_sys::local_time::refresh_zone();
        self.bar.last_clock = crate::wayland::time::formatted_time(self.appearance.clock);
        self.draw_panel(qh, RepaintReason::Clock);
    }

    fn on_clock_page(&self) -> bool {
        self.page.settings.is_open()
            && self.effective_settings_category() == SettingsCategory::Clock
    }

    /// Another minute: the open page shows it, and whether the network has
    /// set the clock by now.
    pub(crate) fn tick_clock_page(&mut self, qh: &QueueHandle<Self>) {
        if self.on_clock_page() {
            self.request_settings_refresh(SettingsCategory::Clock);
            self.draw_settings(qh, RepaintReason::Clock);
        }
    }

    /// Whether the page takes the keys.
    pub(crate) fn typing_clock(&self) -> bool {
        self.settings.clock_edit.is_some() && self.on_clock_page()
    }

    pub(crate) fn clock_edit_key(&mut self, qh: &QueueHandle<Self>, keysym: Keysym) {
        let zones = match &self.settings.clock_state {
            ClockState::Ready(system) => system.zones.as_slice(),
            ClockState::Loading => &[],
        };
        match (keysym, self.settings.clock_edit.as_mut()) {
            (Keysym::Return | Keysym::KP_Enter, _) => self.save_clock_edit(qh),
            (Keysym::Escape, _) => self.settings.clock_edit = None,
            (Keysym::BackSpace, Some(edit)) => edit.alter(zones, |typed| {
                typed.pop();
            }),
            (_, Some(edit)) => {
                if let Some(c) = keysym.key_char() {
                    edit.push(zones, c);
                }
            }
            _ => {}
        }
        self.draw_settings(qh, RepaintReason::Keyboard);
    }

    fn save_clock_edit(&mut self, qh: &QueueHandle<Self>) {
        match &self.settings.clock_edit {
            Some(Edit::Place {
                search: Search::Found(_),
                ..
            }) => return self.take_place(qh, 0),
            Some(Edit::Place { .. }) => return self.search_place(),
            _ => {}
        }
        let ClockState::Ready(system) = &self.settings.clock_state else {
            return;
        };
        let edit = self.settings.clock_edit.as_mut();
        if let Some(change) = edit.and_then(|edit| edit.change(&system.zones)) {
            self.change_clock(change);
        }
    }

    fn take_zone(&mut self, index: usize) {
        let (ClockState::Ready(system), Some(Edit::Zone { found, .. })) =
            (&self.settings.clock_state, &self.settings.clock_edit)
        else {
            return;
        };
        let zone = found.get(index).and_then(|at| system.zones.get(*at));
        if let Some(zone) = zone.map(|zone| zone.id.clone()) {
            self.change_clock(Change::Zone(zone));
        }
    }

    /// One change at a time: a second password dialog would only confuse.
    fn change_clock(&mut self, change: Change) {
        if self
            .settings
            .refresh_inflight
            .insert(SettingsCategory::Clock)
        {
            self.settings.clock_edit = None;
            let tx = self.settings.refresh_tx.clone();
            crate::settings_refresh::spawn_clock_change(change, tx);
        }
    }

    pub(crate) fn take_clock_state(&mut self, qh: &QueueHandle<Self>, new: ClockState) {
        // The search goes on in the new list, which is the same one.
        self.settings.clock_state = new;
        self.show_clock_again(qh);
    }
}
