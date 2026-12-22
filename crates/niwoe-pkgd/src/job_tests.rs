//! Whole operations against fake xbps programs (`job_fake.rs`): the
//! normal course of checks, updates, installs and removals.

use super::fake::*;
use super::*;

#[test]
fn check_lists_updates_with_versions_and_effects() {
    let fake = Fake::new("check");
    standard_update(&fake);
    let (outcome, sink) = run(&fake, &FakeSnapshots::none(), Operation::Check);
    assert!(outcome.success, "{outcome:?}");
    let names: Vec<_> = outcome.entries.iter().map(|e| e.name.as_str()).collect();
    assert_eq!(names, ["cairo", "glib", "linux6.18"]);
    assert_eq!(outcome.entries[0].current, "1.18.4_1");
    assert_eq!(outcome.entries[0].new, "1.18.6_1");
    assert_eq!(outcome.entries[1].current, "");
    assert_eq!(outcome.entries[2].effect, Effect::Restart);
    assert_eq!(
        fake.calls(),
        ["xbps-install -S", "xbps-query -l", "xbps-install -n -u"]
    );
    let phases: Vec<_> = sink.phases.lock().unwrap().iter().map(|p| p.0).collect();
    assert_eq!(phases, [Phase::Refreshing, Phase::Resolving]);
}

#[test]
fn check_reports_packages_a_former_run_left_unconfigured() {
    let fake = Fake::new("checkopen");
    standard_update(&fake);
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED_OPEN)]);
    let (outcome, sink) = run(&fake, &FakeSnapshots::none(), Operation::Check);
    assert!(outcome.success, "{outcome:?}");
    // cairo is in the plan already; nothing else is open.
    assert_eq!(outcome.entries.len(), 3);
    assert!(sink
        .log
        .lock()
        .unwrap()
        .iter()
        .any(|l| l.contains("Nicht fertig eingerichtet") && l.contains("cairo")));
    // Checking never changes anything, also not to repair.
    assert!(!fake.calls().iter().any(|c| c.contains("reconfigure")));
}

#[test]
fn update_without_btrfs_says_so_and_marks_the_restart() {
    let fake = Fake::new("update");
    standard_update(&fake);
    let (outcome, sink) = run(&fake, &FakeSnapshots::none(), Operation::Update(vec![]));
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(outcome.snapshot, "");
    assert_eq!(outcome.changed, ["cairo", "linux6.18"]);
    assert_eq!(outcome.effect, Effect::Restart);
    assert_eq!(fake.marker().as_deref(), Some("Neuer Kernel installiert\n"));
    let log = sink.log.lock().unwrap();
    assert!(log
        .iter()
        .any(|l| l.contains("Kein Snapshot: / liegt auf ext4")));
    assert!(log.iter().any(|l| l == "[*] Unpacking packages"));
    assert!(
        !log.iter().any(|l| l.contains("ETA:")),
        "progress lines stay out"
    );
    let phases = sink.phases.lock().unwrap();
    // Cancellable up to the download, not from the transaction's start.
    let download = phases
        .iter()
        .position(|p| p.0 == Phase::Downloading)
        .unwrap();
    let unpack = phases.iter().position(|p| p.0 == Phase::Unpacking).unwrap();
    assert!(download < unpack);
    assert!(phases[..unpack].iter().all(|p| p.1));
    assert!(phases[unpack..].iter().all(|p| !p.1), "{phases:?}");
    let progress = sink.progress.lock().unwrap();
    assert_eq!(progress.last().copied(), Some(1.0));
    assert_eq!(
        fake.calls(),
        [
            "xbps-query -l",
            "xbps-install -S",
            "xbps-install -n -u",
            FETCH_UPDATE,
            "xbps-install -y -u",
            "xbps-query -l"
        ]
    );
    // The download landed in the cache, where the transaction looks.
    assert!(fake.tools.cache.join("cairo-1.18.6_1.x86_64.xbps").exists());
    assert!(fake
        .tools
        .cache
        .join("cairo-1.18.6_1.x86_64.xbps.sig2")
        .exists());
}

/// The finding H1: xbps' output arrives in blocks (here: all of it at the
/// end, after a pause). A cancel while the transaction runs must not stop
/// it, whatever the output says or does not say yet.
#[test]
fn selected_updates_go_after_the_separator() {
    let fake = Fake::new("selected");
    fake.fetcher(false);
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            answer("-n -u -- cairo", DRY_UPDATE),
            answer("-y -u -- cairo", UPDATE_OK),
        ],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
    let (outcome, _) = run(
        &fake,
        &FakeSnapshots::btrfs(),
        Operation::Update(vec!["cairo".into()]),
    );
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(outcome.snapshot, "niwoe-20261220-143005-update");
}

