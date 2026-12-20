use super::*;

/// Whether the Bluetooth and the power-profile tile are shown.
fn optional_tiles(state: &QuickSettingsState<'_>) -> (bool, bool) {
    (
        state.bluetooth.adapter_present || state.bluetooth_pending,
        state.power_profile.is_some() || state.power_status != crate::deck_mutation::Status::Idle,
    )
}

/// The card's height for what it shows: one or two rows of tiles, and the
/// restart note.
pub(crate) fn card_height(state: &QuickSettingsState<'_>) -> u32 {
    let (bluetooth, profile) = optional_tiles(state);
    let tiles = 2 + i32::from(bluetooth) + i32::from(profile);
    let q = QuickSettings::DEFAULT;
    q.height_for((tiles + 1) / 2, state.restart.is_some())
        .min(q.height) as u32
}

/// The connection tiles, two per row, below `area.y`. Missing hardware or
/// services are left out, not shown as dead entries (DESIGN.md, "Nicht
/// verfügbare Funktionen werden ausgeblendet"). Returns the bottom edge.
pub(super) fn draw(
    pm: &mut PixmapMut<'_>,
    ink: &Ink,
    area: UiRect,
    state: &QuickSettingsState<'_>,
) -> i32 {
    let q = QuickSettings::DEFAULT;
    let (network_label, network_detail, network_symbol, network_on) = match state.network {
        NetworkState::Connected {
            kind: ConnectionKind::Wifi { .. },
            ..
        } => ("WLAN", "Verbunden", StatusSymbol::Wifi(true), true),
        NetworkState::Connected { .. } => {
            ("Netzwerk", "Verbunden", StatusSymbol::Wired(true), true)
        }
        NetworkState::Disconnected => ("WLAN", "Getrennt", StatusSymbol::Wifi(false), false),
        NetworkState::Offline => ("WLAN", "Fehlt", StatusSymbol::Wifi(false), false),
    };
    let bluetooth_ready = state.bluetooth.adapter_present && !state.bluetooth_pending;
    let bluetooth_detail = if state.bluetooth_pending {
        "Lädt …"
    } else if !state.bluetooth.adapter_present {
        "Fehlt"
    } else if state.bluetooth.powered {
        "Ein"
    } else {
        "Aus"
    };
    let profile_detail = match (state.power_status, state.power_profile) {
        (crate::deck_mutation::Status::Pending, _) => "Ändert …",
        (crate::deck_mutation::Status::Failed, _) => "Fehler",
        (_, Some(PowerProfile::Eco)) => "Eco",
        (_, Some(PowerProfile::Standard)) => "Standard",
        (_, Some(PowerProfile::Performance)) => "Maximal",
        (_, None) => "Fehlt",
    };
    let (bluetooth_shown, profile_shown) = optional_tiles(state);
    // (label, detail, symbol, clickable, lit, slot, shown)
    let entries = [
        (
            network_label,
            network_detail,
            network_symbol,
            !matches!(state.network, NetworkState::Offline),
            network_on,
            &NETWORK,
            true,
        ),
        (
            "Bluetooth",
            bluetooth_detail,
            StatusSymbol::Bluetooth,
            bluetooth_ready,
            bluetooth_ready && state.bluetooth.powered,
            &BLUETOOTH,
            bluetooth_shown,
        ),
        (
            "Anzeige",
            "Öffnen",
            StatusSymbol::Display,
            true,
            false,
            &DISPLAY,
            true,
        ),
        (
            "Leistung",
            profile_detail,
            StatusSymbol::Performance,
            state.power_profile.is_some()
                && state.power_status != crate::deck_mutation::Status::Pending,
            false,
            &POWER_PROFILE,
            profile_shown,
        ),
    ];
    let half = (area.width - q.tile_gap) / 2;
    let mut bottom = area.y;
    let shown = entries.into_iter().filter(|entry| {
        if !entry.6 {
            entry.5.with(|slot| slot.set(ZERO_RECT));
        }
        entry.6
    });
    for (index, (label, detail, symbol, enabled, lit, slot, _)) in shown.enumerate() {
        let (col, row) = ((index % 2) as i32, (index / 2) as i32);
        let cell = rect(
            area.x + col * (half + q.tile_gap),
            area.y + row * (q.tile_height + q.tile_gap),
            if col == 1 {
                area.width - half - q.tile_gap
            } else {
                half
            },
            q.tile_height,
        );
        tile(pm, ink, cell, false);
        let icon = icon_box(pm, ink, cell, lit);
        let color = if lit {
            ink.accent
        } else if enabled {
            ink.text
        } else {
            ink.dim
        };
        status_icon(pm, symbol, icon, color);
        let x = icon.x + icon.width + q.tile_padding;
        two_lines(
            pm,
            ink,
            x,
            cell,
            cell.x + cell.width - x - q.tile_padding,
            label,
            detail,
        );
        slot.with(|slot| slot.set(if enabled { hit(cell) } else { ZERO_RECT }));
        bottom = cell.y + cell.height;
    }
    bottom
}
