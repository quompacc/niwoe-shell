//! Whole operations against a fake pacman (`job_fake.rs`): cancel, failed
//! downloads, half updates, protected packages, kernels; and one test
//! against the real pacman for a container.

use super::fake::*;
use super::*;

/// A partial update breaks Arch: nothing new goes on top of one.
#[test]
fn nothing_is_installed_on_top_of_a_half_update() {
    let fake = Fake::new("half");
    fake.pacman(&[answer("-Qu", OUTDATED)]);
    let (outcome, _) = run(
        &fake,
        &FakeSnapshots::btrfs(),
        Operation::Install(vec!["sl".into()]),
    );
    assert_eq!(outcome.code, "update-first");
    assert_eq!(outcome.detail, "archlinux-keyring, nano");
    assert_eq!(fake.calls(), ["pacman -Qu"]);
    // What the administrator keeps back is no half update.
    let fake = Fake::new("held");
    fake.pacman(&[
        answer("-Qu", "nano 8.6-1 -> 9.4-1 [ignored]\nexit=0\n"),
        answer(&plan_install("sl"), PLAN_INSTALL),
        answer(GET_SL, DOWNLOAD_INSTALL),
        answer(INSTALL_SL, INSTALL_OK),
    ]);
    let (outcome, _) = run(
        &fake,
        &FakeSnapshots::btrfs(),
        Operation::Install(vec!["sl".into()]),
    );
    assert!(outcome.success, "{outcome:?}");
}

#[test]
fn a_version_the_servers_no_longer_have_asks_for_the_update() {
    let fake = Fake::new("gone");
    fake.pacman(&[
        answer("-Qu", OUTDATED_NONE),
        answer(&plan_install("sl"), PLAN_INSTALL),
        answer(GET_SL, DOWNLOAD_GONE),
    ]);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, _) = run(&fake, &snaps, Operation::Install(vec!["sl".into()]));
    assert_eq!(outcome.code, "update-first");
    assert!(snaps.taken.lock().unwrap().is_empty());
    assert!(!fake.changed());
}

/// pacman takes a group's name and whatever provides a name.
#[test]
fn only_what_was_asked_for_is_installed() {
    let fake = Fake::new("group");
    fake.pacman(&[
        answer("-Qu", OUTDATED_NONE),
        answer("-Q", INSTALLED),
        answer(&plan_install("games"), PLAN_INSTALL),
        answer(&plan_install("nixgibts"), NOT_FOUND),
    ]);
    for name in ["games", "nixgibts"] {
        let op = Operation::Install(vec![name.into()]);
        let (outcome, _) = run(&fake, &FakeSnapshots::btrfs(), op);
        assert_eq!(outcome.code, "not-found", "{name}");
        assert!(outcome.detail.contains(name));
    }
    assert!(!fake.changed());
}

#[test]
fn cancel_during_the_download_changes_nothing() {
    let fake = Fake::new("canceldl");
    fake.pacman(&[
        refresh(),
        answer(&plan_update(), PLAN),
        Answer {
            delay: 30,
            ..answer(DOWNLOAD, DOWNLOAD_UPDATE)
        },
    ]);
    let started = std::time::Instant::now();
    let (outcome, _) = run_cancel_at(&fake, Operation::Update, Phase::Downloading);
    assert_eq!(outcome.code, "cancelled");
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
    assert!(!fake.changed() && !fake.adopted());
}

/// The finding H1: pacman's output arrives in blocks (here: all of it at
/// the end, after a pause). A cancel while the transaction runs must not
/// stop it, whatever the output says or does not say yet.
#[test]
fn cancel_during_the_transaction_is_refused_even_without_output() {
    let fake = Fake::new("canceltx");
    fake.pacman(&[
        refresh(),
        answer(&plan_update(), PLAN),
        answer(DOWNLOAD, DOWNLOAD_UPDATE),
        Answer {
            delay: 2,
            sets: Some("transaction-ran"),
            ..answer(UPDATE, DONE)
        },
    ]);
    let (outcome, sink) = run_cancel_at(&fake, Operation::Update, Phase::Unpacking);
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(outcome.changed, ["linux", "nano"]);
    assert!(fake.dir.join("transaction-ran").exists());
    assert!(sink
        .phases
        .lock()
        .unwrap()
        .contains(&(Phase::Unpacking, false)));
}