#[test]
fn a_failed_snapshot_stops_before_anything_changes() {
    let fake = Fake::new("snapfail");
    standard_update(&fake);
    let snaps = FakeSnapshots {
        fail: true,
        ..FakeSnapshots::btrfs()
    };
    let (outcome, _) = run(&fake, &snaps, Operation::Update(vec![]));
    assert!(!outcome.success);
    assert_eq!(outcome.code, "snapshot-failed");
    assert!(outcome.detail.contains("No space left"));
    assert!(!fake.calls().iter().any(|c| c.contains("-y")));

    let low = FakeSnapshots {
        free: 100 << 20,
        ..FakeSnapshots::btrfs()
    };
    let (outcome, _) = run(&fake, &low, Operation::Update(vec![]));
    assert_eq!(outcome.code, "low-space");
    assert!(low.taken.lock().unwrap().is_empty());
    assert!(!fake.calls().iter().any(|c| c.contains("-y")));
}

/// N4: a failure after the snapshot still names it.
#[test]
fn a_failure_after_the_snapshot_keeps_its_name() {
    let fake = Fake::new("snapkeep");
    fake.fetcher(false);
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            answer("-n -u", DRY_UPDATE),
            answer(
                "-y -u",
                "ERROR: Transaction failed! see above for errors.\nexit=1\n",
            ),
        ],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, _) = run(&fake, &snaps, Operation::Update(vec![]));
    assert!(!outcome.success);
    assert_eq!(outcome.code, "transaction-failed");
    assert_eq!(outcome.snapshot, "niwoe-20261220-143005-update");
    // Good older snapshots survive failed attempts.
    assert_eq!(*snaps.tidied.lock().unwrap(), ["prune 10"]);
}

#[test]
fn outdated_xbps_is_updated_first() {
    let fake = Fake::new("selfupdate");
    fake.fetcher(false);
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            Answer {
                when: &["-xbps-done"],
                ..answer("-n -u", XBPS_OUTDATED)
            },
            Answer {
                when: &["+xbps-done"],
                ..answer("-n -u", DRY_UPDATE)
            },
            answer(
                "-n -u -- xbps",
                "xbps-0.60.7_1 update x86_64 https://repo-de.voidlinux.org/current 1 2\nexit=0\n",
            ),
            Answer {
                sets: Some("xbps-done"),
                ..answer("-y -u -- xbps", EMPTY_OK)
            },
            answer("-y -u", UPDATE_OK),
        ],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, sink) = run(&fake, &snaps, Operation::Update(vec![]));
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(
        fake.calls(),
        [
            "xbps-query -l",
            "xbps-install -S",
            "xbps-install -n -u",
            "xbps-install -n -u -- xbps",
            "xbps-fetch https://repo-de.voidlinux.org/current/xbps-0.60.7_1.x86_64.xbps \
https://repo-de.voidlinux.org/current/xbps-0.60.7_1.x86_64.xbps.sig2",
            "xbps-install -y -u -- xbps",
            "xbps-install -n -u",
            FETCH_UPDATE,
            "xbps-install -y -u",
            "xbps-query -l"
        ]
    );
    // The snapshot comes before xbps changes anything.
    assert_eq!(*snaps.taken.lock().unwrap(), [Reason::Update]);
    let phases: Vec<_> = sink.phases.lock().unwrap().iter().map(|p| p.0).collect();
    let snap = phases.iter().position(|p| *p == Phase::Snapshot).unwrap();
    let selfup = phases.iter().position(|p| *p == Phase::SelfUpdate).unwrap();
    assert!(snap < selfup);
}

#[test]
fn network_failure_while_refreshing() {
    let fake = Fake::new("network");
    fake.program(&fake.tools.install, &[answer("-S", SYNC_FAIL)]);
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Check);
    assert!(!outcome.success);
    assert_eq!(outcome.code, "network");
    assert!(outcome.detail.contains("Connection refused"));
    assert_eq!(fake.calls(), ["xbps-install -S"]);
}

