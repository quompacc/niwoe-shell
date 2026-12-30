//! The panel's first page: the date, the tiles, the sound.

use niwoe_i18n::t;
use niwoe_tokens::QuickSettings;
use niwoe_ui::{
    effect::{measure_strong, measure_text, paint_strong, truncate_to_fit, Symbol},
    paint::Rect as UiRect,
};

use super::{notes, Page, PanelHit, PanelUi, Pen, View, P};
use crate::{
    audio::Flow,
    card_parts::{
        heading, icon_box, rect, slider, status_icon, tile, two_lines, BODY, CAPTION, TILE_RADIUS,
    },
    deck_mutation::Status,
    glass_kit::{draw_symbol, fill, outline, text_at},
    network::{ConnectionKind, NetworkState},
    panel_view::status_symbols::Symbol as StatusSymbol,
    power_profile::PowerProfile,
};

const Q: QuickSettings = QuickSettings::DEFAULT;

pub(super) fn draw(pen: &mut Pen<'_, '_>, area: UiRect, view: &View<'_>, ui: &mut PanelUi) {
    let (x, w) = (area.x, area.width);
    let head = rect(x, area.y, w, P.header_height);
    title(pen, head, x, view.date);
    let gear = rect(
        x + w - P.button_size,
        head.y + (head.height - P.button_size) / 2,
        P.button_size,
        P.button_size,
    );
    square_button(pen, gear, Symbol::Settings, PanelHit::Settings, ui);

    let y = head.y + head.height;
    let y = tiles(pen, rect(x, y, w, 0), view, ui) + P.section_gap;
    let y = sound(pen, rect(x, y, w, 0), view, ui) + P.padding;
    let line = rect(0, y, w + 2 * x, niwoe_tokens::Controls::BORDER);
    fill(pen.pm, line, pen.ink.border, 0);
    let y = y + P.padding;
    let rest = rect(x, y, w, area.y + area.height - P.padding - y);
    notes::draw(pen, rest, view, ui);
}

/// The header's line of text, in the heavier cut.
pub(super) fn title(pen: &mut Pen<'_, '_>, head: UiRect, x: i32, text: &str) {
    let height = measure_strong(text, BODY).1;
    let baseline = head.y + (head.height + height) / 2;
    paint_strong(pen.pm, text, x, baseline, BODY, pen.ink.text);
}

/// A symbol that is a button of its own; its ground shows under the pointer.
pub(super) fn square_button(
    pen: &mut Pen<'_, '_>,
    area: UiRect,
    symbol: Symbol,
    target: PanelHit,
    ui: &mut PanelUi,
) {
    if ui.hovered(target) {
        fill(pen.pm, area, pen.ink.selected, Q.icon_box_radius);
    }
    let size = Q.icon_size;
    draw_symbol(
        pen.pm,
        symbol,
        area.x + (area.width - size) / 2,
        area.y + (area.height - size) / 2,
        size,
        pen.ink.text,
    );
    ui.push(area, target);
}

enum Icon {
    Bar(StatusSymbol),
    Kit(Symbol),
}

struct Tile<'a> {
    icon: Icon,
    label: &'a str,
    detail: &'a str,
    lit: bool,
    /// `None`: nothing to press right now.
    target: Option<PanelHit>,
    more: Option<PanelHit>,
}

fn on_off(on: bool) -> &'static str {
    if on {
        t!("On##tile")
    } else {
        t!("Off")
    }
}

/// The network's name, state and symbol.
pub(super) fn network_state(
    network: &NetworkState,
) -> (&'static str, &'static str, StatusSymbol, bool) {
    match network {
        NetworkState::Connected {
            kind: ConnectionKind::Wifi { .. },
            ..
        } => (t!("Wi-Fi"), t!("Connected"), StatusSymbol::Wifi(true), true),
        NetworkState::Connected { .. } => (
            t!("Network"),
            t!("Connected"),
            StatusSymbol::Wired(true),
            true,
        ),
        NetworkState::Disconnected => (
            t!("Network"),
            t!("Disconnected"),
            StatusSymbol::Wifi(false),
            false,
        ),
        NetworkState::Offline => (
            t!("Network"),
            t!("Missing"),
            StatusSymbol::Wifi(false),
            false,
        ),
    }
}

