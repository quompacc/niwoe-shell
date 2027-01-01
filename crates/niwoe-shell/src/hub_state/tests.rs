use super::*;
use std::collections::HashSet;

fn window(id: &str, workspace: u8, title: &str) -> WindowInfo {
    WindowInfo {
        id: id.into(),
        workspace,
        title: title.into(),
        app_id: Some("kitty".into()),
        minimized: false,
        waiting: false,
        output: None,
        workspace_name: None,
    }
}

/// The search without shortcuts.
fn search(
    windows: &[WindowInfo],
    apps: &[crate::launcher::DesktopApp],
    query: &str,
    hidden: &HashSet<String>,
) -> Vec<ResultRow> {
    super::search(
        &Sources {
            windows,
            apps,
            hidden,
            shortcuts: &[],
            store: &[],
        },
        query,
    )
}

fn app(name: &str) -> crate::launcher::DesktopApp {
    crate::launcher::DesktopApp::new(name.into(), vec![name.to_lowercase()], false)
}

#[test]
fn results_come_grouped_programs_windows_settings() {
    let apps = [app("Texteditor"), app("Terminal"), app("Rechner")];
    let windows = [window("1", 1, "Texte.md"), window("2", 2, "Rechnung")];
    let rows = search(&windows, &apps, "te", &HashSet::new());
    let groups: Vec<_> = rows.iter().map(|r| r.group).collect();
    let mut sorted = groups.clone();
    sorted.sort_by_key(|g| *g as u8);
    assert_eq!(groups, sorted, "groups must not interleave");
    let titles: Vec<_> = rows
        .iter()
        .filter(|r| r.group == Group::Apps)
        .map(|r| r.title.as_str())
        .collect();
    // Both start with "Te": sorted by name.
    assert_eq!(titles, ["Terminal", "Texteditor"]);
    assert!(rows.iter().any(|r| r.target == Target::Window("1".into())));
    assert!(rows
        .iter()
        .all(|r| r.group != Group::Windows || r.detail.contains("Fläche")));
}

#[test]
fn matches_are_marked_and_prefixes_come_first() {
    let apps = [app("Systemmonitor"), app("Monitor")];
    let rows = search(&[], &apps, "MONI", &HashSet::new());
    assert_eq!(rows[0].title, "Monitor");
    assert_eq!(rows[0].matched, Some((0, 4)));
    assert_eq!(rows[1].matched, Some((6, 10)));
}

#[test]
fn settings_are_found_by_keyword() {
    let rows = search(&[], &[], "wlan", &HashSet::new());
    assert!(rows
        .iter()
        .any(|r| r.target == Target::Settings(SettingsCategory::Network)));
}

#[test]
fn hidden_programs_are_not_found_and_an_empty_query_finds_nothing() {
    let apps = [app("Zeichnen"), app("Atlas"), app("Versteckt")];
    let hidden: HashSet<String> = [apps[2].program.clone()].into();
    let windows = [window("1", 1, "x")];
    assert!(search(&windows, &apps, "  ", &hidden).is_empty());
    assert_eq!(search(&[], &apps, "atlas", &hidden).len(), 1);
    assert!(search(&[], &apps, "versteckt", &hidden).is_empty());
}

#[test]
fn workspace_labels_prefer_niri_names() {
    let w = window("1", 2, "");
    assert_eq!(window_detail(&w, "kitty"), "Fläche 2");
    let w = WindowInfo {
        workspace_name: Some("Notizen".into()),
        ..window("1", 3, "Bildbetrachter")
    };
    assert_eq!(workspace_label(&w), "Notizen");
    assert_eq!(window_detail(&w, "Bildbetrachter"), "Notizen");
    assert_eq!(window_detail(&w, "Loupe"), "Bildbetrachter · Notizen");
    assert_eq!(window_name(&w, &[]), "kitty");
}

#[test]
fn scroll_direction_ignores_horizontal_frames() {
    assert_eq!(scroll_back(0, 0.0), None);
    assert_eq!(scroll_back(-1, 0.0), Some(true));
    assert_eq!(scroll_back(0, 3.0), Some(false));
}

#[test]
fn every_settings_area_has_a_name() {
    // `search` names the areas in this order; a new area needs a name.
    assert_eq!(SettingsCategory::ALL.len(), 4);
    let rows = search(&[], &[], "anz", &HashSet::new());
    assert_eq!(rows[0].detail, "Einstellungen › Geräte");
}

#[test]
fn shortcuts_are_found_by_title_in_their_own_group_last() {
    let shortcuts = crate::shortcuts::tests::shipped();
    let apps = [app("Fensterputzer")];
    let rows = super::search(
        &Sources {
            windows: &[],
            apps: &apps,
            hidden: &HashSet::new(),
            shortcuts: &shortcuts,
            store: &[],
        },
        "fenster schl",
    );
    let hit = rows.last().expect("a shortcut");
    assert_eq!(hit.group, Group::Shortcuts);
    assert_eq!(hit.title, "Fenster schließen");
    assert_eq!(hit.matched, Some((0, 12)));
    assert_eq!(hit.detail, "Tastenkürzel › Fenster");
    let id = &shortcuts.iter().find(|s| s.title == hit.title).unwrap().id;
    assert_eq!(hit.target, Target::Shortcut(id.clone()));
    // The page itself is found by its keywords.
    let rows = search(&[], &[], "tastenk", &HashSet::new());
    assert!(rows
        .iter()
        .any(|r| r.target == Target::Settings(SettingsCategory::Shortcuts)));
}

