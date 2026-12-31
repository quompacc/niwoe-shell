//! The side panel in the running session: opening it, the pointer and the
//! keys on it, and what its buttons do.

use niwoe_i18n::t;
use smithay_client_toolkit::seat::{
    keyboard::Keysym,
    pointer::{PointerEvent, PointerEventKind},
};
use smithay_client_toolkit::shell::wlr_layer::KeyboardInteractivity;
use wayland_client::QueueHandle;

use crate::audio::Flow;
use crate::card_parts::Direction;
use crate::deck_mutation::AudioChange;
use crate::settings_view::SettingsCategory;
use crate::side_panel::{Page, PanelHit};
use crate::wayland::{CommitReason, NiwoeShell, RepaintReason};

const LEFT_BUTTON: u32 = 0x110;
/// One press of an arrow key on the slider.
const VOLUME_STEP: u8 = 5;

impl NiwoeShell {
    pub(crate) fn side_panel_open(&self) -> bool {
        self.shared_popup.is_network() && !self.bar.session_menu
    }

    /// The panel opens: its place on the shared layer. The height is the
    /// monitor's beside the bar, so it is drawn once niri has said it.
    pub(crate) fn place_side_panel(&mut self) {
        let layer = &self.surfaces.network.layer;
        crate::bar_place::side_panel(layer);
        layer.set_exclusive_zone(0);
        layer.set_size(niwoe_tokens::SidePanel::DEFAULT.width as u32, 0);
        layer.set_keyboard_interactivity(KeyboardInteractivity::Exclusive);
    }

    /// Opening the panel reads the notifications: the toasts give way.
    pub(crate) fn side_panel_opened(&mut self, qh: &QueueHandle<Self>) {
        self.side.reset();
        self.notifications.center.open_history();
        self.refresh_notifications(qh, RepaintReason::Pointer);
    }

    fn redraw_side_panel(&mut self, qh: &QueueHandle<Self>, reason: RepaintReason) {
        if self.side_panel_open() {
            self.draw_network_popup(qh, reason);
        }
    }

    pub(crate) fn side_panel_pointer(&mut self, qh: &QueueHandle<Self>, event: &PointerEvent) {
        let (x, y) = event.position;
        let dragged = self.audio.quick_settings_volume_pending;
        match event.kind {
            PointerEventKind::Motion { .. } if dragged.is_some() => {
                let volume = self.side.volume_at(x);
                if let Some(volume) = volume.filter(|volume| dragged != Some(*volume)) {
                    self.preview_quick_settings_volume(qh, volume);
                }
            }
            PointerEventKind::Release {
                button: LEFT_BUTTON,
                ..
            } if dragged.is_some() => self.drop_quick_settings_volume(qh),
            PointerEventKind::Press {
                button: LEFT_BUTTON,
                ..
            } => match self.side.at(x, y) {
                Some(PanelHit::Volume) => {
                    if let Some(volume) = self.side.volume_at(x) {
                        self.preview_quick_settings_volume(qh, volume);
                    }
                }
                Some(hit) => self.side_panel_action(qh, hit),
                None => {}
            },
            PointerEventKind::Enter { .. } | PointerEventKind::Motion { .. } => {
                let over = self.side.at(x, y);
                self.hover_side_panel(qh, over);
            }
            PointerEventKind::Leave { .. } => self.hover_side_panel(qh, None),
            PointerEventKind::Axis { vertical, .. } => {
                let way = if vertical.discrete != 0 {
                    f64::from(vertical.discrete)
                } else {
                    vertical.absolute
                };
                if way != 0.0 && self.side.scroll_notes(way > 0.0) {
                    self.redraw_side_panel(qh, RepaintReason::Pointer);
                }
            }
            _ => {}
        }
    }

    fn hover_side_panel(&mut self, qh: &QueueHandle<Self>, over: Option<PanelHit>) {
        if self.side.hover != over {
            self.side.hover = over;
            self.redraw_side_panel(qh, RepaintReason::Pointer);
        }
    }

    /// Tab walks the panel in reading order, the arrows go to what is drawn
    /// next; on the slider, Left and Right change the volume. Enter and
    /// Space press. Below the last entry the notifications move on.
    pub(crate) fn side_panel_key(&mut self, qh: &QueueHandle<Self>, key: Keysym) {
        let on_volume = self.side.focus == Some(PanelHit::Volume);
        match key {
            Keysym::Escape => {
                if !self.side.step_back() {
                    self.close_network_popup(CommitReason::Input);
                    self.draw_panel(qh, RepaintReason::Keyboard);
                    return;
                }
            }
            Keysym::Tab => self.side.focus_next(false),
            Keysym::ISO_Left_Tab => self.side.focus_next(true),
            Keysym::Left | Keysym::Right if on_volume => {
                self.step_panel_volume(key == Keysym::Right);
            }
            Keysym::Left => _ = self.side.focus_towards(Direction::Left),
            Keysym::Right => _ = self.side.focus_towards(Direction::Right),
            Keysym::Up => {
                let noted = matches!(self.side.focus, Some(PanelHit::Note(_)));
                if !(noted && self.side.scroll_notes(false)) {
                    self.side.focus_towards(Direction::Up);
                }
            }
            Keysym::Down => {
                if !self.side.focus_towards(Direction::Down) {
                    self.side.scroll_notes(true);
                }
            }
            Keysym::Page_Up => _ = self.side.scroll_notes(false),
            Keysym::Page_Down => _ = self.side.scroll_notes(true),
            Keysym::Return | Keysym::KP_Enter | Keysym::space => match self.side.focus {
                Some(PanelHit::Volume) => {}
                Some(hit) => self.side_panel_action(qh, hit),
                None => self.side.focus_next(false),
            },
            _ => return,
        }
        self.redraw_side_panel(qh, RepaintReason::Keyboard);
    }

