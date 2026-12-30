use super::*;

macro_rules! fixture {
    ($file:literal) => {
        include_str!(concat!("../tests/fixtures/", $file, ".txt"))
    };
}

fn kinds(text: &str) -> Vec<Line<'_>> {
    text.lines()
        .map(classify)
        .filter(|l| *l != Line::Other)
        .collect()
}

fn errors(text: &str) -> Vec<ErrorKind> {
    let mut found: Vec<_> = kinds(text)
        .into_iter()
        .filter_map(|l| match l {
            Line::Error(kind) => Some(kind),
            _ => None,
        })
        .collect();
    found.sort();
    found
}

#[test]
fn recorded_plans() {
    let plan = parse_plan(fixture!("plan-update"));
    let names: Vec<_> = plan.iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["archlinux-keyring", "nano"]);
    assert_eq!((plan[1].version.as_str(), plan[1].size), ("9.4-1", 661_059));
    assert_eq!(parse_plan(fixture!("plan-install"))[0].name, "sl");
    assert_eq!(parse_plan(fixture!("plan-remove"))[0].name, "sl");
    assert!(parse_plan(fixture!("plan-present")).is_empty());
    // What is no plan gives none.
    for text in [fixture!("install-ok"), "a|b\n-x|1|r|1\na|1|r|1|z\n|1|r|1\n"] {
        assert!(parse_plan(text).is_empty(), "{text}");
    }
}

#[test]
fn recorded_lists() {
    assert_eq!(
        parse_installed("acl 2.4.0-1\nzlib 1:1.3.1-2\n"),
        [
            ("acl".to_string(), "2.4.0-1".to_string()),
            ("zlib".into(), "1:1.3.1-2".into())
        ]
    );
    assert_eq!(
        parse_outdated(fixture!("outdated")),
        ["archlinux-keyring", "nano"]
    );
    assert!(parse_outdated(fixture!("outdated-none")).is_empty());
    assert!(parse_outdated("nano 8.6-1 -> 9.4-1 [ignored]\n").is_empty());
}

#[test]
fn recorded_runs() {
    assert_eq!(
        kinds(fixture!("download-update")),
        [
            Line::Download("archlinux-keyring"),
            Line::Download("nano"),
            Line::Verifying
        ]
    );
    assert_eq!(
        kinds(fixture!("install-ok")),
        [
            Line::Verifying,
            Line::Processing,
            Line::Changing("sl"),
            Line::Hooks,
            Line::Hook { number: 1, of: 1 }
        ]
    );
    assert!(kinds(fixture!("remove-ok")).contains(&Line::Changing("sl")));
    assert!(kinds(fixture!("sync-ok")).is_empty());
    assert_eq!(
        classify("( 2/12) Updating icon cache..."),
        Line::Hook { number: 2, of: 12 }
    );
}

#[test]
fn recorded_errors() {
    assert_eq!(errors(fixture!("sync-fail"))[0], ErrorKind::Network);
    assert_eq!(errors(fixture!("download-gone"))[0], ErrorKind::Gone);
    assert_eq!(errors(fixture!("damaged"))[0], ErrorKind::Signature);
    assert_eq!(errors(fixture!("file-conflict"))[0], ErrorKind::Conflict);
    assert_eq!(errors(fixture!("not-found")), [ErrorKind::NotFound]);
    assert_eq!(errors(fixture!("scriptlet-fail")), [ErrorKind::Script]);
    assert!(kinds(fixture!("lock-busy")).contains(&Line::Locked));
}

#[test]
fn further_errors_of_pacman() {
    for (line, kind) in [
        (
            "error: sl: signature from \"x\" is unknown trust",
            ErrorKind::UntrustedKey,
        ),
        (
            "error: Partition / too full: 9 blocks needed, 1 blocks free",
            ErrorKind::DiskFull,
        ),
        (
            "error: failed to commit transaction (not enough free disk space)",
            ErrorKind::DiskFull,
        ),
        (
            "error: failed to prepare transaction (could not satisfy dependencies)",
            ErrorKind::Unresolved,
        ),
        (
            ":: removing zlib breaks dependency 'zlib' required by curl",
            ErrorKind::Unresolved,
        ),
        (
            "error: unresolvable package conflicts detected",
            ErrorKind::Conflict,
        ),
        ("error: something new", ErrorKind::Failed),
    ] {
        assert_eq!(classify(line), Line::Error(kind), "{line}");
    }
    for line in [
        "warning: /etc/locale.gen installed as /etc/locale.gen.pacnew",
        "Errors occurred, no packages were upgraded.",
        "installing foo bar...",
    ] {
        assert_eq!(classify(line), Line::Other, "{line}");
    }
}

#[test]
fn kernels_and_session_parts() {
    for kernel in ["linux", "linux-lts", "linux-zen", "linux-hardened"] {
        assert!(is_kernel(kernel), "{kernel}");
        assert_eq!(effect_of(kernel), Effect::Restart);
    }
    for other in [
        "linux-firmware",
        "linux-headers",
        "linux-api-headers",
        "util-linux",
    ] {
        assert!(!is_kernel(other), "{other}");
    }
    assert_eq!(effect_of("systemd"), Effect::Restart);
    assert_eq!(effect_of("niri"), Effect::Relogin);
    assert_eq!(effect_of("niwoe-shell"), Effect::Relogin);
    // The package service is started on demand: no new login for it.
    assert_eq!(effect_of("niwoe-pkgd"), Effect::None);
    assert_eq!(effect_of("niwoe-greeter"), Effect::None);
    assert_eq!(effect_of("cairo"), Effect::None);
    assert_eq!(
        restart_reason(&["cairo".into(), "linux".into()]),
        Some("Neuer Kernel installiert")
    );
    assert_eq!(
        restart_reason(&["glibc".into()]),
        Some("Systembibliotheken aktualisiert")
    );
    assert_eq!(restart_reason(&["niri".into()]), None);
}
