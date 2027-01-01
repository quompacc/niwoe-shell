//! The pages behind the network and the Bluetooth tile.

use niwoe_i18n::t;
use niwoe_tokens::QuickSettings;
use niwoe_ui::{
    effect::{measure_text, paint_button_ground, truncate_to_fit, Symbol},
    paint::Rect as UiRect,
};

use super::{home, PanelHit, PanelUi, Pen, View, P};
use crate::{
    bluetooth::BluetoothDevice,
    card_parts::{icon_box, rect, status_icon, tile, two_lines, BODY, CAPTION, TILE_RADIUS},
    glass_kit::{draw_symbol, fill, text_at},
    network::NetworkState,
    panel_view::status_symbols::Symbol as StatusSymbol,
};

const Q: QuickSettings = QuickSettings::DEFAULT;

/// The way back with the page's name, and to its settings. Returns where
/// the content starts and how low it may reach.
fn frame(pen: &mut Pen<'_, '_>, area: UiRect, name: &str, ui: &mut PanelUi) -> (i32, i32) {
    let head = rect(area.x, area.y, area.width, P.header_height);
    let y = head.y + (head.height - P.button_size) / 2;
    let back = rect(area.x, y, P.button_size, P.button_size);
    home::square_button(pen, back, Symbol::ChevronLeft, PanelHit::Back, ui);
    home::title(pen, head, back.x + back.width + P.gap, name);
    let gear = rect(
        area.x + area.width - P.button_size,
        y,
        P.button_size,
        P.button_size,
    );
    home::square_button(pen, gear, Symbol::Settings, PanelHit::PageSettings, ui);
    (head.y + head.height, area.y + area.height - P.padding)
}

/// A line that says why there is no list.
fn note(pen: &mut Pen<'_, '_>, area: UiRect, y: i32, text: &str) {
    let line = rect(area.x, y, area.width, P.row_height);
    let text = truncate_to_fit(text, area.width, CAPTION);
    let x = area.x + (area.width - measure_text(&text, CAPTION).0) / 2;
    text_at(pen.pm, &text, x, line, CAPTION, pen.ink.dim);
}

pub(super) fn network(pen: &mut Pen<'_, '_>, area: UiRect, view: &View<'_>, ui: &mut PanelUi) {
    let (y, bottom) = frame(pen, area, t!("Network"), ui);
    let (x, w) = (area.x, area.width);
    let (kind, state, symbol, on) = home::network_state(view.network);
    let row = rect(x, y, w, P.row_height);
    fill(pen.pm, row, pen.ink.fill, TILE_RADIUS);
    let icon = icon_box(pen.pm, &pen.ink, row, on);
    let color = if on { pen.ink.accent } else { pen.ink.dim };
    status_icon(pen.pm, symbol, icon, color);
    let name = match view.network {
        NetworkState::Connected {
            connection_name, ..
        } if !connection_name.is_empty() => connection_name,
        _ => kind,
    };
    let text_x = icon.x + icon.width + Q.tile_padding;
    let room = x + w - Q.tile_padding - text_x;
    two_lines(pen.pm, &pen.ink, text_x, row, room, (name, state));

    let mut y = row.y + row.height + P.section_gap;
    if view.wifi.is_empty() {
        // On a cable without Wi-Fi around there is nothing to miss.
        if view.wifi_pending {
            note(pen, area, y, t!("Searching for Wi-Fi networks …"));
        } else if !on {
            note(pen, area, y, t!("No Wi-Fi networks found"));
        }
        return;
    }
    let size = Q.icon_size;
    for (index, net) in view.wifi.iter().enumerate() {
        let row = rect(x, y, w, P.output_height);
        if row.y + row.height > bottom {
            break;
        }
        let target = PanelHit::Wifi(index);
        let ink = &pen.ink;
        if ui.hovered(target) {
            fill(pen.pm, row, ink.fill, TILE_RADIUS);
        }
        let icon_y = row.y + (row.height - size) / 2;
        if net.in_use {
            let x = x + P.gap;
            draw_symbol(pen.pm, Symbol::Check, x, icon_y, size, ink.accent);
        }
        let signal = format!("{} %", net.signal.min(100));
        let signal_x = x + w - P.gap - measure_text(&signal, CAPTION).0;
        text_at(pen.pm, &signal, signal_x, row, CAPTION, ink.dim);
        // The lock keeps its place whatever the signal's width.
        let lock_x = x + w - P.value_width - size;
        if net.secured {
            draw_symbol(pen.pm, Symbol::Lock, lock_x, icon_y, size, ink.dim);
        }
        let name_x = x + P.gap + size + P.gap;
        let name = truncate_to_fit(&net.ssid, lock_x - P.gap - name_x, BODY);
        let color = if net.in_use { ink.accent } else { ink.text };
        text_at(pen.pm, &name, name_x, row, BODY, color);
        ui.push(row, target);
        y += row.height;
    }
}

