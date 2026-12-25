use super::*;
use crate::tasks::Shown;

fn app(id: &str, program: &str, categories: &[&str]) -> DesktopApp {
    let mut app = DesktopApp::new(program.to_string(), vec![program.to_string()], false);
    app.desktop_id = format!("{id}.desktop");
    app.categories = categories.iter().map(|c| c.to_string()).collect();
    app
}

fn installed() -> Vec<DesktopApp> {
    vec![
        app("chromium", "chromium", &["webbrowser"]),
        app("firefox", "firefox", &["webbrowser"]),
        app("gimp", "gimp", &["graphics"]),
        app("kitty", "kitty", &["terminalemulator"]),
        app("org.niwoe.Music", "niwoe-music", &["audio"]),
        app("thunar", "thunar", &["filemanager"]),
    ]
}

fn window(id: &str, app: &str, workspace: u8, name: Option<&str>) -> WindowInfo {
    WindowInfo {
        id: id.into(),
        title: id.into(),
        workspace,
        output: Some("A".into()),
        workspace_name: name.map(str::to_string),
        minimized: false,
        app_id: Some(app.into()),
    }
}

fn entry(workspace: u8, name: &str) -> WorkspaceEntry {
    WorkspaceEntry {
        workspace,
        name: name.into(),
        icon: None,
    }
}

fn area(task: &Task) -> &Area {
    task.area.as_ref().unwrap()
}

#[test]
fn the_first_setup_sorts_what_is_installed_and_keeps_what_the_user_made() {
    let old = [
        WorkspaceConfig {
            name: "Bereich 1".into(),
            ..Default::default()
        },
        WorkspaceConfig {
            name: "Post".into(),
            ..Default::default()
        },
    ];
    let set = first_setup(&old, &installed(), Some("firefox.desktop"));
    assert_eq!(set.len(), PURPOSES.len() + 1);
    assert_eq!(set.last().unwrap().name, "Post");
    let ids = |at: usize| -> Vec<&str> {
        let apps = set[at].apps.iter();
        apps.map(|a| a.desktop_id.as_str()).collect()
    };
    assert_eq!(ids(0), ["kitty.desktop"]);
    // The default browser starts with a click.
    assert_eq!(ids(1), ["firefox.desktop", "chromium.desktop"]);
    assert_eq!(ids(2), ["thunar.desktop"]);
    assert!(ids(3).is_empty() && ids(4).is_empty());
    assert_eq!(ids(5), ["org.niwoe.Music.desktop"]);
    for workspace in &set[..PURPOSES.len()] {
        assert!(SYMBOLS.iter().any(|(name, _)| *name == workspace.symbol));
    }
}

#[test]
fn the_bar_lists_named_ones_of_every_monitor_and_the_free_ones_of_its_own() {
    let apps = installed();
    let config = first_setup(&[], &apps, None);
    let [terminal, internet] = [&config[0].name, &config[1].name];
    // Internet lies on the other monitor.
    let entries = [entry(1, terminal), entry(2, "2"), entry(3, "3")];
    let mut away = window("w2", "chromium", 1, Some(internet));
    away.output = Some("B".into());
    let windows = [
        window("w1", "kitty", 1, Some(terminal)),
        away,
        window("w3", "gimp", 2, None),
    ];
    let on = |workspace| {
        let shown = Shown {
            output: "A",
            workspace,
            focused: None,
        };
        list(&config, &entries, &windows, &apps, shown)
    };
    let tasks = on(1);
    assert_eq!(tasks.len(), config.len() + 2);
    assert!(area(&tasks[0]).shown && !area(&tasks[1]).shown);
    assert_eq!(tasks[1].here.len(), 1);
    let open: Vec<bool> = area(&tasks[1]).programs.iter().map(|p| p.1).collect();
    assert_eq!(open, [true, false]);
    // GIMP has the free one, and an empty one follows.
    assert_eq!(area(&tasks[6]).place, Place::Free(2));
    assert_eq!(area(&tasks[7]).place, Place::Free(3));
    assert!(tasks[7].windows().next().is_none());
    assert!(area(&on(3)[7]).shown);
}

#[test]
fn a_started_program_finds_its_workspace() {
    let apps = installed();
    let config = first_setup(&[], &apps, None);
    let home = |program: &str| home_of_command(&config, &apps, program, &[]);
    assert_eq!(home("/usr/bin/kitty"), Some(config[0].name.as_str()));
    assert_eq!(home("gimp"), None);
}

#[test]
fn only_windows_away_from_their_workspace_are_strays() {
    let apps = installed();
    let config = first_setup(&[], &apps, None);
    let terminal = config[0].name.as_str();
    let mut hidden = window("w4", "kitty", 2, None);
    hidden.minimized = true;
    let windows = [
        window("w1", "kitty", 1, Some(terminal)),
        window("w2", "Kitty", 2, None),
        window("w3", "gimp", 2, None),
        hidden,
    ];
    let found = strays(&config, &windows, &apps, |_, _| true);
    assert_eq!(found, [("w2".to_string(), terminal.to_string())]);
    assert!(strays(&config, &windows, &apps, |_, _| false).is_empty());
}

#[test]
fn only_what_the_shell_started_goes_to_its_workspace() {
    let apps = installed();
    let at = Instant::now();
    let music = window("w1", "org.niwoe.Music", 2, None);
    // Opened from the file manager: nothing was started by the shell.
    assert!(!take_started(&mut Vec::new(), &music, &apps, at));
    let mut started = vec![Started::new("/usr/bin/niwoe-music", &[], at)];
    let other = window("w2", "gimp", 2, None);
    assert!(!take_started(&mut started, &other, &apps, at));
    // Its first window only.
    assert!(take_started(&mut started, &music, &apps, at));
    assert!(!take_started(&mut started, &music, &apps, at));
    // One that never showed a window is forgotten.
    let mut started = vec![Started::new("niwoe-music", &[], at)];
    assert!(!take_started(&mut started, &music, &apps, at + STARTING));
    assert!(started.is_empty());
}

#[test]
fn our_file_manager_takes_the_place_of_thunar_unless_thunar_is_wanted() {
    let ours = "org.niwoe.Files.desktop";
    let given = |id: &str| WorkspaceConfig {
        name: "Dateien".into(),
        apps: vec![WorkspaceApp {
            desktop_id: id.into(),
            app_id: "x".into(),
        }],
        ..Default::default()
    };
    let mut apps = installed();
    let default = |id: &'static str| move || Some(id.to_string());
    let mut list = vec![given("thunar.desktop")];
    assert!(
        !hand_over_files(&mut list, &apps, default(ours)),
        "not installed"
    );
    apps.push(app("org.niwoe.Files", "niwoe-files", &["filemanager"]));
    assert!(!hand_over_files(
        &mut list,
        &apps,
        default("thunar.desktop")
    ));
    assert!(hand_over_files(&mut list, &apps, default(ours)));
    assert_eq!(list[0].apps[0].desktop_id, ours);
    assert_eq!(list[0].apps.len(), 1);
    assert!(
        !hand_over_files(&mut list, &apps, default(ours)),
        "only once"
    );
    // Both on purpose: nothing changes.
    let mut both = vec![given(ours), given("thunar.desktop")];
    assert!(!hand_over_files(&mut both, &apps, default(ours)));
}
