use super::{parse_snapshot, PrinterServiceState};

#[test]
fn failed_reads_remain_unknown_while_successful_empty_job_lists_are_zero() {
    let printer = "printer Test is idle. enabled since Mon 01 Jan 2024\n";
    let failed = super::snapshot_from_reads(
        PrinterServiceState::Running,
        Some(printer),
        None,
        None,
        None,
    );
    assert!(failed.list_available && !failed.default_available);
    assert_eq!(failed.job_count, None);
    assert_eq!(failed.printers[0].job_count, None);
    assert_eq!(failed.printers[0].accepting, None);
    let empty = super::snapshot_from_reads(
        PrinterServiceState::Running,
        Some(printer),
        Some(""),
        Some(""),
        Some(""),
    );
    assert!(empty.list_available && empty.default_available);
    assert_eq!(empty.job_count, Some(0));
    assert_eq!(empty.printers[0].job_count, Some(0));
    let unavailable =
        super::snapshot_from_reads(PrinterServiceState::Running, None, None, None, None);
    assert!(!unavailable.list_available && unavailable.printers.is_empty());
    assert_eq!(unavailable.job_count, None);
}

#[test]
fn parse_snapshot_extracts_default_status_and_jobs() {
    let snapshot = parse_snapshot(
        PrinterServiceState::Running,
        "printer Office is idle. enabled since Mon 01 Jan 2024 10:00:00 AM\nprinter Label disabled since Mon 01 Jan 2024 10:01:00 AM - paused\n",
        "system default destination: Office\n",
        "Office accepting requests since Mon 01 Jan 2024 10:00:00 AM\nLabel not accepting requests since Mon 01 Jan 2024 10:00:00 AM\n",
        "Office-12 fakeuser 1024 Mon 01 Jan 2024 10:03:00 AM\nLabel-5 fakeuser 512 Mon 01 Jan 2024 10:04:00 AM\nOffice-13 fakeuser 1024 Mon 01 Jan 2024 10:05:00 AM\n",
    );

    assert_eq!(snapshot.default_printer.as_deref(), Some("Office"));
    assert_eq!(snapshot.job_count, Some(3));
    assert_eq!(snapshot.printers.len(), 2);
    assert_eq!(snapshot.printers[0].name, "Office");
    assert!(snapshot.printers[0].is_default);
    assert!(snapshot.printers[0].enabled);
    assert_eq!(snapshot.printers[0].accepting, Some(true));
    assert_eq!(snapshot.printers[0].job_count, Some(2));
    assert_eq!(snapshot.printers[1].accepting, Some(false));
    assert!(!snapshot.printers[1].enabled);
}

#[test]
fn network_printers_join_the_list_once_and_are_no_default() {
    let mut snapshot = parse_snapshot(
        PrinterServiceState::Running,
        "printer Office is idle. enabled since Mon 01 Jan 2024\n",
        "system default destination: Brother_L3550\n",
        "",
        "",
    );
    snapshot.add_discovered(
        "Brother_L3550 network none dnssd://Brother._ipp._tcp.local/?uuid=1\n\
         Office permanent ipp://localhost/printers/Office ipp://10.0.0.2/ipp/print\n\
         Office network none dnssd://Office._ipp._tcp.local/\n",
    );
    let names: Vec<_> = snapshot.printers.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Brother_L3550", "Office"]);
    // Its name is left in a file, but it is not set up.
    assert!(!snapshot.printers[0].is_default && snapshot.default_printer.is_none());
    assert_eq!(
        snapshot.printers[0].found.as_deref(),
        Some("dnssd://Brother._ipp._tcp.local/?uuid=1")
    );
    assert_eq!(snapshot.printers[0].label(), "Brother L3550");
    assert_eq!(snapshot.set_up().count(), 1);

    assert_eq!(snapshot.choose_default(1).as_deref(), Some("Office"));
    assert!(snapshot.printers[1].is_default && !snapshot.printers[0].is_default);
    assert_eq!(snapshot.choose_default(9), None);
}

#[test]
fn no_queue_at_all_is_an_empty_list_not_an_error() {
    assert!(super::is_no_queues(b"lpstat: No destinations added.\n"));
    assert!(!super::is_no_queues(b"lpstat: Connection refused\n"));
}

/// Reads this machine's CUPS: `cargo test -- --ignored --nocapture`.
#[test]
#[ignore = "needs CUPS and a printer"]
fn the_real_printers() {
    println!("{:#?}", super::PrinterSnapshot::poll());
}

#[test]
fn a_new_default_keeps_all_saved_options() {
    use super::with_default;
    assert_eq!(with_default("", "A"), "Default A\n");
    assert_eq!(with_default("Default A\n", "B"), "Default B\n");
    assert_eq!(
        with_default("Default A sides=two-sided\nDest B media=A4 x='a b'\n", "B"),
        "Default B media=A4 x='a b'\nDest A sides=two-sided\n"
    );
}

#[test]
fn parse_snapshot_handles_no_default_and_empty_printer_list() {
    let snapshot = parse_snapshot(
        PrinterServiceState::Running,
        "",
        "no system default destination\n",
        "",
        "",
    );

    assert!(snapshot.default_printer.is_none());
    assert!(snapshot.printers.is_empty());
    assert_eq!(snapshot.job_count, Some(0));
}
