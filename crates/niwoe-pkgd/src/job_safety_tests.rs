//! Whole operations against fake xbps programs (`job_fake.rs`): cancel,
//! download, repair after a dead run, protected packages; and one test
//! against real xbps for a container.

use super::fake::*;
use super::*;

#[test]
fn cached_files_are_not_fetched_again() {
    let fake = Fake::new("cached");
    standard_update(&fake);
    std::fs::create_dir_all(&fake.tools.cache).unwrap();
    for file in [
        "cairo-1.18.6_1.x86_64.xbps",
        "cairo-1.18.6_1.x86_64.xbps.sig2",
        "glib-2.88.3_3.x86_64.xbps",
        "glib-2.88.3_3.x86_64.xbps.sig2",
        "linux6.18-6.18.69_1.x86_64.xbps",
    ] {
        std::fs::write(fake.tools.cache.join(file), "x").unwrap();
    }
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Update(vec![]));
    assert!(outcome.success, "{outcome:?}");
    let fetched: Vec<_> = fake
        .calls()
        .into_iter()
        .filter(|c| c.starts_with("xbps-fetch"))
        .collect();
    assert_eq!(
        fetched,
        [
            "xbps-fetch https://repo-de.voidlinux.org/current/linux6.18-6.18.69_1.x86_64.xbps \
https://repo-de.voidlinux.org/current/linux6.18-6.18.69_1.x86_64.xbps.sig2"
        ]
    );
}

#[test]
fn an_own_cache_directory_leaves_the_download_to_xbps() {
    let fake = Fake::new("owncache");
    standard_update(&fake);
    std::fs::create_dir_all(&fake.tools.conf_dirs[0]).unwrap();
    std::fs::write(
        fake.tools.conf_dirs[0].join("cache.conf"),
        "cachedir=/srv/x\n",
    )
    .unwrap();
    let (outcome, sink) = run(&fake, &FakeSnapshots::none(), Operation::Update(vec![]));
    assert!(outcome.success, "{outcome:?}");
    assert!(!fake.calls().iter().any(|c| c.starts_with("xbps-fetch")));
    assert!(sink
        .log
        .lock()
        .unwrap()
        .iter()
        .any(|l| l.contains("Eigener Paket-Cache")));
}

#[test]
fn cancel_during_the_download_changes_nothing() {
    let fake = Fake::new("canceldl");
    standard_update(&fake);
    fake.fetcher(true);
    let started = std::time::Instant::now();
    let (outcome, _) = run_cancel_at(&fake, Operation::Update(vec![]), Phase::Downloading);
    assert_eq!(outcome.code, "cancelled");
    assert!(started.elapsed() < std::time::Duration::from_secs(20));
    assert!(!fake.calls().iter().any(|c| c.contains("-y")));
}

#[test]
fn cancel_during_the_transaction_is_refused_even_without_output() {
    let fake = Fake::new("canceltx");
    fake.fetcher(false);
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            answer("-n -u", DRY_UPDATE),
            Answer {
                delay: 2,
                sets: Some("transaction-ran"),
                ..answer("-y -u", UPDATE_OK)
            },
        ],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
    let (outcome, sink) = run_cancel_at(&fake, Operation::Update(vec![]), Phase::Unpacking);
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(outcome.changed, ["cairo", "linux6.18"]);
    assert!(fake.dir.join("transaction-ran").exists());
    let phases = sink.phases.lock().unwrap();
    assert!(phases.contains(&(Phase::Unpacking, false)));
}

#[test]
fn removing_is_never_cancellable() {
    let fake = Fake::new("cancelrm");
    fake.program(
        &fake.tools.remove,
        &[
            answer("-n -R -- sl", DRY_REMOVE),
            Answer {
                delay: 1,
                ..answer("-y -R -- sl", REMOVE_OK)
            },
        ],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
    let (outcome, sink) =
        run_cancel_at(&fake, Operation::Remove(vec!["sl".into()]), Phase::Removing);
    assert!(outcome.success, "{outcome:?}");
    let phases = sink.phases.lock().unwrap();
    assert!(phases.iter().all(|p| p.0 != Phase::Removing || !p.1));
}

#[test]
fn a_failed_download_is_a_network_error_before_any_change() {
    let fake = Fake::new("dlfail");
    standard_update(&fake);
    fake.program(
        &fake.tools.fetch,
        &[answer(
            &FETCH_UPDATE["xbps-fetch ".len()..],
            "ERROR: xbps-fetch: failed to fetch: https://repo-de.voidlinux.org/current/cairo-1.18.6_1.x86_64.xbps: Connection refused\nexit=1\n",
        )],
    );
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Update(vec![]));
    assert_eq!(outcome.code, "network");
    assert!(!fake.calls().iter().any(|c| c.contains("-y")));
}

