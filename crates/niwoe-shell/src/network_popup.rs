use niwoe_i18n::t;
use std::cell::{Cell, RefCell};

use niwoe_config::ThemeConfig;

use crate::{
    audio::AudioSnapshot,
    network::{NetworkState, WifiNetwork},
    popup_card::{
        draw_card_body, draw_card_title, draw_footer_link, PAD_X, ROW_HEIGHT,
        ROW_TEXT_BASELINE_OFFSET,
    },
    power_profile::PowerProfile,
    ui::tokens::{glass_dim_from_config, glass_foreground_from_config},
    Painter, Rect, TextRenderer, NETWORK_POPUP_HEIGHT, NETWORK_POPUP_WIDTH,
};

/// Which tab of the network popup is showing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkTab {
    Status,
    Wifi,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NetworkPopupHit {
    Card,
    SettingsLink,
    Tab(NetworkTab),
    /// A Wi-Fi list row; the index is into the popup's `wifi_networks` slice.
    WifiNetwork(usize),
    Quick(crate::quick_settings_popup::QuickSettingsHit),
}

pub struct NetworkPopupState<'a> {
    /// The session menu instead of the status menu.
    pub session: bool,
    pub network: &'a NetworkState,
    pub audio: &'a AudioSnapshot,
    pub bluetooth: &'a crate::bluetooth::BluetoothSnapshot,
    pub bluetooth_pending: bool,
    pub volume_preview: Option<u8>,
    pub audio_status: crate::deck_mutation::Status,
    pub power_status: crate::deck_mutation::Status,
    pub power_profile: Option<PowerProfile>,
    pub workspace_name: &'a str,
    pub armed: Option<&'a str>,
    pub can_suspend: bool,
    pub restart: Option<&'a crate::restart_required::RestartNeed>,
    pub active_tab: NetworkTab,
    pub wifi_networks: &'a [WifiNetwork],
    pub wifi_refresh_pending: bool,
}

/// Top of the tab strip, just under the title rule.
const TABS_Y: i32 = 38;
const TAB_H: i32 = 24;
/// Where tab content (status rows / Wi-Fi list) begins.
const CONTENT_TOP: i32 = 72;
/// Cap on Wi-Fi rows shown in the narrow popup (strongest-first); the rest are
/// reachable via the Settings network page.
const MAX_WIFI_ROWS: usize = 6;

thread_local! {
    static SETTINGS_LINK_RECT: Cell<Rect> = const { Cell::new(Rect { x: 0, y: 0, w: 0, h: 0 }) };
    static TAB_STATUS_RECT: Cell<Rect> = const { Cell::new(Rect { x: 0, y: 0, w: 0, h: 0 }) };
    static TAB_WIFI_RECT: Cell<Rect> = const { Cell::new(Rect { x: 0, y: 0, w: 0, h: 0 }) };
    static WIFI_ROW_RECTS: RefCell<Vec<Rect>> = const { RefCell::new(Vec::new()) };
    static QUICK_SETTINGS_ACTIVE: Cell<bool> = const { Cell::new(false) };
}

impl<'a> NetworkPopupState<'a> {
    fn quick_settings(&self) -> crate::quick_settings_popup::QuickSettingsState<'a> {
        crate::quick_settings_popup::QuickSettingsState {
            session: self.session,
            network: self.network,
            audio: self.audio,
            bluetooth: self.bluetooth,
            bluetooth_pending: self.bluetooth_pending,
            volume_preview: self.volume_preview,
            audio_status: self.audio_status,
            power_status: self.power_status,
            power_profile: self.power_profile,
            workspace_name: self.workspace_name,
            armed: self.armed,
            can_suspend: self.can_suspend,
            restart: self.restart,
        }
    }

    /// The card's height: the status menu fits its content, the Wi-Fi list
    /// uses the whole surface.
    pub fn card_height(&self) -> u32 {
        match self.active_tab {
            NetworkTab::Status => crate::quick_settings_popup::card_height(&self.quick_settings()),
            NetworkTab::Wifi => NETWORK_POPUP_HEIGHT,
        }
    }
}