/// Two tiles a row. Missing hardware has none (DESIGN.md, "Nicht verfügbare
/// Funktionen werden ausgeblendet"). Returns the lower edge.
fn tiles(pen: &mut Pen<'_, '_>, area: UiRect, view: &View<'_>, ui: &mut PanelUi) -> i32 {
    let (label, detail, symbol, on) = network_state(view.network);
    let network = Tile {
        icon: Icon::Bar(symbol),
        label,
        detail,
        lit: on,
        target: Some(PanelHit::Open(Page::Network)),
        more: None,
    };
    let bluetooth_detail = if view.bluetooth.adapter_present {
        view.bluetooth.tile_detail()
    } else {
        t!("Loading …").to_string()
    };
    let ready = view.bluetooth.adapter_present;
    let bluetooth = (ready || view.bluetooth_pending).then_some(Tile {
        icon: Icon::Bar(StatusSymbol::Bluetooth),
        label: t!("Bluetooth"),
        detail: &bluetooth_detail,
        lit: ready && view.bluetooth.powered,
        target: ready.then_some(PanelHit::BluetoothPower),
        more: ready.then_some(PanelHit::Open(Page::Bluetooth)),
    });
    let dark = Tile {
        icon: Icon::Kit(Symbol::Sleep),
        label: t!("Dark mode"),
        detail: on_off(view.dark),
        lit: view.dark,
        target: Some(PanelHit::DarkMode),
        more: None,
    };
    let dnd = view.center.dnd();
    let quiet = Tile {
        icon: Icon::Bar(StatusSymbol::Bell(true)),
        label: t!("Do not disturb"),
        detail: on_off(dnd),
        lit: dnd,
        target: Some(PanelHit::DoNotDisturb),
        more: None,
    };
    let screenshot = Tile {
        icon: Icon::Kit(Symbol::Image),
        label: t!("Screenshot"),
        detail: if view.recording {
            t!("End the recording")
        } else {
            t!("Choose an area")
        },
        lit: view.recording,
        target: Some(PanelHit::Screenshot),
        more: None,
    };
    let profile_detail = match (view.power_status, view.power_profile) {
        (Status::Pending, _) => t!("Changing …"),
        (Status::Failed, _) => t!("Error"),
        (_, Some(PowerProfile::Eco)) => t!("Eco"),
        (_, Some(PowerProfile::Standard)) => t!("Standard"),
        (_, Some(PowerProfile::Performance)) => t!("Maximum"),
        (_, None) => t!("Missing"),
    };
    let profile = view.power_profile.is_some().then_some(Tile {
        icon: Icon::Bar(StatusSymbol::Performance),
        label: t!("Performance"),
        detail: profile_detail,
        lit: false,
        target: (view.power_status != Status::Pending).then_some(PanelHit::PowerProfile),
        more: None,
    });

    let half = (area.width - P.gap) / 2;
    let mut bottom = area.y;
    let shown = [
        Some(network),
        bluetooth,
        Some(dark),
        Some(quiet),
        Some(screenshot),
        profile,
    ];
    for (index, entry) in shown.into_iter().flatten().enumerate() {
        let (col, row) = ((index % 2) as i32, (index / 2) as i32);
        let cell = rect(
            area.x + col * (area.width - half),
            area.y + row * (P.tile_height + P.gap),
            half,
            P.tile_height,
        );
        draw_tile(pen, cell, &entry, ui);
        bottom = cell.y + cell.height;
    }
    bottom
}

