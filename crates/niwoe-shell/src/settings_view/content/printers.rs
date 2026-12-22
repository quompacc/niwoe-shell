fn build_printers_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let c = SETTINGS_CHROME;
    let row_w = settings_group_inner_width(ctx.content_w);
    let snapshot = ctx.printer_snapshot;
    let running = snapshot.service == PrinterServiceState::Running;
    // The two upper rows leave room for a button on their right.
    let button_w = c.device_control_width;
    let text_w = row_w - button_w - c.option_gap;
    let with_button = |row, id, label: &str, disabled| -> Box<dyn Widget> {
        let button = Box::new(SettingsControl {
            id: Some(id),
            kind: niwoe_ui::widget::ComponentKind::Button,
            disabled,
            label: label.into(),
            selected: false,
            width: button_w,
        });
        Box::new(Container::row(c.option_gap, vec![row, button]))
    };
    let status = settings_text_row(
        match snapshot.service {
            PrinterServiceState::Running => t!("Print service running"),
            PrinterServiceState::Stopped => t!("Print service stopped"),
            PrinterServiceState::Unavailable => t!("Print status unavailable"),
        },
        if snapshot.service == PrinterServiceState::Running {
            format!(
                "{} · {}",
                if snapshot.list_available {
                    provider_count_label(
                        snapshot.printers.len().min(PRINTER_DEFAULT_IDS.len()),
                        snapshot.printers.len(),
                        if snapshot.printers.len() == 1 {
 t!("printer##count")
 } else {
 t!("printers##count")
 },
                    )
                } else {
                    t!("Printer list unavailable").into()
                },
                printer_job_count_label(snapshot.job_count)
            )
        } else {
            printer_service_message(snapshot.service).into()
        },
        text_w,
        None,
        false,
        Some(niwoe_ui::effect::Symbol::Printer),
        None,
        ctx.pal,
    );
    let mut rows = vec![with_button(status, "printer-search", t!("Search again"), false)];
    if running {
        let default = settings_text_row(
            t!("Default printer"),
            printer_default_text(snapshot),
            text_w,
            None,
            false,
            None,
            None,
            ctx.pal,
        );
        rows.push(with_button(
            default,
            "printer-test",
            t!("Print test page"),
            snapshot.default_printer.is_none() || snapshot.notice == PrinterNotice::TestSending,
        ));
        if snapshot.printers.is_empty() {
            rows.push(settings_text_row(
                if snapshot.list_available {
                    t!("No printer found")
                } else {
                    t!("Printer list unavailable")
                },
                if snapshot.list_available {
                    t!("Network printers appear by themselves once they are switched on.")
                } else {
                    t!("The list of printers could not be read.")
                },
                row_w,
                None,
                false,
                None,
                None,
                ctx.pal,
            ));
        } else {
            let half_w = (row_w - c.option_gap) / 2;
            let mut pending = PRINTER_DEFAULT_IDS.iter().zip(&snapshot.printers);
            loop {
                let pair: Vec<_> = pending
                    .by_ref()
                    .take(2)
                    .map(|(id, printer)| printer_device_row(id, printer, half_w, ctx.pal))
                    .collect();
                if pair.is_empty() {
                    break;
                }
                rows.push(Box::new(Container::row(c.option_gap, pair)));
            }
        }
    }
    build_settings_group_page(
        ctx.content_w,
        ctx.content_h,
        t!("Printers"),
        t!("Network printers are ready without setup. Select one to make it the default."),
        Box::new(Container::column(c.option_gap, rows)),
    )
}

/// The default printer, or what the last button press came to.
fn printer_default_text(snapshot: &PrinterSnapshot) -> String {
    match snapshot.notice {
        PrinterNotice::TestSending => return t!("Sending the test page …").into(),
        PrinterNotice::TestSent => return t!("Test page handed to the printer").into(),
        PrinterNotice::TestFailed => return t!("The test page could not be printed").into(),
        PrinterNotice::DefaultFailed => return t!("The default could not be saved").into(),
        PrinterNotice::None => {}
    }
    match &snapshot.default_printer {
        Some(name) => name.replace('_', " "),
        None if snapshot.default_available => t!("None chosen yet").into(),
        None => t!("Default printer unavailable").into(),
    }
}
