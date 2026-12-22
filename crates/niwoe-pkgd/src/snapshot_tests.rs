//! Tests of `snapshot.rs`.

use super::*;
use std::time::Duration;

#[test]
fn ioctl_numbers_match_the_kernel_headers() {
    assert_eq!(std::mem::size_of::<VolArgsV2>(), 4096);
    assert_eq!(std::mem::size_of::<VolArgs>(), 4096);
    assert_eq!(SNAP_CREATE_V2, 0x5000_9417);
    assert_eq!(SNAP_DESTROY, 0x5000_940F);
}

#[test]
fn names_carry_utc_time_and_reason() {
    let t = UNIX_EPOCH + Duration::from_secs(1_797_777_005); // 2026-12-20 14:30:05 UTC
    assert_eq!(name_for(t, Reason::Update), "niwoe-20261220-143005-update");
    assert_eq!(
        name_for(UNIX_EPOCH, Reason::Install),
        "niwoe-19700101-000000-install"
    );
    let leap = UNIX_EPOCH + Duration::from_secs(1_709_164_800); // 2024-02-29
    assert_eq!(
        name_for(leap, Reason::Remove),
        "niwoe-20240229-000000-remove"
    );
    assert!(is_ours(&name_for(t, Reason::Remove)));
}

#[test]
fn only_our_exact_names_count() {
    assert!(is_ours("niwoe-20261220-143005-update"));
    assert!(is_ours("niwoe-20261220-143005-update-2"));
    for other in [
        "niwoe-20261220-143005",
        "niwoe-2026122-143005-update",
        "niwoe-20261220-143005-backup",
        "niwoe-20261220-143005-update-",
        "niwoe-20261220-143005-update-x",
        "niwoe-20261220-143005-update-2-3",
        "snapper-1",
        "1",
        "@",
        "niwoe-",
    ] {
        assert!(!is_ours(other), "{other}");
    }
}

#[test]
fn pruning_keeps_the_newest_of_ours_only() {
    let existing: Vec<String> = [
        "niwoe-20261201-100000-update",
        "niwoe-20261220-090000-install",
        "keep-me",
        "niwoe-20261105-100000-update",
        "niwoe-20261210-100000-remove",
        "niwoe-20261215-100000-update",
        "niwoe-20261218-100000-update",
        "niwoe-20261218-100000-update-2",
    ]
    .map(String::from)
    .to_vec();
    let taken = "niwoe-20261220-090000-install";
    assert_eq!(
        to_prune(&existing, KEEP, taken).unwrap(),
        vec![
            "niwoe-20261105-100000-update",
            "niwoe-20261201-100000-update"
        ]
    );
    assert!(to_prune(&existing, 50, taken).unwrap().is_empty());
    // The one just taken stays, whatever `keep` says.
    assert_eq!(to_prune(&existing, 0, taken).unwrap().len(), 6);
}

#[test]
fn store_installs_do_not_push_out_the_update_snapshots() {
    let mut existing: Vec<String> = (1..=3)
        .map(|d| format!("niwoe-2026120{d}-100000-update"))
        .collect();
    for d in 10..=16 {
        let taken = format!("niwoe-202612{d}-100000-install");
        existing.push(taken.clone());
        let old = to_prune(&existing, KEEP, &taken).unwrap();
        existing.retain(|n| !old.contains(n));
    }
    assert_eq!(
        existing,
        [
            "niwoe-20261201-100000-update",
            "niwoe-20261202-100000-update",
            "niwoe-20261203-100000-update",
            "niwoe-20261215-100000-install",
            "niwoe-20261216-100000-install",
        ]
    );
}

#[test]
fn a_wrong_clock_prunes_nothing() {
    let existing: Vec<String> = [
        "niwoe-20261218-100000-update",
        "niwoe-20261219-100000-update",
        "niwoe-20261220-100000-update",
        "niwoe-20261221-100000-update",
        "niwoe-20261222-100000-update",
        "niwoe-20000101-000005-update",
    ]
    .map(String::from)
    .to_vec();
    // The clock went back to 2000: the new snapshot looks oldest.
    let note = to_prune(&existing, KEEP, "niwoe-20000101-000005-update").unwrap_err();
    assert!(note.contains("Uhr"), "{note}");
}

