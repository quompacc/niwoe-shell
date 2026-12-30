//! Whole operations against a fake pacman (`job_fake.rs`): the normal
//! course of checks, updates, installs and removals.

use super::fake::*;
use super::*;

#[test]
fn check_lists_updates_and_leaves_the_system_index_alone() {
    let fake = Fake::new("check");
    fake.pacman(&[
        refresh(),
        answer("-Q", INSTALLED),
        answer(&plan_update(), PLAN_UPDATE),
    ]);
    let (outcome, sink) = run(&fake, &FakeSnapshots::none(), Operation::Check);
    assert!(outcome.success, "{outcome:?}");
    let e = &outcome.entries;
    assert_eq!(e.len(), 2);
    assert_eq!(
        (
            e[0].name.as_str(),
            e[0].action.as_str(),
            e[0].current.as_str()
        ),
        ("archlinux-keyring", "install", "")
    );
    assert_eq!(
        (
            e[1].current.as_str(),
            e[1].new.as_str(),
            e[1].action.as_str()
        ),
        ("8.6-1", "9.4-1", "update")
    );
    assert_eq!(e[1].download, 661_059);
    assert!(!fake.adopted());
    assert_eq!(
        fake.calls(),
        [
            format!("pacman {REFRESH}"),
            "pacman -Q".into(),
            format!("pacman {}", plan_update())
        ]
    );
    let phases: Vec<_> = sink.phases.lock().unwrap().iter().map(|p| p.0).collect();
    assert_eq!(phases, [Phase::Refreshing, Phase::Resolving]);
}

#[test]
fn update_without_btrfs_says_so_and_marks_the_restart() {
    let fake = Fake::new("update");
    standard_update(&fake);
    let (outcome, sink) = run(&fake, &FakeSnapshots::none(), Operation::Update);
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(outcome.snapshot, "");
    assert_eq!(outcome.changed, ["linux", "nano"]);
    assert_eq!(outcome.effect, Effect::Restart);
    assert_eq!(fake.marker().as_deref(), Some("Neuer Kernel installiert\n"));
    let log = sink.log.lock().unwrap();
    assert!(log
        .iter()
        .any(|l| l.contains("Kein Snapshot: / liegt auf ext4")));
    let phases = sink.phases.lock().unwrap();
    // Cancellable up to the download, not from the transaction's start.
    let at = |phase| phases.iter().position(|p| p.0 == phase).unwrap();
    let unpack = at(Phase::Unpacking);
    assert!(at(Phase::Downloading) < unpack);
    assert!(phases[..unpack].iter().all(|p| p.1));
    assert!(phases[unpack..].iter().all(|p| !p.1), "{phases:?}");
    assert_eq!(sink.progress.lock().unwrap().last().copied(), Some(1.0));
    assert_eq!(
        fake.calls(),
        [
            format!("pacman {REFRESH}"),
            format!("pacman {}", plan_update()),
            format!("pacman {DOWNLOAD}"),
            format!("pacman {UPDATE}")
        ]
    );
    assert!(fake.adopted(), "the update used the refreshed index");
}

#[test]
fn a_failed_snapshot_stops_before_anything_changes() {
    let fake = Fake::new("snapfail");
    standard_update(&fake);
    let snaps = FakeSnapshots {
        fail: true,
        ..FakeSnapshots::btrfs()
    };
    let (outcome, _) = run(&fake, &snaps, Operation::Update);
    assert_eq!(outcome.code, "snapshot-failed");
    assert!(outcome.detail.contains("No space left"));
    let low = FakeSnapshots {
        free: 100 << 20,
        ..FakeSnapshots::btrfs()
    };
    let (outcome, _) = run(&fake, &low, Operation::Update);
    assert_eq!(outcome.code, "low-space");
    assert!(low.taken.lock().unwrap().is_empty());
    assert!(!fake.changed() && !fake.adopted());
}

/// N4: a failure after the snapshot still names it.
#[test]
fn a_failure_after_the_snapshot_keeps_its_name() {
    let fake = Fake::new("snapkeep");
    fake.pacman(&[
        refresh(),
        answer(&plan_update(), PLAN),
        answer(DOWNLOAD, DOWNLOAD_UPDATE),
        answer(UPDATE, FILE_CONFLICT),
    ]);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, _) = run(&fake, &snaps, Operation::Update);
    assert!(!outcome.success);
    assert_eq!(outcome.code, "conflict");
    assert!(outcome.changed.is_empty());
    assert_eq!(outcome.snapshot, "niwoe-20261220-143005-update");
    // Good older snapshots survive failed attempts.
    assert_eq!(*snaps.tidied.lock().unwrap(), ["prune 10"]);
}