#[test]
fn removing_is_never_cancellable() {
    let fake = Fake::new("cancelrm");
    fake.pacman(&[
        answer(&plan_remove("sl"), PLAN_REMOVE),
        Answer {
            delay: 1,
            ..answer(REMOVE_SL, REMOVE_OK)
        },
    ]);
    let (outcome, sink) =
        run_cancel_at(&fake, Operation::Remove(vec!["sl".into()]), Phase::Removing);
    assert!(outcome.success, "{outcome:?}");
    let phases = sink.phases.lock().unwrap();
    assert!(phases.iter().all(|p| p.0 != Phase::Removing || !p.1));
}

#[test]
fn a_damaged_or_missing_download_stops_before_any_change() {
    for (tag, text, code) in [
        ("dlbad", DAMAGED, "signature"),
        ("dlgone", DOWNLOAD_GONE, "network"),
    ] {
        let fake = Fake::new(tag);
        fake.pacman(&[
            refresh(),
            answer(&plan_update(), PLAN),
            answer(DOWNLOAD, text),
        ]);
        let snaps = FakeSnapshots::btrfs();
        let (outcome, _) = run(&fake, &snaps, Operation::Update);
        assert_eq!(outcome.code, code);
        assert!(snaps.taken.lock().unwrap().is_empty());
        assert!(!fake.changed() && !fake.adopted());
    }
}

#[test]
fn an_attempt_that_changes_nothing_costs_no_snapshot() {
    let fake = Fake::new("snapcost");
    standard_update(&fake);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, _) = cancel_at(&fake, &snaps, Operation::Update, Phase::Downloading);
    assert_eq!(outcome.code, "cancelled");
    assert!(snaps.taken.lock().unwrap().is_empty());
    // Cancelled right after the snapshot: it goes again, nothing else does.
    let (outcome, _) = cancel_at(&fake, &snaps, Operation::Update, Phase::Snapshot);
    assert_eq!(outcome.code, "cancelled");
    assert_eq!(outcome.snapshot, "");
    assert_eq!(*snaps.tidied.lock().unwrap(), ["discard"]);
    assert!(!fake.changed() && !fake.adopted());
    let (outcome, _) = run(&fake, &snaps, Operation::Update);
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(*snaps.tidied.lock().unwrap(), ["discard", "prune 5"]);
}

#[test]
fn a_full_boot_partition_stops_a_kernel_update_before_any_change() {
    let fake = Fake::new("bootfull");
    standard_update(&fake);
    let snaps = FakeSnapshots {
        boot_free: Some(100 << 20),
        ..FakeSnapshots::btrfs()
    };
    let (outcome, _) = run(&fake, &snaps, Operation::Update);
    assert_eq!(outcome.code, "boot-full");
    assert!(!fake.changed() && !fake.adopted());
    assert!(snaps.taken.lock().unwrap().is_empty());
}

#[test]
fn a_kernel_without_its_files_in_boot_is_no_success() {
    let fake = Fake::new("noinitramfs");
    standard_update(&fake);
    let snaps = FakeSnapshots::btrfs();
    let code = || run(&fake, &snaps, Operation::Update).0.code;
    let kernel = |package: &str, version: &str| {
        let dir = fake.tools.db.join("local").join(package);
        std::fs::create_dir_all(&dir).unwrap();
        let files = format!(
            "%FILES%\nusr/\nusr/lib/modules/{version}/\nusr/lib/modules/{version}/vmlinuz\n"
        );
        std::fs::write(dir.join("files"), files).unwrap();
    };
    std::fs::create_dir_all(&fake.tools.boot).unwrap();
    let boot = |name: &str, data: &str| std::fs::write(fake.tools.boot.join(name), data).unwrap();
    // One that this update does not touch is not asked about.
    kernel("linux-lts-6.18.1-1", "6.18.1-1-lts");
    assert_eq!(code(), "");
    kernel("linux-7.3.11.arch1-2", "7.3.11-arch1-2");
    assert_eq!(code(), "kernel-not-ready");
    boot("vmlinuz-7.3.11-arch1-2", "kernel");
    boot("initramfs-7.3.11-arch1-2.img", "");
    assert_eq!(code(), "kernel-not-ready");
    boot("initramfs-7.3.11-arch1-2.img", "data");
    assert_eq!(code(), "");
}