pub fn draw_network_popup(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    state: &NetworkPopupState<'_>,
) {
    match state.active_tab {
        NetworkTab::Status => {
            QUICK_SETTINGS_ACTIVE.with(|active| active.set(true));
            // No stale Wi-Fi row hit targets while the status tab is shown.
            WIFI_ROW_RECTS.with(|r| r.borrow_mut().clear());
            crate::quick_settings_popup::draw(painter, font, theme, state.quick_settings());
        }
        NetworkTab::Wifi => {
            QUICK_SETTINGS_ACTIVE.with(|active| active.set(false));
            draw_card_body(painter, theme);
            draw_card_title(painter, font, theme, t!("Network"));
            draw_tabs(painter, font, theme, state.active_tab);
            draw_wifi_tab(
                painter,
                font,
                theme,
                state.wifi_networks,
                state.wifi_refresh_pending,
            );
            let link_rect = draw_footer_link(
                painter,
                font,
                theme,
                NETWORK_POPUP_HEIGHT as i32,
                t!("Network settings"),
            );
            SETTINGS_LINK_RECT.with(|r| r.set(link_rect));
        }
    }
}

fn draw_wifi_tab(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    wifi_networks: &[WifiNetwork],
    refresh_pending: bool,
) {
    let width = NETWORK_POPUP_WIDTH as i32;

    if wifi_networks.is_empty() {
        WIFI_ROW_RECTS.with(|r| r.borrow_mut().clear());
        painter.text_clipped(
            font,
            if refresh_pending {
                t!("Searching for Wi-Fi networks …")
            } else {
                t!("No Wi-Fi networks found")
            },
            PAD_X,
            CONTENT_TOP + ROW_TEXT_BASELINE_OFFSET,
            width - 2 * PAD_X,
            glass_dim_from_config(theme),
        );
        return;
    }

    let mut rects = Vec::with_capacity(MAX_WIFI_ROWS);
    for (i, net) in wifi_networks.iter().take(MAX_WIFI_ROWS).enumerate() {
        let row_y = CONTENT_TOP + i as i32 * ROW_HEIGHT;
        let baseline = row_y + ROW_TEXT_BASELINE_OFFSET;

        // Right: signal percent (dim).
        let signal_text = format!("{}%", net.signal.min(100));
        let signal_w = measure(font, &signal_text, 32);
        let signal_x = width - PAD_X - signal_w;
        painter.text_clipped(
            font,
            &signal_text,
            signal_x,
            baseline,
            signal_w,
            glass_dim_from_config(theme),
        );

        // Reserve separate symbol slots so long SSIDs cannot displace security.
        let size = niwoe_tokens::Controls::SYMBOL_SIZE;
        let gap = niwoe_tokens::Spacing::DEFAULT.sm;
        let icon_y = row_y + (ROW_HEIGHT - size as i32) / 2;
        let ssid_color = if net.in_use {
            theme.colors.accent
        } else {
            glass_foreground_from_config(theme)
        };
        if net.in_use {
            painter.symbol(
                niwoe_ui::effect::Symbol::Check,
                PAD_X,
                icon_y,
                ssid_color,
                size,
            );
        }
        let lock_x = signal_x - gap - size as i32;
        if net.secured {
            painter.symbol(
                niwoe_ui::effect::Symbol::Lock,
                lock_x,
                icon_y,
                glass_dim_from_config(theme),
                size,
            );
        }
        let ssid_x = PAD_X + size as i32 + gap;
        painter.text_clipped(
            font,
            &net.ssid,
            ssid_x,
            baseline,
            (lock_x - gap - ssid_x).max(0),
            ssid_color,
        );

        rects.push(Rect {
            x: 0,
            y: row_y,
            w: width,
            h: ROW_HEIGHT,
        });
    }
    WIFI_ROW_RECTS.with(|r| *r.borrow_mut() = rects);
}

