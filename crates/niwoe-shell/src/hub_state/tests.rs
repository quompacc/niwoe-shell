use super::*;
use std::collections::HashSet;

fn window(id: &str, workspace: u8, title: &str) -> WindowInfo {
    WindowInfo {
        id: id.into(),
        workspace,
        title: title.into(),
        app_id: Some("kitty".into()),
        minimized: false,
    }
}

/// The search without shortcuts.
fn search(
    workspaces: &[WorkspaceEntry],
    windows: &[WindowInfo],
    apps: &[crate::launcher::DesktopApp],
    query: &str,
    hidden: &HashSet<String>,
) -> Vec<ResultRow> {
    super::search(
        &Sources {
            workspaces,
            windows,
            apps,
            hidden,
            shortcuts: &[],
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
    let rows = search(&[], &windows, &apps, "te", &HashSet::new());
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
        .all(|r| r.group != Group::Windows || r.detail.contains("Bereich")));
}

#[test]
fn matches_are_marked_and_prefixes_come_first() {
    let apps = [app("Systemmonitor"), app("Monitor")];
    let rows = search(&[], &[], &apps, "MONI", &HashSet::new());
    assert_eq!(rows[0].title, "Monitor");
    assert_eq!(rows[0].matched, Some((0, 4)));
    assert_eq!(rows[1].matched, Some((6, 10)));
}

#[test]
fn settings_are_found_by_keyword() {
    let rows = search(&[], &[], &[], "wlan", &HashSet::new());
    assert!(rows
        .iter()
        .any(|r| r.target == Target::Settings(SettingsCategory::Network)));
}

#[test]
fn an_empty_query_lists_every_visible_program() {
    let apps = [app("Zeichnen"), app("Atlas"), app("Versteckt")];
    let hidden: HashSet<String> = [apps[2].program.clone()].into();
    let rows = search(&[], &[window("1", 1, "x")], &apps, "  ", &hidden);
    let titles: Vec<_> = rows.iter().map(|r| r.title.as_str()).collect();
    assert_eq!(titles, ["Atlas", "Zeichnen"]);
}

#[test]
fn workspace_labels_prefer_niri_names() {
    let named = [WorkspaceEntry {
        workspace: 3,
        name: "Notizen".into(),
        icon: None,
    }];
    assert_eq!(workspace_label(3, &named), "Notizen");
    assert_eq!(workspace_label(2, &named), "Bereich 2");
    let w = window("1", 2, "");
    assert_eq!(window_detail(&w, &named), "Bereich 2");
    assert_eq!(window_name(&w), "kitty");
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
    let rows = search(&[], &[], &[], "anz", &HashSet::new());
    assert_eq!(rows[0].detail, "Einstellungen › Geräte");
}

#[test]
fn shortcuts_are_found_by_title_in_their_own_group_last() {
    let shortcuts = crate::shortcuts::tests::shipped();
    let apps = [app("Fensterputzer")];
    let rows = super::search(
        &Sources {
            workspaces: &[],
            windows: &[],
            apps: &apps,
            hidden: &HashSet::new(),
            shortcuts: &shortcuts,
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
    let rows = search(&[], &[], &[], "tastenk", &HashSet::new());
    assert!(rows
        .iter()
        .any(|r| r.target == Target::Settings(SettingsCategory::Shortcuts)));
}
