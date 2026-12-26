/// Something that is so, for reading.
fn fact_row(title: impl Into<Box<str>>, value: &str) -> FormRow {
    FormRow::new(title, "", Some(Box::new(FormValue::new(value))))
}

/// One of several things to use: a button for it, or the word that says it
/// is in use.
fn choice_row(
    title: &str,
    note: impl Into<std::borrow::Cow<'static, str>>,
    id: Option<&'static str>,
    (use_it, in_use): (&'static str, &'static str),
) -> FormRow {
    let control: Box<dyn Widget> = match id {
        Some(id) => Box::new(FormButton {
            id: Some(id),
            label: use_it.into(),
            primary: false,
        }),
        None => Box::new(FormValue::new(in_use)),
    };
    FormRow::new(title, note, Some(control))
}

fn network_profile_row(index: usize, profile: &ConnectionProfile) -> FormRow {
    let kind = match profile.type_label.as_str() {
        "Bridge" => t!("Network bridge"),
        "WLAN" => t!("Wi-Fi"),
        other => other,
    };
    let id = NETWORK_PROFILE_IDS.get(index).copied();
    choice_row(
        &profile.name,
        kind.to_string(),
        id.filter(|_| !profile.active),
        (t!("Connect"), t!("Connected")),
    )
}

fn wifi_row(index: usize, network: &WifiNetwork) -> FormRow {
    let security = if network.secured {
        t!("Secured")
    } else {
        t!("Open network")
    };
    let id = WIFI_NETWORK_IDS.get(index).copied();
    choice_row(
        &network.ssid,
        t!(
            "{security} · Signal {signal}%",
            security = security,
            signal = network.signal
        ),
        id.filter(|_| !network.in_use),
        (t!("Connect"), t!("Connected")),
    )
}

fn bluetooth_device_row(index: usize, device: &crate::bluetooth::BluetoothDevice) -> FormRow {
    let (note, action) = if device.paired {
        (t!("Paired"), t!("Connect"))
    } else {
        (t!("Not paired"), t!("Pair"))
    };
    let id = BT_DEVICE_IDS.get(index).copied();
    choice_row(
        &device.label(),
        note,
        id.filter(|_| !device.connected),
        (action, t!("Connected")),
    )
}

fn printer_row(id: &'static str, printer: &PrinterInfo) -> FormRow {
    // Translate only known CUPS states; retain an unknown diagnostic from the provider.
    let status = if printer.discovered {
        t!("Found in the network")
    } else if printer.accepting == Some(false) {
        t!("Rejects jobs")
    } else if printer.status == "is idle" {
        t!("Idle")
    } else if ["now printing", "is printing"]
        .iter()
        .any(|state| printer.status.starts_with(state))
    {
        t!("Printing")
    } else if !printer.enabled {
        t!("Queue disabled")
    } else if printer.status.is_empty() {
        t!("Status unknown")
    } else {
        &printer.status
    };
    let jobs = printer.job_count.filter(|jobs| *jobs > 0);
    let parts = [
        Some(status.to_string()),
        printer.trouble.text(),
        jobs.map(printer_job_count_label),
    ];
    let note = parts.into_iter().flatten().collect::<Vec<_>>().join(" · ");
    choice_row(
        &printer.label(),
        note,
        (!printer.is_default).then_some(id),
        (t!("Use as default"), t!("Default")),
    )
}

fn printer_job_count_label(count: usize) -> String {
    match count {
        1 => t!("1 print job").into(),
        count => t!("{count} print jobs", count = count),
    }
}