#[test]
fn a_failed_script_is_told_in_the_log() {
    let fake = Fake::new("script");
    fake.pacman(&[
        answer("-Qu", OUTDATED_NONE),
        answer(&plan_install("sl"), PLAN_INSTALL),
        answer(GET_SL, DOWNLOAD_INSTALL),
        answer(INSTALL_SL, SCRIPT_FAIL),
    ]);
    let op = Operation::Install(vec!["sl".into()]);
    let (outcome, sink) = run(&fake, &FakeSnapshots::btrfs(), op);
    assert!(outcome.success, "{outcome:?}");
    let log = sink.log.lock().unwrap();
    assert!(log
        .iter()
        .any(|l| l.starts_with("Nicht alles eingerichtet")));
}

#[test]
fn protected_packages_are_never_removed() {
    let fake = Fake::new("protected");
    fake.pacman(&[answer(
        &plan_remove("base"),
        "base|3-3|local|0\nsystemd|261-1|local|1\nsl|5.05-6|local|27833\nexit=0\n",
    )]);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, _) = run(&fake, &snaps, Operation::Remove(vec!["base".into()]));
    assert_eq!(outcome.code, "protected");
    assert_eq!(outcome.detail, "base, systemd");
    assert!(snaps.taken.lock().unwrap().is_empty());
    assert!(!fake.changed());
}

/// Against the real pacman, as root in a throwaway Arch container with
/// network (never on a real system): `NIWOE_PKGD_REAL_PACMAN=1`, run with
/// `--ignored`. The container script puts an old `nano` in place first.
/// Looking leaves the system's index alone, a cancelled download changes
/// nothing, the update brings the new version, a cancel during a change is
/// refused, and `pacman` cannot be removed.
#[test]
#[ignore]
fn real_pacman_in_a_container() {
    if std::env::var_os("NIWOE_PKGD_REAL_PACMAN").is_none() {
        return;
    }
    let mut tools = Tools::system();
    tools.output = std::env::temp_dir().join("niwoe-pkgd-real-out");
    let version = |name: &str| {
        let out = std::process::Command::new("pacman")
            .args(["-Q", name])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout).trim().to_string()
    };
    let index = || {
        let meta = std::fs::metadata("/var/lib/pacman/sync/core.db").unwrap();
        (meta.modified().unwrap(), meta.len())
    };
    let run_real = |op: Operation, cancel_at: Option<Phase>| {
        let control = std::sync::Arc::new(Control::default());
        let sink = Recorder {
            cancel_at: cancel_at.map(|p| (p, control.clone())),
            ..Recorder::default()
        };
        let outcome = Job::new(&tools, &FakeSnapshots::none(), &sink, &control).run(&op);
        println!("{op:?}: {outcome:?}");
        for line in sink.log.lock().unwrap().iter() {
            println!("  | {line}");
        }
        outcome
    };
    let (old, before) = (version("nano"), index());
    let outcome = run_real(Operation::Check, None);
    let nano = outcome.entries.iter().find(|e| e.name == "nano").unwrap();
    assert_eq!(old, format!("nano {}", nano.current));
    let outcome = run_real(Operation::Update, Some(Phase::Downloading));
    assert_eq!(outcome.code, "cancelled");
    assert_eq!((version("nano"), index()), (old.clone(), before));
    let outcome = run_real(Operation::Update, None);
    assert!(outcome.success, "{outcome:?}");
    assert!(outcome.changed.contains(&"nano".to_string()));
    assert_eq!(version("nano"), format!("nano {}", nano.new));
    assert_eq!(run_real(Operation::Update, None).code, "up-to-date");

    let figlet = vec!["figlet".to_string()];
    let outcome = run_real(Operation::Install(figlet.clone()), Some(Phase::Unpacking));
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(outcome.changed, ["figlet"]);
    let outcome = run_real(Operation::Remove(figlet), Some(Phase::Removing));
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(version("figlet"), "");
    for name in ["base-devel", "nixgibts"] {
        let outcome = run_real(Operation::Install(vec![name.into()]), None);
        assert!(!outcome.success || name == "base-devel", "{outcome:?}");
    }
    let outcome = run_real(Operation::Remove(vec!["pacman".into()]), None);
    assert!(!outcome.success);
    assert!(version("pacman").starts_with("pacman "));
}
