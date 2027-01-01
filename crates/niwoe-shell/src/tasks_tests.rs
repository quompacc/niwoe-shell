use super::*;

fn app(name: &str, argv: &[&str], id: &str) -> DesktopApp {
    let argv = argv.iter().map(|a| a.to_string()).collect();
    let mut app = DesktopApp::new(name.into(), argv, false);
    app.desktop_id = format!("{id}.desktop");
    app.icon_name = Some(format!("{id}-icon"));
    app
}

fn pin(label: &str, program: &str, args: &[&str]) -> PinnedApp {
    PinnedApp {
        label: label.into(),
        program: program.into(),
        args: args.iter().map(|a| a.to_string()).collect(),
        terminal: false,
        icon_name: None,
    }
}

fn window(id: &str, app_id: &str, workspace: u8) -> WindowInfo {
    WindowInfo {
        id: id.into(),
        title: format!("title {id}"),
        workspace,
        output: Some("DP-1".into()),
        workspace_name: None,
        minimized: false,
        waiting: false,
        app_id: Some(app_id.into()),
    }
}

fn shown(focused: Option<&str>) -> Shown<'_> {
    Shown {
        output: "DP-1",
        workspace: 1,
        focused,
        in_view: &[("DP-1", 1), ("DP-2", 4)],
    }
}

fn ids(windows: &[TaskWindow]) -> Vec<&str> {
    windows.iter().map(|w| w.id.as_str()).collect()
}

#[test]
fn pinned_programs_come_first_and_take_their_windows() {
    let apps = [
        app("Firefox", &["firefox"], "firefox"),
        app("Kitty", &["/usr/bin/kitty"], "kitty"),
        app("Editor", &["featherpad"], "featherpad"),
    ];
    let pins = [
        pin("Terminal", "kitty", &[]),
        pin("Browser", "firefox", &[]),
    ];
    let windows = [
        window("1", "featherpad", 1),
        window("2", "firefox", 1),
        window("3", "firefox", 2),
        window("4", "featherpad", 2),
        window("5", "firefox", 1),
    ];
    let tasks = list(&pins, &windows, &apps, shown(Some("5")));
    let names: Vec<&str> = tasks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Terminal", "Browser", "Editor"]);
    assert_eq!(tasks[0].click(), TaskClick::Start);
    assert_eq!(ids(&tasks[1].here), ["2", "5"]);
    assert_eq!(ids(&tasks[1].away), ["3"]);
    assert_eq!(tasks[1].active, Some(1));
    // An unpinned program shows only what is on this workspace.
    assert_eq!(ids(&tasks[2].here), ["1"]);
    assert!(tasks[2].elsewhere.is_empty() && tasks[2].pin.is_none());
    assert_eq!(tasks[2].icon.as_deref(), Some("featherpad-icon"));
}

#[test]
fn clicks_go_round_the_windows_of_a_program() {
    let apps = [app("Firefox", &["firefox"], "firefox")];
    let pins = [pin("Browser", "firefox", &[])];
    let windows = [
        window("1", "firefox", 1),
        window("2", "firefox", 1),
        WindowInfo {
            output: Some("DP-2".into()),
            ..window("3", "firefox", 4)
        },
        window("4", "firefox", 2),
    ];
    let click =
        |windows: &[WindowInfo], focused| list(&pins, windows, &apps, shown(focused))[0].click();
    let to = |id: &str| TaskClick::Focus(id.into());
    assert_eq!(click(&windows, None), to("1"));
    assert_eq!(click(&windows, Some("1")), to("2"));
    // The one in view on the other monitor, then from the start again.
    assert_eq!(click(&windows, Some("2")), to("3"));
    assert_eq!(click(&windows[2..], None), to("3"));
    // One on a workspace out of sight leads nobody away: a new one here.
    assert_eq!(click(&windows[3..], None), TaskClick::Start);
    assert_eq!(
        click(&windows[..1], Some("1")),
        TaskClick::Minimize("1".into())
    );
}

