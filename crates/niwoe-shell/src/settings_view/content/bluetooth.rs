fn build_bluetooth_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let snapshot = ctx.bluetooth_snapshot;
    if !snapshot.adapter_present {
        let none = FormRow::new(
            t!("Bluetooth unavailable"),
            t!("No adapter found, or the Bluetooth status could not be read."),
            None,
        );
        return build_form_page(ctx, vec![form_card(ctx, "", [none])]);
    }
    // One action for both ways.
    let power = Switch {
        on: snapshot.powered,
        ids: ["bt-power-toggle"; 2],
    };
    let mut cards = vec![form_card(
        ctx,
        "",
        [
            FormRow::new(t!("Bluetooth"), "", Some(Box::new(power))),
            bluetooth_search_row(snapshot),
        ],
    )];
    if snapshot.powered {
        let mut devices: Vec<_> = snapshot
            .devices
            .iter()
            .take(BT_DEVICE_IDS.len())
            .enumerate()
            .map(|(index, device)| bluetooth_device_row(index, device))
            .collect();
        if devices.is_empty() {
            devices.push(if snapshot.device_status_available {
                FormRow::new(t!("No devices available"), "", None)
            } else {
                FormRow::new(
                    t!("Device status unavailable"),
                    t!("The device list or pairing status could not be read."),
                    None,
                )
            });
        }
        cards.push(form_card(ctx, t!("Devices"), devices));
    }
    build_form_page(ctx, cards)
}

fn bluetooth_search_row(snapshot: &BluetoothSnapshot) -> FormRow {
    let button = FormButton {
        id: (snapshot.powered && !snapshot.scanning).then_some("bt-scan-toggle"),
        label: if snapshot.scanning {
            t!("Searching")
        } else {
            t!("Search")
        }
        .into(),
        primary: false,
    };
    FormRow::new(
        t!("Search for devices"),
        t!("The device has to be ready for pairing."),
        Some(Box::new(button)),
    )
}
