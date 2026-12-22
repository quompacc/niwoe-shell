fn bluetooth_adapter_controls(snapshot: &BluetoothSnapshot) -> Box<dyn Widget> {
    let c = SETTINGS_CHROME;
    let control_w = c.device_control_width;
    Box::new(Container::row(
        c.option_gap,
        vec![
            Box::new(SettingsControl {
                id: Some("bt-power-toggle"),
                kind: niwoe_ui::widget::ComponentKind::Chip,
                disabled: false,
                label: if snapshot.powered {
                    t!("Bluetooth: on")
                } else {
                    t!("Bluetooth: off")
                }
                .into(),
                selected: snapshot.powered,
                width: control_w,
            }) as Box<dyn Widget>,
            Box::new(SettingsControl {
                id: Some("bt-scan-toggle"),
                kind: niwoe_ui::widget::ComponentKind::Button,
                disabled: !snapshot.powered || snapshot.scanning,
                label: if snapshot.scanning {
                    t!("Searching")
                } else {
                    t!("Search for devices")
                }
                .into(),
                selected: false,
                width: control_w,
            }) as Box<dyn Widget>,
        ],
    ))
}

// Prepare text and cached functional artwork once when building the tree.
// IDs continue to refer to the original provider snapshot, including inert
// connected rows; no sorting/filtering changes the dispatch index.
fn network_profile_row(
    index: usize,
    profile: &ConnectionProfile,
    width: i32,
    pal: &niwoe_ui::style::Palette,
) -> Box<dyn Widget> {
    use niwoe_ui::effect::Symbol;
    let kind = match profile.type_label.as_str() {
        "Bridge" => t!("Network bridge"),
        "WLAN" => t!("Wi-Fi"),
        other => other,
    };
    let status = if profile.active {
        t!("Connected")
    } else {
        t!("Select to connect")
    };
    settings_text_row(
        profile.name.as_str(),
        format!("{kind} · {status}"),
        width,
        (!profile.active)
            .then(|| NETWORK_PROFILE_IDS.get(index).copied())
            .flatten(),
        profile.active,
        Some(match profile.type_label.as_str() {
            "WLAN" => Symbol::Network,
            "VPN" => Symbol::Lock,
            _ => Symbol::NetworkWired,
        }),
        profile.active.then_some(Symbol::Check),
        pal,
    )
}

fn wifi_row(
    index: usize,
    network: &WifiNetwork,
    width: i32,
    pal: &niwoe_ui::style::Palette,
) -> Box<dyn Widget> {
    use niwoe_ui::effect::Symbol;
    let security = if network.secured {
        t!("Secured")
    } else {
        t!("Open network")
    };
    let status = if network.in_use {
        t!("Connected")
    } else {
        t!("Select to connect")
    };
    settings_text_row(
        network.ssid.as_str(),
        t!("{security} · Signal {signal}% · {status}", security = security, signal = network.signal, status = status),
        width,
        (!network.in_use)
            .then(|| WIFI_NETWORK_IDS.get(index).copied())
            .flatten(),
        network.in_use,
        Some(if network.secured {
            Symbol::Lock
        } else {
            Symbol::Network
        }),
        network.in_use.then_some(Symbol::Check),
        pal,
    )
}

fn bluetooth_device_row(
    index: usize,
    device: &crate::bluetooth::BluetoothDevice,
    width: i32,
    pal: &niwoe_ui::style::Palette,
) -> Box<dyn Widget> {
    use niwoe_ui::effect::Symbol;
    let title = if device.name.is_empty() {
        device.address.as_str()
    } else {
        device.name.as_str()
    };
    let status = if device.connected {
        t!("Connected")
    } else if device.paired {
        t!("Paired · Select to connect")
    } else {
        t!("Not paired · Select to pair")
    };
    settings_text_row(
        title,
        status,
        width,
        (!device.connected)
            .then(|| BT_DEVICE_IDS.get(index).copied())
            .flatten(),
        device.connected,
        Some(Symbol::Bluetooth),
        device.connected.then_some(Symbol::Check),
        pal,
    )
}