fn draw_tabs(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    active_tab: NetworkTab,
) {
    let status_x = PAD_X;
    let status_w = draw_tab(
        painter,
        font,
        theme,
        t!("Status"),
        status_x,
        active_tab == NetworkTab::Status,
    );
    TAB_STATUS_RECT.with(|r| {
        r.set(Rect {
            x: status_x - 6,
            y: TABS_Y,
            w: status_w + 12,
            h: TAB_H,
        })
    });

    let wifi_x = status_x + status_w + 24;
    let wifi_w = draw_tab(
        painter,
        font,
        theme,
        t!("Wi-Fi"),
        wifi_x,
        active_tab == NetworkTab::Wifi,
    );
    TAB_WIFI_RECT.with(|r| {
        r.set(Rect {
            x: wifi_x - 6,
            y: TABS_Y,
            w: wifi_w + 12,
            h: TAB_H,
        })
    });
}

/// Draw a single tab label and (when active) a short accent underline; returns
/// the measured label width so the caller can place the next tab.
fn draw_tab(
    painter: &mut Painter<'_>,
    font: &RefCell<Option<TextRenderer>>,
    theme: &ThemeConfig,
    label: &str,
    x: i32,
    active: bool,
) -> i32 {
    let color = if active {
        glass_foreground_from_config(theme)
    } else {
        glass_dim_from_config(theme)
    };
    let w = measure(font, label, label.chars().count() as i32 * 8);
    painter.text_clipped(font, label, x, TABS_Y + 16, w, color);
    if active {
        painter.rect(
            Rect {
                x,
                y: TABS_Y + TAB_H - 3,
                w,
                h: 2,
            },
            theme.colors.accent,
        );
    }
    w
}

pub(crate) fn measure(font: &RefCell<Option<TextRenderer>>, text: &str, fallback: i32) -> i32 {
    font.borrow_mut()
        .as_mut()
        .map(|r| r.measure_text(text))
        .unwrap_or(fallback)
}

pub fn popup_hit_test(width: u32, height: u32, x: f64, y: f64) -> Option<NetworkPopupHit> {
    let bounds = Rect {
        x: 0,
        y: 0,
        w: width as i32,
        h: height as i32,
    };
    if !bounds.contains(x, y) {
        return None;
    }
    if QUICK_SETTINGS_ACTIVE.with(Cell::get) {
        return crate::quick_settings_popup::hit_test(width, height, x, y)
            .map(NetworkPopupHit::Quick);
    }
    if TAB_STATUS_RECT.with(|r| r.get()).contains(x, y) {
        return Some(NetworkPopupHit::Tab(NetworkTab::Status));
    }
    if TAB_WIFI_RECT.with(|r| r.get()).contains(x, y) {
        return Some(NetworkPopupHit::Tab(NetworkTab::Wifi));
    }
    if let Some(idx) =
        WIFI_ROW_RECTS.with(|r| r.borrow().iter().position(|rect| rect.contains(x, y)))
    {
        return Some(NetworkPopupHit::WifiNetwork(idx));
    }
    let link = SETTINGS_LINK_RECT.with(|r| r.get());
    if link.w > 0 && link.h > 0 && link.contains(x, y) {
        return Some(NetworkPopupHit::SettingsLink);
    }
    Some(NetworkPopupHit::Card)
}

#[cfg(test)]
mod tests {
    use super::{
        draw_network_popup, popup_hit_test, NetworkPopupHit, NetworkPopupState, NetworkTab,
    };
    use crate::{
        audio::AudioSnapshot,
        network::{NetworkState, WifiNetwork},
    };

    fn render(active_tab: NetworkTab, nets: &[WifiNetwork]) {
        let width = crate::NETWORK_POPUP_WIDTH as i32;
        let height = crate::NETWORK_POPUP_HEIGHT as i32;
        let mut surface = vec![0_u8; (width * height * 4) as usize];
        let mut painter = crate::Painter::new(&mut surface, width, height);
        let theme = niwoe_config::ThemeConfig::default();
        let font = std::cell::RefCell::new(None);
        draw_network_popup(
            &mut painter,
            &font,
            &theme,
            &NetworkPopupState {
                network: &NetworkState::Offline,
                audio: &AudioSnapshot::unavailable(),
                bluetooth: &crate::bluetooth::BluetoothSnapshot::default(),
                bluetooth_pending: false,
                volume_preview: None,
                audio_status: crate::deck_mutation::Status::Idle,
                power_status: crate::deck_mutation::Status::Idle,
                power_profile: None,
                workspace_name: "Arbeitsbereich 1",
                armed: None,
                session: false,
                can_suspend: true,
                restart: None,
                active_tab,
                wifi_networks: nets,
                wifi_refresh_pending: false,
            },
        );
    }

