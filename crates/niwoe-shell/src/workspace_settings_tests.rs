use super::*;

fn app(desktop_id: &str, class: Option<&str>) -> DesktopApp {
    let mut app = DesktopApp::new(desktop_id.into(), vec!["true".into()], false);
    app.desktop_id = desktop_id.into();
    app.startup_wm_class = class.map(Into::into);
    app
}

#[test]
fn app_id_is_the_class_else_the_file_name() {
    assert_eq!(
        app_id_of(&app("firefox.desktop", Some("firefox"))),
        "firefox"
    );
    assert_eq!(app_id_of(&app("thunar.desktop", None)), "thunar");
    assert_eq!(
        app_id_of(&app("org.gnome.Nautilus.desktop", Some(" "))),
        "org.gnome.Nautilus"
    );
}

#[test]
fn kdl_names_workspaces_and_sends_programs_there() {
    let mut list = Vec::new();
    add(&mut list);
    add(&mut list);
    assert!(rename(&mut list, 1, "Web \"privat\""));
    assert!(assign(
        &mut list,
        1,
        &app("org.mozilla.firefox.desktop", None)
    ));
    let kdl = kdl(&list);
    assert!(kdl.contains("workspace \"Fläche 1\"\n"));
    assert!(kdl.contains("workspace \"Web \\\"privat\\\"\"\n"));
    assert!(kdl.contains("match app-id=\"(?i)^org\\\\.mozilla\\\\.firefox$\""));
    assert!(kdl.contains("open-on-workspace \"Web \\\"privat\\\"\""));
    assert!(!kdl.contains("Fläche 1\"\n}"));
}

#[test]
fn names_are_unique_trimmed_and_short() {
    let mut list = Vec::new();
    add(&mut list);
    add(&mut list);
    assert_eq!(list[1].name, "Fläche 2");
    assert!(!rename(&mut list, 1, "fläche 1"));
    assert!(!rename(&mut list, 1, "   "));
    assert!(!rename(&mut list, 1, "3"));
    assert!(rename(&mut list, 1, "3D"));
    assert!(rename(&mut list, 1, "  Musik  "));
    assert_eq!(list[1].name, "Musik");
    assert!(rename(&mut list, 0, &"x".repeat(40)));
    assert_eq!(list[0].name.chars().count(), MAX_NAME);
    // A free number is found after a removal.
    remove(&mut list, 0);
    add(&mut list);
    assert_eq!(list[1].name, "Fläche 2");
}

#[test]
fn a_program_belongs_to_one_workspace() {
    let mut list = Vec::new();
    add(&mut list);
    add(&mut list);
    let firefox = app("firefox.desktop", Some("firefox"));
    assert!(assign(&mut list, 0, &firefox));
    assert!(assign(&mut list, 1, &firefox));
    assert!(list[0].apps.is_empty());
    assert_eq!(list[1].apps.len(), 1);
    assert!(unassign(&mut list, 1, 0));
    assert!(!unassign(&mut list, 1, 0));
}

#[test]
fn limits_and_order() {
    let mut list = Vec::new();
    for _ in 0..MAX {
        assert!(add(&mut list));
    }
    assert!(!add(&mut list));
    let third = list[2].name.clone();
    assert!(!move_to(&mut list, 0, 0));
    assert!(!move_to(&mut list, MAX, 0));
    assert!(move_to(&mut list, 2, 1));
    assert_eq!(list[1].name, third);
    // Past the end is the last place.
    assert!(move_to(&mut list, 1, 99));
    assert_eq!(list[MAX - 1].name, third);
    assert!(list.iter().all(|w| is_unnamed(&w.name)));
    assert!(is_unnamed("Bereich 4") && !is_unnamed("Bereich A"));
    for i in 0..MAX_APPS {
        assert!(assign(&mut list, 0, &app(&format!("a{i}.desktop"), None)));
    }
    assert!(!assign(&mut list, 0, &app("more.desktop", None)));
}

fn entry(workspace: u8, name: &str) -> crate::wayland::WorkspaceEntry {
    crate::wayland::WorkspaceEntry {
        workspace,
        name: name.into(),
        icon: None,
    }
}

#[test]
fn named_workspaces_are_moved_into_the_pages_order() {
    let mut list = Vec::new();
    add(&mut list);
    add(&mut list);
    rename(&mut list, 0, "Terminal");
    rename(&mut list, 1, "Demo");
    let reversed = [entry(1, "Demo"), entry(2, "Terminal"), entry(3, "3")];
    assert_eq!(misplaced(&list, &reversed), Some(("Terminal".into(), 1)));
    let fixed = [entry(1, "Terminal"), entry(2, "Demo"), entry(3, "3")];
    assert_eq!(misplaced(&list, &fixed), None);
    // A name niri does not have yet is skipped, not waited for.
    let partial = [entry(1, "Demo"), entry(2, "2")];
    assert_eq!(misplaced(&list, &partial), None);
}

#[test]
fn a_workspace_goes_only_after_the_question() {
    let of = PageAction::parse;
    assert_eq!(of("workspace-delete"), Some(PageAction::Delete));
    assert_eq!(of("workspace-delete-now"), Some(PageAction::DeleteNow));
    assert_eq!(of("workspace-keep"), Some(PageAction::Keep));
}
