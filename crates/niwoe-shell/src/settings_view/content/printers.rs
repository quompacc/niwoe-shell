fn build_printers_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let snapshot = ctx.printer_snapshot;
    let running = snapshot.service == PrinterServiceState::Running;
    let status = match snapshot.service {
        PrinterServiceState::Running => {
            t!("Network printers are ready without setup.")
        }
        other => printer_service_message(other),
    };
    let mut top = vec![button_row(
        t!("Look for printers"),
        status,
        "printer-search",
        t!("Search again"),
    )];
    if !running {
        return build_form_page(ctx, vec![form_card(ctx, "", top)]);
    }
    let ready =
        snapshot.default_printer.is_some() && snapshot.notice != PrinterNotice::TestSending;
    let test = FormButton {
        id: ready.then_some("printer-test"),
        label: t!("Print").into(),
        primary: false,
    };
    top.push(FormRow::new(
        t!("Test page"),
        printer_test_note(snapshot),
        Some(Box::new(test)),
    ));
    let mut printers: Vec<_> = PRINTER_DEFAULT_IDS
        .iter()
        .zip(&snapshot.printers)
        .map(|(id, printer)| printer_row(id, printer))
        .collect();
    if printers.is_empty() {
        printers.push(if snapshot.list_available {
            FormRow::new(
                t!("No printer found"),
                t!("Network printers appear by themselves once they are switched on."),
                None,
            )
        } else {
            FormRow::new(
                t!("Printer list unavailable"),
                t!("The list of printers could not be read."),
                None,
            )
        });
    }
    build_form_page(
        ctx,
        vec![
            form_card(ctx, "", top),
            form_card(ctx, t!("Printers"), printers),
        ],
    )
}

/// Which printer the test page goes to, or what the last click came to.
fn printer_test_note(snapshot: &PrinterSnapshot) -> String {
    match &snapshot.notice {
        PrinterNotice::TestSending => return t!("Sending the test page …").into(),
        PrinterNotice::TestSent => return t!("Test page handed to the printer").into(),
        PrinterNotice::TestFailed(reason) if !reason.is_empty() => {
            return t!("Not printed: {reason}", reason = reason)
        }
        PrinterNotice::TestFailed(_) => return t!("The test page could not be printed").into(),
        PrinterNotice::DefaultFailed => return t!("The default could not be saved").into(),
        PrinterNotice::None => {}
    }
    match &snapshot.default_printer {
        Some(name) => name.replace('_', " "),
        None if snapshot.default_available => t!("Choose a printer first.").into(),
        None => t!("Default printer unavailable").into(),
    }
}