/// What a device is and what its button does.
fn device_state(device: &BluetoothDevice, busy: bool) -> (String, Option<&'static str>) {
    if busy {
        return (t!("Changing …").to_string(), None);
    }
    match (device.connected, device.paired, device.battery) {
        (true, _, Some(percent)) => (
            t!("Connected · battery {percent} %", percent = percent),
            Some(t!("Disconnect")),
        ),
        (true, _, None) => (t!("Connected").to_string(), Some(t!("Disconnect"))),
        (false, true, _) => (t!("Paired").to_string(), Some(t!("Connect"))),
        (false, false, _) => (t!("New device").to_string(), Some(t!("Pair"))),
    }
}

pub(super) fn bluetooth(pen: &mut Pen<'_, '_>, area: UiRect, view: &View<'_>, ui: &mut PanelUi) {
    let (y, bottom) = frame(pen, area, t!("Bluetooth"), ui);
    let (x, w) = (area.x, area.width);
    let on = view.bluetooth.powered;
    let row = rect(x, y, w, P.output_height);
    tile(pen.pm, &pen.ink, row, false);
    let text_x = x + Q.tile_padding;
    text_at(pen.pm, t!("Bluetooth"), text_x, row, BODY, pen.ink.text);
    crate::notification_view::switch(pen.pm, row, on, &pen.theme);
    ui.push(row, PanelHit::BluetoothPower);
    let mut y = row.y + row.height + P.section_gap;
    if !on {
        note(pen, area, y, t!("Bluetooth is off"));
        return;
    }
    let bottom = bottom - P.output_height - P.gap;
    let devices = &view.bluetooth.devices;
    if devices.is_empty() {
        note(pen, area, y, t!("No devices available"));
        y += P.row_height + P.gap;
    }
    for (index, device) in devices.iter().enumerate() {
        let row = rect(x, y, w, P.row_height);
        if row.y + row.height > bottom {
            break;
        }
        let ink = &pen.ink;
        fill(pen.pm, row, ink.fill, TILE_RADIUS);
        let icon = icon_box(pen.pm, ink, row, device.connected);
        let color = if device.connected {
            ink.accent
        } else {
            ink.text
        };
        status_icon(pen.pm, StatusSymbol::Bluetooth, icon, color);
        let busy = ui.busy.as_deref() == Some(device.address.as_str());
        let (state, action) = device_state(device, busy);
        let mut end = row.x + row.width - Q.tile_padding;
        if let Some(action) = action {
            let width = measure_text(action, BODY).0 + 2 * P.action_padding;
            let button = rect(
                end - width,
                row.y + (row.height - P.action_height) / 2,
                width,
                P.action_height,
            );
            push_button(pen, button, action, PanelHit::Device(index), ui);
            end = button.x - P.gap;
        }
        let text_x = icon.x + icon.width + Q.tile_padding;
        let name = if device.name.is_empty() {
            &device.address
        } else {
            &device.name
        };
        two_lines(pen.pm, &pen.ink, text_x, row, end - text_x, (name, &state));
        y += row.height + P.gap;
    }
    let button = rect(x, y, w, niwoe_tokens::Controls::BUTTON);
    if view.bluetooth.scanning {
        note(pen, area, y, t!("Searching …"));
    } else {
        push_button(pen, button, t!("Search for devices"), PanelHit::Search, ui);
    }
}

/// A button with its label in the middle.
fn push_button(
    pen: &mut Pen<'_, '_>,
    area: UiRect,
    label: &str,
    target: PanelHit,
    ui: &mut PanelUi,
) {
    let radius = niwoe_tokens::Controls::pill(area.height);
    paint_button_ground(pen.pm, area, radius, pen.ink.control, pen.ink.rim);
    if ui.hovered(target) {
        fill(pen.pm, area, pen.ink.fill, radius);
    }
    let x = area.x + (area.width - measure_text(label, BODY).0) / 2;
    text_at(pen.pm, label, x, area, BODY, pen.ink.text);
    ui.push(area, target);
}