    fn step_panel_volume(&mut self, up: bool) {
        let device = self.audio.snapshot.default_output.as_ref();
        let Some(shown) = device.and_then(|device| device.volume_percent) else {
            return;
        };
        let volume = self
            .deck_mutation
            .requested_volume(Flow::Out)
            .unwrap_or(shown);
        let next = if up {
            volume.saturating_add(VOLUME_STEP).min(100)
        } else {
            volume.saturating_sub(VOLUME_STEP)
        };
        self.turn_volume(Flow::Out, next);
    }

    fn side_panel_action(&mut self, qh: &QueueHandle<Self>, hit: PanelHit) {
        match hit {
            // Dragged with the pointer, stepped with the keys.
            PanelHit::Volume => {}
            PanelHit::Settings => {
                return self.open_settings_category(qh, SettingsCategory::SystemOverview);
            }
            PanelHit::PageSettings => {
                let category = match self.side.page {
                    Page::Bluetooth => SettingsCategory::Bluetooth,
                    Page::Network | Page::Home => SettingsCategory::Network,
                };
                return self.open_settings_category(qh, category);
            }
            PanelHit::Back => self.side.show(Page::Home),
            PanelHit::Open(page) => {
                self.side.show(page);
                self.request_settings_refresh(match page {
                    Page::Bluetooth => SettingsCategory::Bluetooth,
                    Page::Network | Page::Home => SettingsCategory::Network,
                });
            }
            PanelHit::BluetoothPower => {
                let on = !self.network.bluetooth.powered;
                crate::bluetooth::set_power(on);
                self.network.bluetooth.powered = on;
                self.network.bluetooth.scanning &= on;
            }
            PanelHit::Search => {
                crate::bluetooth::start_scan();
                self.network.bluetooth.scanning = true;
            }
            PanelHit::Device(index) => self.change_device(index),
            PanelHit::Wifi(index) => self.connect_wifi_from_popup(qh, index),
            PanelHit::DarkMode => {
                self.apply_theme(qh, self.look().other_side().name());
            }
            PanelHit::DoNotDisturb => {
                let on = !self.notifications.center.dnd();
                self.notifications.center.set_dnd(on);
                self.draw_panel(qh, RepaintReason::Pointer);
            }
            PanelHit::Screenshot => {
                // The panel goes first: it is not meant to be in the picture.
                self.close_network_popup(CommitReason::Input);
                self.draw_panel(qh, RepaintReason::Pointer);
                if let Err(error) = self.screenshot(niwoe_ctl::screenshot::Start::Area) {
                    self.shell_notice(qh, (t!("Screenshot not possible"), &error));
                }
                return;
            }
            PanelHit::PowerProfile => {
                if let Some(current) = self.power.profile {
                    self.deck_mutation.power(current.next());
                }
            }
            PanelHit::Mute(flow) => {
                let device = self.audio.snapshot.default_of(flow);
                let muted = device.is_some_and(|device| device.muted);
                self.start_deck_audio(flow, AudioChange::Mute(!muted));
            }
            PanelHit::Devices(flow) => {
                self.side.list = (self.side.list != Some(flow)).then_some(flow);
            }
            PanelHit::Use(id) => {
                let flow = self.side.list.take().unwrap_or(Flow::Out);
                self.side.focus = self.side.focus.and(Some(PanelHit::Devices(flow)));
                crate::audio::change_in_background(move || crate::audio::set_default_device(id));
            }
            PanelHit::ClearNotes => {
                self.notifications.center.clear();
                self.refresh_notifications(qh, RepaintReason::Pointer);
            }
            PanelHit::Note(note) => self.notification_action(qh, note),
        }
        self.redraw_side_panel(qh, RepaintReason::Pointer);
    }

    /// The look in use; an old or unknown name counts as NIWOE's dark one.
    pub(crate) fn look(&self) -> niwoe_tokens::Look {
        niwoe_tokens::Look::named(&self.appearance.theme_name).unwrap_or(niwoe_tokens::Look::DARK)
    }

    pub(crate) fn dark_mode(&self) -> bool {
        !self.look().light
    }

    /// Connect, disconnect or pair the device in this place of the list. The
    /// answer comes from BlueZ (`bluetooth_watch`).
    fn change_device(&mut self, index: usize) {
        let Some(device) = self.network.bluetooth.devices.get(index) else {
            return;
        };
        if device.connected {
            crate::bluetooth::disconnect_device(&device.address);
        } else if device.paired {
            crate::bluetooth::connect_device(&device.address);
        } else {
            crate::bluetooth::pair_device(&device.address);
        }
        self.side.busy = Some(device.address.clone());
    }
}