#[test]
fn the_snapshot_directory_is_closed_to_others() {
    use std::os::unix::fs::{MetadataExt, PermissionsExt};
    let root = std::env::temp_dir().join(format!("niwoe-snapdir-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    // Missing: created 0700.
    snapshot_dir(&root.join("new")).unwrap();
    assert_eq!(
        std::fs::metadata(root.join("new")).unwrap().mode() & 0o777,
        0o700
    );
    // 0755 from an earlier setup: closed to 0700.
    let open = root.join("open");
    std::fs::create_dir(&open).unwrap();
    std::fs::set_permissions(&open, std::fs::Permissions::from_mode(0o755)).unwrap();
    snapshot_dir(&open).unwrap();
    assert_eq!(std::fs::metadata(&open).unwrap().mode() & 0o777, 0o700);
    // Writable for others: refused, not repaired.
    let shared = root.join("shared");
    std::fs::create_dir(&shared).unwrap();
    std::fs::set_permissions(&shared, std::fs::Permissions::from_mode(0o777)).unwrap();
    assert!(snapshot_dir(&shared).is_err());
    // A link: refused.
    std::os::unix::fs::symlink(&open, root.join("link")).unwrap();
    assert!(snapshot_dir(&root.join("link")).is_err());
    std::fs::remove_dir_all(&root).unwrap();
}

/// Needs root and a Btrfs mount: `NIWOE_PKGD_BTRFS_TEST=/mnt/x`
/// (a scratch file system, e.g. on a loop file). Run with `--ignored`.
#[test]
#[ignore]
fn real_btrfs_snapshots_on_a_scratch_file_system() {
    let Some(mount) = std::env::var_os("NIWOE_PKGD_BTRFS_TEST") else {
        return;
    };
    let mount = Path::new(&mount);
    support(mount).expect("the test mount is Btrfs");
    std::fs::write(mount.join("etc-file"), b"before").unwrap();
    let dir = mount.join(".snapshots");
    let start = UNIX_EPOCH + Duration::from_secs(1_797_777_005);
    let mut names = Vec::new();
    for i in 0..7u64 {
        let name = take_in(
            mount,
            &dir,
            Reason::Update,
            start + Duration::from_secs(i * 60),
        )
        .unwrap();
        println!("{name} {:?}", prune_in(&dir, KEEP, &name));
        names.push(name);
    }
    // Same second again: a suffix, not a failure.
    let twin = take_in(
        mount,
        &dir,
        Reason::Update,
        start + Duration::from_secs(6 * 60),
    )
    .unwrap();
    assert_eq!(twin, format!("{}-2", names[6]));
    prune_in(&dir, KEEP, &twin);
    let mut left: Vec<String> = list(&dir).into_iter().filter(|n| is_ours(n)).collect();
    left.sort();
    assert_eq!(left.len(), KEEP);
    assert!(!left.contains(&names[0]) && !left.contains(&names[2]));
    // Read-only, and it holds the state of its time.
    let snap = dir.join(&names[6]);
    assert_eq!(std::fs::read(snap.join("etc-file")).unwrap(), b"before");
    let err = std::fs::write(snap.join("new"), b"x").unwrap_err();
    assert_eq!(err.raw_os_error(), Some(libc::EROFS));
    // A foreign snapshot in the same place is never pruned.
    let fd = snapshot_dir(&dir).unwrap();
    create(mount, &fd, "other-tool-1").unwrap();
    let last = take_in(
        mount,
        &dir,
        Reason::Install,
        start + Duration::from_secs(3600),
    )
    .unwrap();
    prune_in(&dir, KEEP, &last);
    assert!(discard_in(&dir, "other-tool-1").is_err());
    discard_in(&dir, &last).unwrap();
    assert!(!list(&dir).contains(&last));
    assert!(list(&dir).contains(&"other-tool-1".to_string()));
    for name in list(&dir) {
        destroy(&fd, &name).unwrap();
    }
    assert!(list(&dir).is_empty());
}

#[test]
fn the_test_machine_root_is_some_file_system() {
    // Only checks that the call works; the type depends on the host.
    let _ = support(Path::new("/"));
    assert!(free_bytes(Path::new("/")).is_some());
    assert!(support(Path::new("/does/not/exist")).is_err());
}

#[test]
fn a_name_gives_its_time_back() {
    let time = UNIX_EPOCH + std::time::Duration::from_secs(1_797_942_509);
    let name = name_for(time, Reason::Update);
    assert_eq!(time_of(&name), Some(1_797_942_509), "{name}");
    assert_eq!(time_of("niwoe-x"), None);
    let shown = local_time(&name).unwrap();
    assert_eq!(shown.len(), "22.12.2026, 13:28".len(), "{shown}");
}

#[test]
fn the_list_holds_ours_only_newest_first() {
    let dir = std::env::temp_dir().join(format!("niwoe-list-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    for name in [
        "niwoe-20261220-100000-update",
        "niwoe-20261222-100000-install",
        "snapper-1",
        "niwoe-20261221-100000-remove",
    ] {
        std::fs::create_dir_all(dir.join(name)).unwrap();
    }
    assert_eq!(
        list_in(&dir),
        [
            "niwoe-20261222-100000-install",
            "niwoe-20261221-100000-remove",
            "niwoe-20261220-100000-update"
        ]
    );
    std::fs::remove_dir_all(&dir).unwrap();
    assert!(list_in(&dir).is_empty());
}

/// Lines as in the VM (22.12.2026), before and after a return.
#[test]
fn a_system_set_aside_is_recognised() {
    let line = |root: &str| {
        format!(
            "28 1 0:25 {root} / rw,noatime shared:1 - btrfs /dev/vda2 rw,subvol={root}\n\
             40 28 0:25 /@home /home rw,noatime shared:9 - btrfs /dev/vda2 rw\n"
        )
    };
    assert!(!set_aside(&line("/@")));
    assert!(set_aside(&line("/@vorher-20261222-133310")));
    assert!(!set_aside("28 1 254:1 / / rw - ext4 /dev/vda1 rw\n"));
}