#[test]
fn cancel_before_the_transaction_changes_nothing() {
    let fake = Fake::new("cancel");
    standard_update(&fake);
    let sink = Recorder::default();
    let control = Control::default();
    control.request_cancel();
    let snaps = FakeSnapshots::none();
    let outcome = Job::new(&fake.tools, &snaps, &sink, &control).run(&Operation::Update(vec![]));
    assert_eq!(outcome.code, "cancelled");
    assert!(!fake.calls().iter().any(|c| c.contains("-y")));
}

#[test]
fn packages_left_unconfigured_are_finished_first() {
    let fake = Fake::new("repair");
    standard_update(&fake);
    fake.program(
        &fake.tools.query,
        &[
            Answer {
                when: &["-reconfigured"],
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
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Update(vec![]));
    assert!(outcome.success, "{outcome:?}");
    let calls = fake.calls();
    assert_eq!(
        calls[..4],
        [
            "xbps-query -l",
            "xbps-query -l",
            "xbps-reconfigure -a",
            "xbps-query -l"
        ]
    );
    assert_eq!(calls[4], "xbps-install -S");

    // When it cannot be finished, nothing new is installed on top; an
    // update goes on (it may bring the fixed package) and says what is open.
    let fake = Fake::new("repairfail");
    standard_update(&fake);
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED_OPEN)]);
    fake.program(&fake.tools.reconfigure, &[answer("-a", EMPTY_OK)]);
    let (outcome, _) = run(
        &fake,
        &FakeSnapshots::none(),
        Operation::Install(vec!["sl".into()]),
    );
    assert_eq!(outcome.code, "configure-failed");
    assert_eq!(outcome.detail, "cairo");
    assert!(!fake.calls().iter().any(|c| c.starts_with("xbps-install")));
    let (outcome, _) = run(&fake, &FakeSnapshots::none(), Operation::Update(vec![]));
    assert_eq!(outcome.code, "configure-failed");
    assert_eq!(outcome.changed, ["cairo", "linux6.18"]);
}

#[test]
fn an_attempt_that_changes_nothing_costs_no_snapshot() {
    let fake = Fake::new("snapcost");
    standard_update(&fake);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, _) = cancel_at(&fake, &snaps, Operation::Update(vec![]), Phase::Downloading);
    assert_eq!(outcome.code, "cancelled");
    assert!(snaps.taken.lock().unwrap().is_empty());
    // Cancelled right after the snapshot: it goes again, nothing else does.
    let (outcome, _) = cancel_at(&fake, &snaps, Operation::Update(vec![]), Phase::Snapshot);
    assert_eq!(outcome.code, "cancelled");
    assert_eq!(outcome.snapshot, "");
    assert_eq!(*snaps.tidied.lock().unwrap(), ["discard"]);
    assert!(!fake.calls().iter().any(|c| c.contains("-y")));
    let (outcome, _) = run(&fake, &snaps, Operation::Update(vec![]));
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
    let (outcome, _) = run(&fake, &snaps, Operation::Update(vec![]));
    assert_eq!(outcome.code, "boot-full");
    assert!(!fake
        .calls()
        .iter()
        .any(|c| c.contains("-y") || c.contains("fetch")));
    assert!(snaps.taken.lock().unwrap().is_empty());
}

