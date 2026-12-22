fn build_bluetooth_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let snapshot = ctx.bluetooth_snapshot;
    let slots = provider_page_size(SettingsCategory::Bluetooth, ctx.content_h);
    let count = snapshot.devices.len().min(BT_DEVICE_IDS.len());
    let range = provider_page_range(ctx.provider_page, slots, count);
    let mut rows: Vec<Box<dyn Widget>> = Vec::new();
    if !snapshot.adapter_present {
        rows.push(settings_text_row(
            t!("Bluetooth unavailable"),
            t!("No adapter found, or the Bluetooth status could not be read."),
            row_w,
            None,
            false,
            Some(niwoe_ui::effect::Symbol::Bluetooth),
            None,
            ctx.pal,
        ));
    } else {
        rows.push(bluetooth_adapter_controls(snapshot));
        rows.push(Box::new(SidebarSectionLabel {
            text: t!("DEVICES"),
            width: row_w,
            pad_top: c.group_gap,
        }));
        if !snapshot.powered {
            rows.push(settings_text_row(
                t!("Bluetooth is off"),
                t!("Turn on Bluetooth to search and connect."),
                row_w,
                None,
                false,
                None,
                None,
                ctx.pal,
            ));
        } else if snapshot.devices.is_empty() {
            rows.push(settings_text_row(
                if snapshot.device_status_available {
                    t!("No devices available")
                } else {
                    t!("Device status unavailable")
                },
                if snapshot.device_status_available {
                    t!("Use “Search for devices” to find devices nearby.")
                } else {
                    t!("The device list or pairing status could not be read.")
                },
                row_w,
                None,
                false,
                None,
                None,
                ctx.pal,
            ));
        } else {
            for (index, device) in snapshot
                .devices
                .iter()
                .take(BT_DEVICE_IDS.len())
                .enumerate()
                .skip(range.start)
                .take(range.len())
            {
                rows.push(bluetooth_device_row(index, device, row_w, ctx.pal));
            }
            if let Some(footer) = provider_navigation(
                row_w,
                ctx.provider_page,
                slots,
                count,
                provider_count_label(count, snapshot.devices.len(), t!("Devices")),
            ) {
                rows.push(footer);
            }
        }
    }
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("Bluetooth devices"),
        t!("Adapter status, search and paired devices."),
        Box::new(Container::column(c.option_gap, rows)),
    )
}
