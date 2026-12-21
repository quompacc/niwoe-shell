//! The outputs below were recorded in the test VM (Void, 21.12.2026).
use super::*;

const SEARCH: &str = "\
[*] firefox-162.0.1_1               Mozilla Firefox web browser
[-] gnome-mines-48.1_1              GNOME puzzle game where you locate mines in the ocean
[-] 0ad-0.28.0_1                    Historically-based real-time strategy game
[-] gtk+3-3.24.51_1                 The GTK+ toolkit (v3)
garbage line
[-] broken                          no version
";

#[test]
fn search_lists_every_package_with_its_mark() {
    let all: Vec<_> = parse_search(SEARCH).collect();
    assert_eq!(all.len(), 4);
    assert_eq!(
        all[0],
        Available {
            installed: true,
            name: "firefox",
            version: "162.0.1_1",
            summary: "Mozilla Firefox web browser",
        }
    );
    assert!(!all[1].installed);
    assert_eq!(all[2].name, "0ad");
    assert_eq!(all[3].name, "gtk+3");
}

#[test]
fn installed_packages_and_their_versions() {
    let out = "\
ii AppStream-1.1.2_1                         Tools and libraries to work with AppStream metadata
ii FeatherPad-1.6.4_1                        Lightweight Qt6 plain-text editor for Linux
?? weird-1_1 x
";
    let list: Vec<_> = parse_installed(out).collect();
    assert_eq!(
        list,
        [
            (
                "AppStream",
                "1.1.2_1",
                "Tools and libraries to work with AppStream metadata"
            ),
            (
                "FeatherPad",
                "1.6.4_1",
                "Lightweight Qt6 plain-text editor for Linux"
            )
        ]
    );
}

#[test]
fn owners_of_desktop_entries() {
    let out = "\
FeatherPad-1.6.4_1: /usr/share/applications/featherpad.desktop (regular file)
Thunar-4.20.11_1: /usr/share/applications/thunar-settings.desktop (regular file)
firefox-162.0.1_1: /usr/share/applications/firefox.desktop (regular file)
foo-1_1: /usr/share/applications/readme.txt (regular file)
";
    let list: Vec<_> = parse_owners(out).collect();
    assert_eq!(
        list,
        [
            ("FeatherPad", "featherpad.desktop"),
            ("Thunar", "thunar-settings.desktop"),
            ("firefox", "firefox.desktop"),
        ]
    );
}

#[test]
fn repositories_and_signatures() {
    let out = "14846 https://repo-de.voidlinux.org/current (RSA signed)\n    \
               -1 http://127.0.0.1:9/current (RSA maybe-signed)\n   \
               12 /srv/niwoe/repo\n";
    let list: Vec<_> = parse_repositories(out).collect();
    assert_eq!(
        list,
        [
            ("https://repo-de.voidlinux.org/current", true),
            ("http://127.0.0.1:9/current", false),
            ("/srv/niwoe/repo", false),
        ]
    );
}

#[test]
fn show_reads_scalar_properties_only() {
    let out = "\
filename-size: 950KB
homepage: https://github.com/tsujan/FeatherPad
installed_size: 3571KB
license: GPL-3.0-or-later
provides:
\tcmd:featherpad-1.6.4_1
repository: https://repo-de.voidlinux.org/current
short_desc: Lightweight Qt6 plain-text editor for Linux
";
    assert_eq!(
        show_value(out, "homepage"),
        Some("https://github.com/tsujan/FeatherPad")
    );
    assert_eq!(show_value(out, "license"), Some("GPL-3.0-or-later"));
    assert_eq!(show_value(out, "provides"), None);
    assert_eq!(show_value(out, "maintainer"), None);
    assert_eq!(
        show_value(out, "installed_size").and_then(parse_size),
        Some(3571 * 1024)
    );
    assert_eq!(parse_size("950B"), Some(950));
    assert_eq!(parse_size("1.5MB"), Some(1_572_864));
    assert_eq!(parse_size("zwölf"), None);
}

#[test]
fn a_plan_counts_what_comes_along() {
    let out = "\
libgee-0.20.8_2 install x86_64 https://repo-de.voidlinux.org/current 962980 287299
libgnome-games-support2-2.0.2_1 install x86_64 https://repo-de.voidlinux.org/current 166897 54738
gnome-mines-48.1_1 install x86_64 https://repo-de.voidlinux.org/current 1324216 270106
";
    let plan = parse_plan(out, "gnome-mines");
    assert_eq!(plan.extra, 2);
    assert_eq!(plan.download, 287_299 + 54_738 + 270_106);
    assert_eq!(plan.installed_size, 962_980 + 166_897 + 1_324_216);
    assert_eq!(parse_plan("", "x"), Plan::default());
}

#[test]
fn names_follow_the_package_service() {
    for ok in ["gtk+3", "Signal-Desktop", "0ad", "linux6.18", "libstdc++"] {
        assert!(valid_package_name(ok), "{ok}");
    }
    for bad in ["", "-y", "foo-1.0_1", "a/b", "x;y", "..", "a..b"] {
        assert!(!valid_package_name(bad), "{bad}");
    }
    assert_eq!(
        split_pkgver("gtk+3-3.24.51_1"),
        Some(("gtk+3", "3.24.51_1"))
    );
    assert_eq!(split_pkgver("broken"), None);
}