    fn net(ssid: &str, signal: u8, secured: bool, in_use: bool) -> WifiNetwork {
        WifiNetwork {
            ssid: ssid.to_string(),
            signal,
            secured,
            in_use,
            bssid: String::new(),
        }
    }

    #[test]
    fn popup_hit_detection_reports_inside_and_outside() {
        render(NetworkTab::Status, &[]);
        let w = crate::NETWORK_POPUP_WIDTH;
        let h = crate::NETWORK_POPUP_HEIGHT;
        assert!(matches!(
            popup_hit_test(w, h, 5.0, 5.0),
            Some(NetworkPopupHit::Quick(
                crate::quick_settings_popup::QuickSettingsHit::Card
            ))
        ));
        assert_eq!(popup_hit_test(w, h, -1.0, 5.0), None);
        assert_eq!(popup_hit_test(w, h, 1000.0, 5.0), None);
    }

    #[test]
    fn popup_hit_test_returns_settings_link_in_network_detail_footer() {
        render(NetworkTab::Wifi, &[]);
        let h = crate::NETWORK_POPUP_HEIGHT;
        let probe_x = (crate::NETWORK_POPUP_WIDTH as f64) - 30.0;
        let probe_y = (h as f64) - 18.0;
        assert_eq!(
            popup_hit_test(crate::NETWORK_POPUP_WIDTH, h, probe_x, probe_y),
            Some(NetworkPopupHit::SettingsLink)
        );
    }

    #[test]
    fn tabs_are_hit_testable() {
        render(NetworkTab::Wifi, &[]);
        let w = crate::NETWORK_POPUP_WIDTH;
        let h = crate::NETWORK_POPUP_HEIGHT;
        // The Status tab sits at the left of the tab strip; the WLAN tab to its
        // right. Probe both at the strip's vertical centre.
        assert_eq!(
            popup_hit_test(w, h, 24.0, 48.0),
            Some(NetworkPopupHit::Tab(NetworkTab::Status))
        );
        assert_eq!(
            popup_hit_test(w, h, 95.0, 48.0),
            Some(NetworkPopupHit::Tab(NetworkTab::Wifi))
        );
    }

    #[test]
    fn wifi_rows_hit_test_to_their_index() {
        let nets = [
            net("HomeNet", 80, true, true),
            net("Cafe", 60, false, false),
            net("Office", 40, true, false),
        ];
        render(NetworkTab::Wifi, &nets);
        let w = crate::NETWORK_POPUP_WIDTH;
        let h = crate::NETWORK_POPUP_HEIGHT;
        // First row.
        assert_eq!(
            popup_hit_test(w, h, 40.0, 80.0),
            Some(NetworkPopupHit::WifiNetwork(0))
        );
        // Second row, one ROW_HEIGHT lower.
        assert_eq!(
            popup_hit_test(w, h, 40.0, 80.0 + crate::popup_card::ROW_HEIGHT as f64),
            Some(NetworkPopupHit::WifiNetwork(1))
        );
    }

    #[test]
    fn switching_to_status_tab_clears_wifi_row_targets() {
        let nets = [net("HomeNet", 80, true, true)];
        render(NetworkTab::Wifi, &nets);
        // Re-render on the status tab: the previous Wi-Fi row must no longer
        // register as a network hit.
        render(NetworkTab::Status, &nets);
        let w = crate::NETWORK_POPUP_WIDTH;
        let h = crate::NETWORK_POPUP_HEIGHT;
        assert!(!matches!(
            popup_hit_test(w, h, 40.0, 80.0),
            Some(NetworkPopupHit::WifiNetwork(_))
        ));
    }
}
