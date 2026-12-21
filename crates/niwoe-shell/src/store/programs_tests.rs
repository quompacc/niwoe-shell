use super::*;
use std::collections::HashMap;

fn app(id: &str, name: &str, categories: &[&str]) -> DesktopApp {
    let mut app = DesktopApp::new(
        name.into(),
        vec![id.trim_end_matches(".desktop").into()],
        false,
    );
    app.desktop_id = id.into();
    app.icon_name = Some(id.trim_end_matches(".desktop").into());
    app.categories = categories.iter().map(|c| c.to_string()).collect();
    app
}

fn scan() -> Scan {
    let pair = |v: &str, s: &str| (v.to_string(), s.to_string());
    Scan {
        available: HashMap::from([
            (
                "firefox".into(),
                pair("162.0.1_1", "Mozilla Firefox web browser"),
            ),
            (
                "gimp".into(),
                pair("3.2.8_3", "GNU image manipulation program"),
            ),
            ("gnome-mines".into(), pair("48.1_1", "GNOME puzzle game")),
        ]),
        installed: HashMap::from([
            (
                "firefox".into(),
                pair("162.0.1_1", "Mozilla Firefox web browser"),
            ),
            ("Thunar".into(), pair("4.20.11_1", "Thunar File Manager")),
            (
                "kitty".into(),
                pair("0.48.0_1", "A modern, hackable terminal"),
            ),
            ("glib".into(), pair("2.88_1", "GNU library of C routines")),
        ]),
        owners: HashMap::from([
            ("firefox".into(), vec!["firefox.desktop".into()]),
            (
                "Thunar".into(),
                vec![
                    "thunar-bulk-rename.desktop".into(),
                    "thunar-settings.desktop".into(),
                    "thunar.desktop".into(),
                ],
            ),
            ("kitty".into(), vec!["kitty.desktop".into()]),
        ]),
        repositories: vec![],
        ..Default::default()
    }
}

fn apps() -> Vec<DesktopApp> {
    vec![
        app("firefox.desktop", "Firefox", &["Network", "WebBrowser"]),
        app(
            "thunar-bulk-rename.desktop",
            "Massenumbenennung",
            &["Utility"],
        ),
        app(
            "thunar.desktop",
            "Thunar Dateiverwaltung",
            &["System", "FileManager"],
        ),
        app("kitty.desktop", "kitty", &["System", "TerminalEmulator"]),
    ]
}

#[test]
fn catalogue_and_installed_programs_join() {
    let programs = build(&scan(), &apps());
    let firefox = find(&programs, "firefox").unwrap();
    assert!(firefox.is_installed() && firefox.recommended);
    assert_eq!(firefox.app.as_deref(), Some("firefox.desktop"));
    assert_eq!(firefox.icon.as_deref(), Some("firefox"));
    let gimp = find(&programs, "gimp").unwrap();
    assert!(!gimp.is_installed());
    assert_eq!(gimp.app, None, "not installed: nothing to launch");
    // Thunar is in the catalogue: the entry named like the package wins.
    let thunar = find(&programs, "Thunar").unwrap();
    assert_eq!(thunar.app.as_deref(), Some("thunar.desktop"));
    assert_eq!(thunar.name, "Thunar", "the catalogue's name");
    // kitty is not: its desktop entry gives name and category.
    let kitty = find(&programs, "kitty").unwrap();
    assert_eq!(kitty.name, "kitty");
    assert_eq!(kitty.category, Category::System);
    assert_eq!(kitty.summary, "A modern, hackable terminal");
    // A library without a desktop entry is no program.
    assert!(find(&programs, "glib").is_none());
}

#[test]
fn lists_show_only_what_one_can_have() {
    let programs = build(&scan(), &apps());
    // LibreOffice is recommended but this index lacks it.
    let names: Vec<_> = recommended(&programs)
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(names, ["Firefox", "GIMP"]);
    let names: Vec<_> = installed(&programs)
        .iter()
        .map(|p| p.name.as_str())
        .collect();
    assert_eq!(names, ["Firefox", "kitty", "Thunar"]);
    let games: Vec<_> = in_category(&programs, Category::Games)
        .iter()
        .map(|p| p.package.as_str())
        .collect();
    assert_eq!(games, ["gnome-mines"]);
}

#[test]
fn search_ranks_names_first() {
    let programs = build(&scan(), &apps());
    let hits = search(&programs, "  Mi ");
    assert_eq!(hits[0].0.package, "gnome-mines");
    assert_eq!(hits[0].1, Some((0, 2)));
    assert!(search(&programs, "").is_empty());
    let hits = search(&programs, "bild");
    assert_eq!(hits[0].0.package, "gimp", "found by its summary");
    // "Öffnen mit" searches by the file's type.
    let hits = search(&programs, "XCF");
    assert!(
        hits.iter().any(|(p, _)| p.package == "gimp"),
        "found by its types"
    );
}