#[test]
fn old_kernels_go_after_a_successful_update() {
    let fake = Fake::new("oldkernels");
    standard_update(&fake);
    fake.program(
        &fake.tools.vkpurge,
        &[
            answer("list", "6.18.60_1\n6.18.61_1\n6.18.66_1\nexit=0\n"),
            answer("rm 6.18.60_1", EMPTY_OK),
            answer("rm 6.18.60_1 6.18.61_1", EMPTY_OK),
        ],
    );
    let last = || fake.calls().last().cloned().unwrap();
    let own_boot = |kernels| FakeSnapshots {
        boot_free: Some(1 << 30),
        kernels,
        ..FakeSnapshots::btrfs()
    };
    // `/boot` inside the snapshots: they bring their kernels along.
    let (outcome, _) = run(&fake, &FakeSnapshots::btrfs(), Operation::Update(vec![]));
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(last(), "vkpurge rm 6.18.60_1 6.18.61_1");
    // `/boot` of its own: what a snapshot starts with stays.
    let snaps = own_boot(Some(vec!["6.18.61_1".into()]));
    run(&fake, &snaps, Operation::Update(vec![]));
    assert_eq!(last(), "vkpurge rm 6.18.60_1");
    // Snapshots not readable: nothing goes, the update is still fine.
    let (outcome, _) = run(&fake, &own_boot(None), Operation::Update(vec![]));
    assert!(outcome.success);
    assert_eq!(last(), "xbps-query -l");
}

#[test]
fn no_kernel_goes_when_the_new_one_cannot_start() {
    let fake = Fake::new("keepkernels");
    standard_update(&fake);
    fake.program(&fake.tools.vkpurge, &[answer("list", EMPTY_OK)]);
    std::fs::create_dir_all(&fake.tools.boot).unwrap();
    std::fs::write(fake.tools.boot.join("vmlinuz-6.18.69_1"), "kernel").unwrap();
    let (outcome, _) = run(&fake, &FakeSnapshots::btrfs(), Operation::Update(vec![]));
    assert_eq!(outcome.code, "kernel-not-ready");
    assert!(!fake.calls().iter().any(|c| c.starts_with("vkpurge")));
}

#[test]
fn a_kernel_without_initramfs_is_no_success() {
    let fake = Fake::new("noinitramfs");
    standard_update(&fake);
    std::fs::create_dir_all(&fake.tools.boot).unwrap();
    let boot = |name: &str, data: &str| std::fs::write(fake.tools.boot.join(name), data).unwrap();
    boot("vmlinuz-6.18.69_1", "kernel");
    let snaps = FakeSnapshots::btrfs();
    let (outcome, _) = run(&fake, &snaps, Operation::Update(vec![]));
    assert!(!outcome.success);
    assert_eq!(outcome.code, "kernel-not-ready");
    assert_eq!(outcome.detail, "6.18.69_1");
    assert_eq!(outcome.snapshot, "niwoe-20261220-143005-update");
    boot("initramfs-6.18.69_1.img", "");
    let (outcome, _) = run(&fake, &snaps, Operation::Update(vec![]));
    assert_eq!(outcome.code, "kernel-not-ready");
    boot("initramfs-6.18.69_1.img", "data");
    let (outcome, _) = run(&fake, &snaps, Operation::Update(vec![]));
    assert!(outcome.success, "{outcome:?}");
}

/// `xbps-install -u NAME` would install it, while the administrator was
/// asked about updates.
#[test]
fn an_update_never_installs_something_new() {
    let fake = Fake::new("notinstalled");
    standard_update(&fake);
    let (outcome, _) = run(
        &fake,
        &FakeSnapshots::btrfs(),
        Operation::Update(vec!["cairo".into(), "sl".into()]),
    );
    assert_eq!(outcome.code, "not-installed");
    assert_eq!(outcome.detail, "sl");
    assert!(!fake.calls().iter().any(|c| c.starts_with("xbps-install")));
}