/// With old keys the signatures of the new packages would be refused.
#[test]
fn new_keys_go_first() {
    let fake = Fake::new("keys");
    let (get, put) = (
        "-Sw --needed --noconfirm --dbpath OWN -- archlinux-keyring",
        "-S --needed --noconfirm -- archlinux-keyring",
    );
    fake.pacman(&[
        refresh(),
        Answer {
            when: &["-keys"],
            ..answer(&plan_update(), PLAN_UPDATE)
        },
        answer(&plan_update(), PLAN),
        answer(get, DOWNLOAD_INSTALL),
        Answer {
            sets: Some("keys"),
            ..answer(put, UPDATE_OK)
        },
        Answer {
            when: &["+keys"],
            ..answer(DOWNLOAD, DOWNLOAD_UPDATE)
        },
        answer(DOWNLOAD, DAMAGED),
        answer(UPDATE, DONE),
    ]);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, sink) = run(&fake, &snaps, Operation::Update);
    assert!(outcome.success, "{outcome:?}");
    let calls = fake.calls();
    let at = |args: &str| calls.iter().position(|c| *c == format!("pacman {args}"));
    assert!(at(get) < at(put) && at(put) < at(DOWNLOAD) && at(DOWNLOAD) < at(UPDATE));
    // One snapshot, before the keys change.
    assert_eq!(*snaps.taken.lock().unwrap(), [Reason::Update]);
    let phases: Vec<_> = sink.phases.lock().unwrap().iter().map(|p| p.0).collect();
    let first = |phase| phases.iter().position(|p| *p == phase).unwrap();
    assert!(first(Phase::Snapshot) < first(Phase::SelfUpdate));
}

#[test]
fn network_failure_while_refreshing() {
    let fake = Fake::new("network");
    fake.pacman(&[answer(REFRESH, SYNC_FAIL)]);
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Check);
    assert!(!outcome.success);
    assert_eq!(outcome.code, "network");
    assert!(outcome.detail.contains("Could not connect"));
}

#[test]
fn a_held_package_database_is_reported_without_waiting() {
    let fake = Fake::new("locked");
    standard_update(&fake);
    std::fs::write(fake.tools.lock(), "").unwrap();
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Update);
    assert_eq!(outcome.code, "locked");
    assert!(fake.calls().is_empty());
    // Looking for updates uses the copy: no need to wait for the other.
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Check);
    assert!(outcome.success, "{outcome:?}");
    // Taken between our look and pacman's.
    std::fs::remove_file(fake.tools.lock()).unwrap();
    fake.pacman(&[
        refresh(),
        answer(&plan_update(), PLAN),
        answer(DOWNLOAD, DOWNLOAD_UPDATE),
        answer(UPDATE, LOCK_BUSY),
    ]);
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Update);
    assert_eq!(outcome.code, "locked");
}

#[test]
fn install_and_remove_with_snapshots_of_their_own_reason() {
    let fake = Fake::new("store");
    fake.pacman(&[
        answer("-Qu", OUTDATED_NONE),
        answer(&plan_install("sl"), PLAN_INSTALL),
        answer(GET_SL, DOWNLOAD_INSTALL),
        answer(INSTALL_SL, INSTALL_OK),
        answer(&plan_remove("sl"), PLAN_REMOVE),
        answer(REMOVE_SL, REMOVE_OK),
    ]);
    let snaps = FakeSnapshots::btrfs();
    let (installed, _) = run(&fake, &snaps, Operation::Install(vec!["sl".into()]));
    assert!(installed.success, "{installed:?}");
    assert_eq!(installed.changed, ["sl"]);
    assert_eq!(installed.effect, Effect::None);
    let (removed, sink) = run(&fake, &snaps, Operation::Remove(vec!["sl".into()]));
    assert!(removed.success, "{removed:?}");
    assert_eq!(removed.changed, ["sl"]);
    assert_eq!(removed.snapshot, "niwoe-20261220-143005-remove");
    assert_eq!(
        *snaps.taken.lock().unwrap(),
        [Reason::Install, Reason::Remove]
    );
    // Neither refreshes an index.
    assert!(!fake.calls().iter().any(|c| c.contains("-Sy")));
    assert!(sink
        .phases
        .lock()
        .unwrap()
        .contains(&(Phase::Removing, false)));
    assert!(fake.marker().is_none());
}

#[test]
fn nothing_to_do_is_a_success_without_snapshot() {
    let fake = Fake::new("uptodate");
    fake.pacman(&[refresh(), answer(&plan_update(), EMPTY_OK)]);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, _) = run(&fake, &snaps, Operation::Update);
    assert!(outcome.success);
    assert_eq!(outcome.code, "up-to-date");
    assert!(snaps.taken.lock().unwrap().is_empty());
}