fn draw_tile(pen: &mut Pen<'_, '_>, cell: UiRect, entry: &Tile<'_>, ui: &mut PanelUi) {
    let ink = &pen.ink;
    tile(pen.pm, ink, cell, false);
    let more_w = if entry.more.is_some() {
        P.more_width
    } else {
        0
    };
    let body = rect(cell.x, cell.y, cell.width - more_w, cell.height);
    let arrow = rect(body.x + body.width, cell.y, more_w, cell.height);
    for (area, target) in [(body, entry.target), (arrow, entry.more)] {
        if target.is_some_and(|target| ui.hovered(target)) {
            fill(pen.pm, area, ink.fill, TILE_RADIUS);
        }
    }
    let icon = icon_box(pen.pm, ink, cell, entry.lit);
    let color = if entry.lit {
        ink.accent
    } else if entry.target.is_some() {
        ink.text
    } else {
        ink.dim
    };
    match entry.icon {
        Icon::Bar(symbol) => status_icon(pen.pm, symbol, icon, color),
        Icon::Kit(symbol) => {
            let inset = (icon.width - Q.icon_size) / 2;
            draw_symbol(
                pen.pm,
                symbol,
                icon.x + inset,
                icon.y + inset,
                Q.icon_size,
                color,
            );
        }
    }
    let x = icon.x + icon.width + P.gap;
    let end = if entry.more.is_some() { 0 } else { P.gap };
    let room = body.x + body.width - x - end;
    two_lines(pen.pm, ink, x, cell, room, (entry.label, entry.detail));
    if let Some(target) = entry.target {
        ui.push(body, target);
    }
    if let Some(target) = entry.more {
        let size = P.more_size;
        draw_symbol(
            pen.pm,
            Symbol::ChevronRight,
            arrow.x + (arrow.width - size) / 2,
            arrow.y + (arrow.height - size) / 2,
            size,
            ink.dim,
        );
        ui.push(arrow, target);
    }
}

/// The volume and below it the output with its list. Returns the lower edge.
fn sound(pen: &mut Pen<'_, '_>, area: UiRect, view: &View<'_>, ui: &mut PanelUi) -> i32 {
    let (x, w) = (area.x, area.width);
    let ink = &pen.ink;
    let device = view.audio.default_output.as_ref();
    let muted = device.is_none_or(|d| d.muted);
    let ready = device.is_some() && view.audio_status != Status::Pending;
    let note = match view.audio_status {
        // The slider follows the pointer; that says enough.
        _ if view.volume_preview.is_some() => None,
        Status::Pending => Some(t!("Changing …##volume")),
        Status::Failed => Some(t!("Not applied – try again")),
        Status::Idle => None,
    };
    let detail = note.map(|note| (note, ink.dim));
    let y = heading(pen.pm, ink, (x, area.y, w), t!("Sound##heading"), detail);

    let row = rect(x, y, w, Q.slider_row_height);
    fill(pen.pm, row, ink.fill, TILE_RADIUS);
    outline(
        pen.pm,
        row,
        ink.border,
        TILE_RADIUS,
        crate::card_parts::BORDER,
    );
    let mute = rect(x, y, row.height, row.height);
    if ui.hovered(PanelHit::Mute(Flow::Out)) {
        fill(pen.pm, mute, ink.fill, TILE_RADIUS);
    }
    let color = if ready { ink.text } else { ink.dim };
    status_icon(pen.pm, StatusSymbol::Audio(muted), mute, color);
    if ready {
        ui.push(mute, PanelHit::Mute(Flow::Out));
    }
    let volume = view
        .volume_preview
        .or_else(|| device.and_then(|d| d.volume_percent));
    let track = rect(
        mute.x + mute.width,
        y,
        w - mute.width - P.value_width - Q.tile_padding,
        row.height,
    );
    slider(pen.pm, ink, track, volume.unwrap_or(0), muted);
    if volume.is_some() {
        ui.push(track, PanelHit::Volume);
    }
    let value = volume.map_or_else(|| "—".to_string(), |v| format!("{v} %"));
    let value_x = x + w - Q.tile_padding - measure_text(&value, CAPTION).0;
    text_at(pen.pm, &value, value_x, row, CAPTION, ink.text);
    let y = row.y + row.height + P.gap;
    let y = devices(pen, rect(x, y, w, 0), Flow::Out, view, ui);
    if view.audio.inputs.is_empty() {
        return y;
    }
    devices(pen, rect(x, y + P.gap, w, 0), Flow::In, view, ui)
}