#[test]
fn protected_packages_are_never_removed() {
    let fake = Fake::new("protected");
    fake.program(
        &fake.tools.remove,
        &[answer(
            "-n -R -- base-system",
            "base-system-0.114_2 remove x86_64 https://r/current 0 0\n\
             glibc-2.41_1 remove x86_64 https://r/current 0 0\n\
             sl-5.05_1 remove x86_64 https://r/current 0 0\nexit=0\n",
        )],
    );
    fake.program(
        &fake.tools.install,
        &[
            answer("-S", SYNC_OK),
            answer(
                "-n -- other-init",
                "other-init-1_1 install x86_64 https://r/current 1 1\n\
                 runit-void-20250101_1 remove x86_64 https://r/current 0 0\nexit=0\n",
            ),
        ],
    );
    fake.program(&fake.tools.query, &[answer("-l", INSTALLED)]);
    let snaps = FakeSnapshots::btrfs();
    let (outcome, _) = run(&fake, &snaps, Operation::Remove(vec!["base-system".into()]));
    assert_eq!(outcome.code, "protected");
    assert_eq!(outcome.detail, "base-system, glibc");
    let (outcome, _) = run(&fake, &snaps, Operation::Install(vec!["other-init".into()]));
    assert_eq!(outcome.code, "protected");
    assert_eq!(outcome.detail, "runit-void");
    assert!(snaps.taken.lock().unwrap().is_empty());
    assert!(!fake.calls().iter().any(|c| c.contains("-y")));
}

/// Against real xbps, as root in a throwaway Void container with network
/// (never on a real system): `NIWOE_PKGD_REAL_XBPS=1`, run with
/// `--ignored`. Install with a cancel at the transaction's start (refused,
/// the package is installed), install with a cancel during the download
/// (nothing installed), remove with a cancel (refused), and a protected
/// removal (refused before anything changes).
#[test]
#[ignore]
fn real_xbps_in_a_container() {
    if std::env::var_os("NIWOE_PKGD_REAL_XBPS").is_none() {
        return;
    }
    let mut tools = Tools::system();
    tools.output = std::env::temp_dir().join("niwoe-pkgd-real-out");
    let installed = |name: &str| {
        std::process::Command::new("xbps-query")
            .arg(name)
            .output()
            .unwrap()
            .status
            .success()
    };
    let run_real = |op: Operation, cancel_at: Option<Phase>| {
        let control = std::sync::Arc::new(Control::default());
        let sink = Recorder {
            cancel_at: cancel_at.map(|p| (p, control.clone())),
            ..Recorder::default()
        };
        let snaps = FakeSnapshots::none();
        let outcome = Job::new(&tools, &snaps, &sink, &control).run(&op);
        println!("{op:?}: {outcome:?}");
        for line in sink.log.lock().unwrap().iter() {
            println!("  | {line}");
        }
        outcome
    };
    let figlet = vec!["figlet".to_string()];
    for f in std::fs::read_dir("/var/cache/xbps").unwrap().flatten() {
        if f.file_name().to_string_lossy().starts_with("figlet-") {
            std::fs::remove_file(f.path()).unwrap();
        }
    }
    let _ = std::process::Command::new("xbps-remove")
        .args(["-Ry", "figlet"])
        .status();

    let outcome = run_real(Operation::Install(figlet.clone()), Some(Phase::Downloading));
    assert_eq!(outcome.code, "cancelled");
    assert!(!installed("figlet"));

    let outcome = run_real(Operation::Install(figlet.clone()), Some(Phase::Unpacking));
    assert!(outcome.success, "{outcome:?}");
    assert_eq!(outcome.changed, ["figlet"]);
    assert!(installed("figlet"));
    let cached = std::fs::read_dir("/var/cache/xbps")
        .unwrap()
        .flatten()
        .filter(|f| f.file_name().to_string_lossy().starts_with("figlet-"))
        .count();
    assert_eq!(cached, 2, "package and signature from the download step");

    let outcome = run_real(Operation::Remove(figlet.clone()), Some(Phase::Removing));
    assert!(outcome.success, "{outcome:?}");
    assert!(!installed("figlet"));

    // The container has no base-system, and xbps itself refuses to remove
    // what others need. A NIWOE package nothing depends on (the container
    // script installs `niwoe-probe` from a local repository) is refused by
    // the service.
    if installed("niwoe-probe") {
        let outcome = run_real(Operation::Remove(vec!["niwoe-probe".into()]), None);
        assert_eq!(outcome.code, "protected");
        assert!(installed("niwoe-probe"));
    }
}
