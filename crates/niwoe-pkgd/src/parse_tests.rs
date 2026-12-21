use super::*;

const DRY_UPDATE: &str = include_str!("../tests/fixtures/dryrun-update.txt");
const DRY_INSTALL: &str = include_str!("../tests/fixtures/dryrun-install.txt");
const INSTALL_OK: &str = include_str!("../tests/fixtures/install-ok.txt");
const REMOVE_OK: &str = include_str!("../tests/fixtures/remove-ok.txt");
const SYNC_FAIL: &str = include_str!("../tests/fixtures/sync-network-fail.txt");
const LOCK_BUSY: &str = include_str!("../tests/fixtures/lock-busy.txt");
const NOT_FOUND: &str = include_str!("../tests/fixtures/notfound.txt");

#[test]
fn pkgver_splits_at_the_last_dash() {
    assert_eq!(split_pkgver("cairo-1.18.6_1"), Some(("cairo", "1.18.6_1")));
    assert_eq!(
        split_pkgver("linux6.18-6.18.69_1"),
        Some(("linux6.18", "6.18.69_1"))
    );
    assert_eq!(
        split_pkgver("xdg-desktop-portal-gtk-1.15.2_1"),
        Some(("xdg-desktop-portal-gtk", "1.15.2_1"))
    );
    assert_eq!(split_pkgver("cairo"), None);
    assert_eq!(split_pkgver("cairo-1.0"), None);
    assert_eq!(split_pkgver("-1.0_1"), None);
    assert_eq!(split_pkgver("a-1.0_x"), None);
}

#[test]
fn recorded_update_dry_run() {
    let planned = parse_dry_run(DRY_UPDATE);
    let names: Vec<_> = planned.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["cairo", "glib", "linux6.18"]);
    assert_eq!(planned[0].version, "1.18.6_1");
    assert_eq!(planned[0].action, "update");
    assert_eq!(planned[0].download_size, 679_646);
    assert_eq!(planned[2].download_size, 182_842_316);
}

#[test]
fn recorded_install_dry_run_and_noise() {
    let planned = parse_dry_run(DRY_INSTALL);
    assert_eq!(planned.len(), 1);
    assert_eq!(planned[0].name, "sl");
    assert_eq!(planned[0].action, "install");
    // Transaction output is no dry run.
    assert!(parse_dry_run(INSTALL_OK).is_empty());
    assert!(parse_dry_run("garbage\n\nfoo bar\n").is_empty());
}

#[test]
fn installed_list_and_unconfigured_packages() {
    let list = parse_installed(
        "ii cairo-1.18.4_1   Vector graphics library\n\
         uu glib-2.88.3_3   GNU library of C routines\n\
         hr old-1.0_1   half removed\n\
         garbage\n",
    );
    assert_eq!(list.len(), 3);
    assert_eq!(list[0], ("ii".into(), "cairo".into(), "1.18.4_1".into()));
    assert_eq!(unconfigured(&list), vec!["glib", "old"]);
}

fn kinds(text: &str) -> Vec<Line<'_>> {
    text.lines()
        .map(classify)
        .filter(|l| *l != Line::Other)
        .collect()
}

#[test]
fn recorded_install_phases() {
    assert_eq!(
        kinds(INSTALL_OK),
        vec![
            Line::Downloading,
            Line::DownloadProgress {
                file: "sl-5.05_1.x86_64.xbps.sig2",
                percent: 100
            },
            Line::DownloadProgress {
                file: "sl-5.05_1.x86_64.xbps",
                percent: 43
            },
            Line::Collecting,
            Line::Unpacking,
            Line::Changing("sl-5.05_1"),
            Line::Configuring,
            Line::Configure("sl-5.05_1"),
            Line::Done("sl-5.05_1"),
        ]
    );
}

#[test]
fn recorded_remove_lines() {
    assert_eq!(
        kinds(REMOVE_OK),
        vec![Line::Changing("sl-5.05_1"), Line::Done("sl-5.05_1")]
    );
}

