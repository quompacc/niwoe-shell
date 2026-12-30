//! The outputs in `fixtures/` were recorded with pacman 7.1.0 in an Arch
//! container (30.12.2026), as a user without rights.
use super::*;

const INSTALLED: &str = include_str!("../fixtures/installed.txt");
const SEARCH: &str = include_str!("../fixtures/search.txt");
const OWNERS: &str = include_str!("../fixtures/owners.txt");
const SHOW: &str = include_str!("../fixtures/show.txt");
const SHOW_INSTALLED: &str = include_str!("../fixtures/show-installed.txt");
const PLAN: &str = include_str!("../fixtures/plan.txt");

#[test]
fn search_lists_packages_with_and_without_groups_and_marks() {
    let all: Vec<_> = parse_list(SEARCH).collect();
    let names: Vec<_> = all.iter().map(|p| p.name).collect();
    assert_eq!(
        names,
        ["0ad", "gimp", "git", "gnome-mines", "gtk3", "thunar"]
    );
    assert_eq!(
        all[5],
        Listed {
            name: "thunar",
            version: "4.20.11-1",
            summary: "Modern, fast and easy-to-use file manager for Xfce",
        }
    );
    assert_eq!(all[4].version, "1:3.24.52-2", "with its epoch");
}

#[test]
fn installed_packages_and_their_versions() {
    let all: Vec<_> = parse_list(INSTALLED).collect();
    assert_eq!(all.len(), 5);
    assert_eq!((all[1].name, all[1].version), ("glib2", "2.90.3-1"));
    // Noise is passed over, a package without a description is not.
    let odd = "warning: x\nlocal/a 1-1\nlocal/b 2-1\n    B\n    more\nlocal/\nlocal/c\n";
    let odd: Vec<_> = parse_list(odd).map(|p| (p.name, p.summary)).collect();
    assert_eq!(odd, [("a", ""), ("b", "B")]);
}

#[test]
fn owners_of_desktop_entries() {
    let list: Vec<_> = parse_owners(OWNERS).collect();
    assert_eq!(
        list,
        [
            ("thunar", "thunar.desktop"),
            ("thunar", "thunar-settings.desktop"),
            ("kitty", "kitty.desktop"),
        ]
    );
    assert_eq!(parse_owners("/etc/hosts is owned by x 1-1").count(), 0);
}

#[test]
fn only_a_required_signature_by_a_trusted_key_counts() {
    assert!(must_be_signed(include_str!("../fixtures/siglevel.txt")));
    assert!(!must_be_signed(include_str!(
        "../fixtures/siglevel-own.txt"
    )));
    assert!(!must_be_signed("PackageRequired\nPackageTrustAll\n"));
    assert!(!must_be_signed("PackageOptional\nPackageTrustedOnly\n"));
    assert!(!must_be_signed("PackageNever\nDatabaseRequired\n"));
    assert!(!must_be_signed(""));
}

#[test]
fn show_reads_the_first_package() {
    assert_eq!(show_value(SHOW, "Repository"), Some("extra"));
    assert_eq!(show_value(SHOW, "Version"), Some("50.0-1"));
    assert_eq!(
        show_value(SHOW, "URL"),
        Some("https://wiki.gnome.org/Apps/Mines")
    );
    assert_eq!(show_value(SHOW, "Provides"), Some("libgee-0.8.so=2-64"));
    assert_eq!(show_value(SHOW, "Replaces"), None, "None is no value");
    assert_eq!(show_value(SHOW, "Maintainer"), None);
    assert_eq!(show_value(SHOW_INSTALLED, "Repository"), None);
    assert_eq!(
        show_value(SHOW_INSTALLED, "Licenses"),
        Some("GPL-2.0-or-later  LGPL-2.1-only")
    );
    // A line of a list, not a property.
    assert_eq!(show_value(SHOW_INSTALLED, "gvfs"), None);
}

#[test]
fn sizes_are_read_and_summed() {
    assert_eq!(parse_size("950.00 B"), Some(950));
    assert_eq!(parse_size("1.5 MiB"), Some(1_572_864));
    assert_eq!(parse_size("zwölf MiB"), None);
    assert_eq!(parse_size("3 MB"), None);
    let one = |text| parse_size(text).unwrap();
    assert_eq!(
        sum_installed_sizes(SHOW),
        one("1434.87 KiB") + one("1863.28 KiB")
    );
}

#[test]
fn a_plan_names_what_comes_along() {
    let plan = parse_plan(PLAN);
    assert!(plan.len() > 5);
    assert_eq!(plan.last().unwrap().0, "gnome-mines");
    assert!(plan.iter().all(|(_, size)| *size > 0));
    assert!(parse_plan("warning: x\nerror: failed\n").is_empty());
}

#[test]
fn names_follow_the_package_service() {
    for ok in [
        "gtk+3",
        "signal-desktop",
        "0ad",
        "libstdc++",
        "a@b",
        "x-1.0_1",
    ] {
        assert!(valid_package_name(ok), "{ok}");
    }
    let long = "a".repeat(97);
    for bad in [
        "",
        "-y",
        "@x",
        "a/b",
        "x;y",
        "..",
        "a..b",
        "a-1-1-any.pkg.tar.zst",
        &long,
    ] {
        assert!(!valid_package_name(bad), "{bad}");
    }
}