#[test]
fn programs_from_flathub_are_told_apart() {
    let run = |id: &str| vec!["run".to_string(), id.to_string()];
    let apps = [
        app("One", &["flatpak", "run", "org.a.One"], "org.a.One"),
        app("Two", &["flatpak", "run", "org.a.Two"], "org.a.Two"),
    ];
    let pins = [PinnedApp {
        args: run("org.a.One"),
        ..pin("One", "flatpak", &[])
    }];
    let tasks = list(&pins, &[window("1", "org.a.Two", 1)], &apps, shown(None));
    assert_eq!(tasks.len(), 2);
    assert!(tasks[0].here.is_empty());
    assert_eq!(tasks[1].launch.as_ref().unwrap().args, run("org.a.Two"));
}

#[test]
fn the_settings_and_the_store_are_two_programs() {
    let apps = [
        app(
            "Settings",
            &["niwoe-ctl", "settings", "open"],
            "org.niwoe.Settings",
        ),
        app("Store", &["niwoe-ctl", "store", "open"], "org.niwoe.Store"),
    ];
    let windows = [
        window("1", "org.niwoe.Settings", 1),
        window("2", "org.niwoe.Store", 1),
    ];
    let tasks = list(&[], &windows, &apps, shown(None));
    let names: Vec<_> = tasks.iter().map(|t| t.name.as_str()).collect();
    assert_eq!(names, ["Settings", "Store"]);
}

#[test]
fn windows_without_a_desktop_entry_still_show() {
    let pins = [pin("Notes", "/opt/notes", &[])];
    let windows = [
        window("1", "org.example.Notes", 1),
        window("2", "mystery", 1),
        window("3", "mystery", 1),
        WindowInfo {
            app_id: None,
            ..window("4", "", 1)
        },
        WindowInfo {
            app_id: None,
            ..window("5", "", 1)
        },
    ];
    let tasks = list(&pins, &windows, &[], shown(None));
    assert_eq!(ids(&tasks[0].here), ["1"]);
    assert_eq!(ids(&tasks[1].here), ["2", "3"]);
    assert!(tasks[1].launch.is_none());
    // Without any name each window stands for itself.
    assert_eq!(tasks.len(), 4);
}

#[test]
fn another_monitor_has_its_own_windows() {
    let apps = [app("Firefox", &["firefox"], "firefox")];
    let mut other = window("1", "firefox", 1);
    other.output = Some("HDMI-A-1".into());
    assert!(list(&[], &[other], &apps, shown(None)).is_empty());
}

#[test]
fn programs_of_the_old_workspaces_are_pinned_once() {
    let apps = [
        app("Firefox", &["firefox"], "firefox"),
        app("Kitty", &["/usr/bin/kitty"], "kitty"),
        app("Music", &["niwoe-music"], "music"),
    ];
    let id = |name: &str| {
        apps.iter()
            .find(|a| a.name == name)
            .unwrap()
            .desktop_id
            .clone()
    };
    let bound = [
        id("Kitty"),
        id("Firefox"),
        "gone.desktop".into(),
        id("Music"),
    ];
    let pins = [pin("Browser", "/usr/lib/firefox/firefox", &[])];
    let new = unpinned(&bound, &pins, &apps);
    let names: Vec<&str> = new.iter().map(|pin| pin.label.as_str()).collect();
    assert_eq!(names, ["Kitty", "Music"]);
}

#[test]
fn a_window_that_waits_is_what_a_click_brings_forward() {
    let windows = [
        window("1", "firefox", 1),
        WindowInfo {
            waiting: true,
            ..window("2", "firefox", 1)
        },
    ];
    let tasks = list(&[], &windows, &[], shown(Some("1")));
    assert_eq!(tasks[0].waiting.as_deref(), Some("2"));
    assert_eq!(tasks[0].click(), TaskClick::Focus("2".into()));
}