#[test]
fn update_lines_name_the_old_package() {
    assert_eq!(
        classify("cairo-1.18.4_1: updating to 1.18.6_1 ..."),
        Line::Changing("cairo-1.18.4_1")
    );
    assert_eq!(
        classify("cairo-1.18.6_1: updated successfully."),
        Line::Done("cairo-1.18.6_1")
    );
}

#[test]
fn recorded_errors() {
    assert_eq!(kinds(SYNC_FAIL)[0], Line::Error(ErrorKind::Network));
    assert!(kinds(LOCK_BUSY).contains(&Line::LockWait));
    assert!(kinds(NOT_FOUND).contains(&Line::Error(ErrorKind::NotFound)));
}

#[test]
fn errors_from_the_xbps_sources() {
    let cases = [
        (
            "ERROR: The 'xbps' package must be updated, please run `xbps-install -u xbps`",
            ErrorKind::XbpsOutdated,
        ),
        (
            "ERROR: Failed to import pubkey from https://example.org/repo: Resource temporarily unavailable",
            ErrorKind::UntrustedKey,
        ),
        (
            "ERROR: cairo-1.18.6_1: the RSA signature is not valid!",
            ErrorKind::Signature,
        ),
        (
            "ERROR: Transaction aborted due to insufficient disk space (need 1GB, got 200MB free).",
            ErrorKind::DiskFull,
        ),
        (
            "ERROR: [trans] failed to download `cairo-1.18.6_1' package from `https://x': Operation timed out",
            ErrorKind::Network,
        ),
        (
            "ERROR: dracut-1_1: [configure] INSTALL script failed to execute the post ACTION: Exec format error",
            ErrorKind::Configure,
        ),
        (
            "ERROR: Transaction aborted due to unresolved shlibs.",
            ErrorKind::Unresolved,
        ),
        (
            "ERROR: Transaction aborted due to conflicting packages.",
            ErrorKind::Conflict,
        ),
        (
            "ERROR: Transaction failed! see above for errors.",
            ErrorKind::Failed,
        ),
    ];
    for (line, kind) in cases {
        assert_eq!(classify(line), Line::Error(kind), "{line}");
    }
    // Ordinary output is no error.
    assert_eq!(
        classify("sl-5.05_1: verifying RSA signature..."),
        Line::Other
    );
    assert_eq!(
        classify("Space available on disk:        33GB"),
        Line::Other
    );
}

#[test]
fn the_most_telling_error_ranks_first() {
    let mut found = [
        ErrorKind::Failed,
        ErrorKind::Network,
        ErrorKind::XbpsOutdated,
    ];
    found.sort();
    assert_eq!(found[0], ErrorKind::XbpsOutdated);
    assert!(ErrorKind::Signature < ErrorKind::Network);
    assert!(ErrorKind::Configure < ErrorKind::Failed);
}

#[test]
fn kernels_and_session_parts() {
    for kernel in [
        "linux",
        "linux6.18",
        "linux6.12",
        "linux-lts",
        "linux-mainline",
    ] {
        assert!(is_kernel(kernel), "{kernel}");
        assert_eq!(effect_of(kernel), Effect::Restart);
    }
    for other in [
        "linux-firmware",
        "linux-headers",
        "linux6.18-headers",
        "linuxx",
        "util-linux",
    ] {
        assert!(!is_kernel(other), "{other}");
    }
    assert_eq!(effect_of("glibc"), Effect::Restart);
    assert_eq!(effect_of("niri"), Effect::Relogin);
    assert_eq!(effect_of("niwoe-shell"), Effect::Relogin);
    assert_eq!(effect_of("niwoe-polkit-agent"), Effect::Relogin);
    // The package service is started on demand: no new login for it.
    assert_eq!(effect_of("niwoe-pkgd"), Effect::None);
    assert_eq!(effect_of("niwoe-greeter"), Effect::None);
    assert_eq!(effect_of("cairo"), Effect::None);
    assert_eq!(
        restart_reason(&["cairo".into(), "linux6.18".into()]),
        Some("Neuer Kernel installiert")
    );
    assert_eq!(
        restart_reason(&["glibc".into()]),
        Some("Systembibliotheken aktualisiert")
    );
    assert_eq!(restart_reason(&["niri".into()]), None);
}