/// The output or microphone in use; pressed, it lists the others to choose
/// from. The microphone's symbol mutes it: it has no slider here.
fn devices(
    pen: &mut Pen<'_, '_>,
    area: UiRect,
    flow: Flow,
    view: &View<'_>,
    ui: &mut PanelUi,
) -> i32 {
    let ink = &pen.ink;
    let devices = match flow {
        Flow::Out => &view.audio.outputs,
        Flow::In => &view.audio.inputs,
    };
    let open = ui.list == Some(flow);
    let shown = if open {
        devices.len().min(P.max_outputs)
    } else {
        0
    };
    let row = P.output_height;
    let card = rect(area.x, area.y, area.width, row * (1 + shown as i32));
    tile(pen.pm, ink, card, false);
    let size = Q.icon_size;
    let text_x = card.x + Q.tile_padding + size + P.gap;
    let right = card.x + card.width - Q.tile_padding;

    let mut line = |at: i32, icon: Option<Symbol>, name: &str, end: Option<Symbol>, lit: bool| {
        let area = rect(card.x, card.y + at * row, card.width, row);
        if lit {
            fill(pen.pm, area, ink.fill, TILE_RADIUS);
        }
        let icon_y = area.y + (row - size) / 2;
        if let Some(icon) = icon {
            let x = card.x + Q.tile_padding;
            draw_symbol(pen.pm, icon, x, icon_y, size, ink.text);
        }
        let mut room = right - text_x;
        if let Some(end) = end {
            let y = area.y + (row - P.more_size) / 2;
            let x = right - P.more_size;
            draw_symbol(pen.pm, end, x, y, P.more_size, ink.dim);
            room -= P.more_size + P.gap;
        }
        let battery = view.battery_of(name).filter(|_| flow == Flow::Out);
        if let Some(percent) = battery {
            let battery = format!("{percent} %");
            let width = measure_text(&battery, CAPTION).0;
            let x = text_x + room - width;
            text_at(pen.pm, &battery, x, area, CAPTION, ink.dim);
            room -= width + P.gap;
        }
        let name = truncate_to_fit(name, room, BODY);
        text_at(pen.pm, &name, text_x, area, BODY, ink.text);
        area
    };

    let used = view.audio.default_of(flow);
    let missing = match flow {
        Flow::Out => t!("No audio output"),
        Flow::In => t!("Not set"),
    };
    // Who listens matters more than what with; the list has the names.
    let listener = view.audio.listening.first().filter(|_| flow == Flow::In);
    let listener = listener.map(|program| t!("{program} is listening", program = program));
    let shown_name = listener.as_deref().or(used.map(|d| d.name.as_str()));
    let choice = !devices.is_empty();
    let arrow = if open {
        Symbol::ChevronUp
    } else {
        Symbol::ChevronDown
    };
    let head = line(
        0,
        (flow == Flow::Out).then_some(Symbol::Speaker),
        shown_name.unwrap_or(missing),
        choice.then_some(arrow),
        ui.hovered(PanelHit::Devices(flow)),
    );
    let mut rows = Vec::with_capacity(shown);
    for (index, output) in devices.iter().take(shown).enumerate() {
        let target = PanelHit::Use(output.id);
        let check = output.is_default.then_some(Symbol::Check);
        let lit = ui.hovered(target);
        let area = line(1 + index as i32, check, &output.name, None, lit);
        rows.push((area, target));
    }
    let mut choose = head;
    if flow == Flow::In {
        let target = PanelHit::Mute(flow);
        let button = rect(card.x, card.y, text_x - P.gap / 2 - card.x, row);
        if ui.hovered(target) {
            fill(pen.pm, button, ink.fill, TILE_RADIUS);
        }
        let muted = used.is_none_or(|device| device.muted);
        let color = if muted { ink.dim } else { ink.text };
        let icon = rect(
            card.x + Q.tile_padding,
            card.y + (row - size) / 2,
            size,
            size,
        );
        status_icon(pen.pm, StatusSymbol::Microphone(muted), icon, color);
        if used.is_some() {
            ui.push(button, target);
            choose.x += button.width;
            choose.width -= button.width;
        }
    }
    if choice {
        ui.push(choose, PanelHit::Devices(flow));
    }
    for (area, target) in rows {
        ui.push(area, target);
    }
    card.y + card.height
}

impl View<'_> {
    /// The battery of the connected headphones an output belongs to.
    fn battery_of(&self, output: &str) -> Option<u8> {
        let mut devices = self.bluetooth.devices.iter();
        devices
            .find(|device| device.connected && device.name == output)
            .and_then(|device| device.battery)
    }
}