fn entry(id: &str, raw: &str) -> crate::launcher::DesktopApp {
    let raw = format!("[Desktop Entry]\nType=Application\n{raw}");
    let mut app = crate::launcher::DesktopApp::parse_localized(&raw, &[]).unwrap();
    app.desktop_id = format!("{id}.desktop");
    app
}

#[test]
fn windows_carry_their_programs_name() {
    let apps = [
        entry("org.gnome.Loupe", "Name=Bildbetrachter\nExec=loupe %U\n"),
        entry("featherpad", "Name=FeatherPad\nExec=featherpad %U\n"),
        entry(
            "org.qbittorrent.qBittorrent",
            "Name=qBittorrent\nExec=qbittorrent %U\n",
        ),
        entry(
            "chromium",
            "Name=Chromium\nExec=chromium\nStartupWMClass=Chromium-browser\n",
        ),
        entry(
            "org.niwoe.Preview",
            "Name=Vorschau\nExec=niwoe-preview %F\n",
        ),
    ];
    let name = |app_id: &str| {
        let mut w = window("1", 1, "Titel");
        w.app_id = Some(app_id.into());
        window_name(&w, &apps)
    };
    assert_eq!(name("org.gnome.Loupe"), "Bildbetrachter");
    // X11 programs report their class, in their own case.
    assert_eq!(name("FeatherPad"), "FeatherPad");
    assert_eq!(name("qBittorrent"), "qBittorrent");
    assert_eq!(name("chromium-browser"), "Chromium");
    assert_eq!(name("unbekannt"), "unbekannt");
    // Its windows for pictures have a name of their own.
    assert_eq!(name("org.niwoe.Viewer"), "Vorschau");
    // The search finds a window by its program's name.
    let mut w = window("7", 1, "Foto.png");
    w.app_id = Some("org.gnome.Loupe".into());
    let rows = search(&[w], &[], "bildbe", &HashSet::new());
    assert!(
        rows.is_empty(),
        "without the catalogue only id and title count"
    );
    let mut w = window("7", 1, "Foto.png");
    w.app_id = Some("org.gnome.Loupe".into());
    let rows = search(&[w], &apps, "bildbe", &HashSet::new());
    assert_eq!(
        rows.last().map(|r| r.title.as_str()),
        Some("Bildbetrachter")
    );
}

#[test]
fn programs_are_found_by_keyword_and_executable() {
    let apps = [
        entry(
            "org.gnome.Papers",
            "Name=Document Viewer\nName[de]=Dokumentenbetrachter\n\
             Keywords=pdf;Viewer;\nKeywords[de]=Dokument;Betrachter;\nExec=papers %U\n",
        ),
        entry(
            "thunar",
            "Name=Thunar\nGenericName=File Manager\nExec=thunar %U\n",
        ),
    ];
    let titles = |q: &str| -> Vec<String> {
        search(&[], &apps, q, &HashSet::new())
            .into_iter()
            .filter(|r| r.group == Group::Apps)
            .map(|r| r.title)
            .collect()
    };
    assert_eq!(titles("papers"), ["Document Viewer"]);
    assert_eq!(titles("pdf"), ["Document Viewer"]);
    assert_eq!(titles("file"), ["Thunar"]);
    // Inside a keyword does not count, only its start.
    assert!(titles("anager").is_empty());
    // A name hit keeps its highlight and comes first.
    let rows = search(&[], &apps, "thu", &HashSet::new());
    assert_eq!(rows[0].matched, Some((0, 3)));
}

fn program(package: &str, name: &str, summary: &str, installed: bool) -> crate::store::Program {
    crate::store::Program {
        package: package.into(),
        name: name.into(),
        summary: summary.into(),
        category: niwoe_catalog::Category::Graphics,
        recommended: false,
        popular: false,
        available: Some("1_1".into()),
        installed: installed.then(|| "1_1".into()),
        app: None,
        icon: None,
        keywords: Vec::new(),
        about: Vec::new(),
        homepage: String::new(),
        flathub: false,
    }
}

#[test]
fn the_store_offers_what_is_not_installed_and_updates_lead_to_it() {
    let store = [
        program("gimp", "GIMP", "Bildbearbeitung", false),
        program("krita", "Krita", "Bilder malen", false),
        program("darktable", "darktable", "Bilder entwickeln", false),
        program("shotwell", "Shotwell", "Bilder verwalten", false),
        program("ristretto", "Ristretto", "Bildbetrachter", true),
    ];
    let hidden = HashSet::new();
    let sources = |store| Sources {
        windows: &[],
        apps: &[],
        hidden: &hidden,
        shortcuts: &[],
        store,
    };
    let rows = super::search(&sources(&store), "bild");
    let offered: Vec<_> = rows
        .iter()
        .filter(|r| r.group == Group::Store)
        .map(|r| r.target.clone())
        .collect();
    // Three programs, then the way to all hits; the installed one is no offer.
    assert_eq!(offered.len(), 4);
    assert!(offered[..3]
        .iter()
        .all(|t| matches!(t, Target::StoreProgram(p) if p != "ristretto")));
    assert_eq!(offered[3], Target::StoreSearch("bild".into()));

    for query in ["update", "Aktualis", "upgrade"] {
        let rows = super::search(&sources(&[]), &query.to_lowercase());
        assert!(
            rows.iter()
                .any(|r| r.target == Target::Store(crate::store::Section::Updates)),
            "{query}"
        );
    }
    // A short word inside another is no hit.
    let rows = super::search(&sources(&[]), "up");
    assert!(!rows
        .iter()
        .any(|r| r.target == Target::Store(crate::store::Section::Updates)));
}
