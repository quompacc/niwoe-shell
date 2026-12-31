fn build_printers_content(ctx: &SettingsContentContext<'_>) -> Box<dyn Widget> {
    let snapshot = ctx.printer_snapshot;
    let running = snapshot.service == PrinterServiceState::Running;
    let status = match snapshot.service {
        PrinterServiceState::Running => match snapshot.notice {
            PrinterNotice::Working => t!("One moment …"),
            PrinterNotice::SetUpFailed => t!("The printer could not be set up"),
            PrinterNotice::RemoveFailed => t!("The printer could not be removed"),
            _ => "",
        },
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
    let ready = snapshot.default_printer.is_some() && !snapshot.busy();
    let test = FormButton {
        id: ready.then_some("printer-test"),
        label: t!("Print it").into(),
        primary: false,
    };
    top.push(FormRow::new(
        t!("Test page"),
        printer_test_note(snapshot),
        Some(Box::new(test)),
    ));
    let (mut own, mut found) = (Vec::new(), Vec::new());
    let shown = snapshot.printers.iter().take(PRINTER_DEFAULT_IDS.len());
    for (index, printer) in shown.enumerate() {
        match printer.found {
            None => own.push(printer_row(index, printer)),
            Some(_) => found.push(button_row_of(
                &printer.label(),
                t!("Found in the network"),
                PRINTER_SET_UP_IDS[index],
                t!("Set up##printer"),
            )),
        }
    }
    if own.is_empty() {
        own.push(if snapshot.list_available {
            FormRow::new(
                t!("No printer set up yet"),
                t!("Choose one below. It then stays and is offered in every program."),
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
    if found.is_empty() {
        found.push(FormRow::new(
            t!("No other printer found"),
            t!("Network printers appear by themselves once they are switched on."),
            None,
        ));
    }
    if snapshot.with_driver {
        found.push(button_row(
            t!("Older printer"),
            t!("One on a USB cable that is not listed may need a driver."),
            "printer-driver",
            t!("Choose a driver"),
        ));
    }
    build_form_page(
        ctx,
        vec![
            form_card(ctx, "", top),
            form_card(ctx, t!("On this computer"), own),
            form_card(ctx, t!("In the network"), found),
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
        _ => {}
    }
    match &snapshot.default_printer {
        Some(name) => name.replace('_', " "),
        None if snapshot.default_available => t!("Set up a printer first.").into(),
        None => t!("Default printer unavailable").into(),
    }
}