#[test]
fn a_held_package_database_is_reported_without_waiting() {
    use std::os::fd::AsRawFd;
    let fake = Fake::new("locked");
    standard_update(&fake);
    let lock = std::fs::File::create(&fake.tools.lock).unwrap();
    assert_eq!(
        unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) },
        0
    );
    // flock locks belong to the open file description: a second open in
    // this process conflicts just like another program would.
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Update(vec![]));
    assert_eq!(outcome.code, "locked");
    assert!(fake.calls().is_empty());
    // Unlock explicitly: a child forked by a parallel test may hold a copy
    // of the descriptor for a moment, so dropping it is not enough.
    assert_eq!(unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_UN) }, 0);
    assert!(!crate::xbps::lock_held(&fake.tools.lock));
    assert!(!crate::xbps::lock_held(&fake.dir.join("missing")));
}

#[test]
fn a_failed_configure_step_is_retried_with_reconfigure() {
    let fake = Fake::new("configure");
    fake.fetcher(false);
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            answer("-n -u", DRY_UPDATE),
            Answer {
                sets: Some("transacted"),
                ..answer("-y -u", CONFIGURE_FAIL)
            },
        ],
    );
    fake.program(
        &fake.tools.query,
        &[
            Answer {
                when: &["+transacted", "-reconfigured"],
                ..answer("-l", INSTALLED_OPEN)
            },
            answer("-l", INSTALLED),
        ],
    );
    fake.program(
        &fake.tools.reconfigure,
        &[Answer {
            sets: Some("reconfigured"),
            ..answer("-a", EMPTY_OK)
        }],
    );
    let (outcome, sink) = run(&fake, &FakeSnapshots::none(), Operation::Update(vec![]));
    assert!(!outcome.success);
    assert_eq!(outcome.code, "configure-failed");
    assert!(outcome.detail.contains("INSTALL script failed"));
    assert!(fake.calls().contains(&"xbps-reconfigure -a".to_string()));
    assert!(sink
        .phases
        .lock()
        .unwrap()
        .contains(&(Phase::Reconfiguring, false)));
    assert!(sink
        .log
        .lock()
        .unwrap()
        .iter()
        .any(|l| l == "Nicht fertig eingerichtet: cairo"));
}

/// M1: a former run died during its transaction (service or machine).
/// The next change finishes those packages first.
#[test]
fn install_and_remove_with_snapshots_of_their_own_reason() {
    let fake = Fake::new("store");
    fake.fetcher(false);
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            answer("-n -- sl", DRY_INSTALL),
            answer("-y -- sl", INSTALL_OK),
        ],
    );
    fake.program(
        &fake.tools.remove,
        &[
            answer("-n -R -- sl", DRY_REMOVE),
            answer("-y -R -- sl", REMOVE_OK),
        ],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
    let snaps = FakeSnapshots::btrfs();
    let (installed, _) = run(&fake, &snaps, Operation::Install(vec!["sl".into()]));
    assert!(installed.success, "{installed:?}");
    assert_eq!(installed.changed, ["sl"]);
    assert_eq!(installed.effect, Effect::None);
    let (removed, sink) = run(&fake, &snaps, Operation::Remove(vec!["sl".into()]));
    assert!(removed.success, "{removed:?}");
    assert_eq!(removed.snapshot, "niwoe-20261220-143005-remove");
    assert_eq!(
        *snaps.taken.lock().unwrap(),
        [Reason::Install, Reason::Remove]
    );
    // Removing needs no repository index and downloads nothing.
    let calls = fake.calls();
    assert_eq!(
        calls
            .iter()
            .filter(|c| c.as_str() == "xbps-install -S")
            .count(),
        1
    );
    assert_eq!(
        calls.iter().filter(|c| c.starts_with("xbps-fetch")).count(),
        1
    );
    assert!(sink
        .phases
        .lock()
        .unwrap()
        .contains(&(Phase::Removing, false)));
    assert!(fake.marker().is_none());
}

/// M4: what `-R` would take along is checked, not only the names asked for.
#[test]
fn nothing_to_do_is_a_success_without_snapshot() {
    let fake = Fake::new("uptodate");
    fake.program(
        &fake.tools.install,
        &[answer("-S", SYNC_OK), answer("-n -u", EMPTY_OK)],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, _) = run(&fake, &snaps, Operation::Update(vec![]));
    assert!(outcome.success);
    assert_eq!(outcome.code, "up-to-date");
    assert!(snaps.taken.lock().unwrap().is_empty());
}
