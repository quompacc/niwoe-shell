use super::*;

#[test]
fn mime_handler_metadata_allows_nodisplay_but_keeps_validation() {
    let raw = "[Desktop Entry]\nType=Application\nName=Installed Handler\nExec=viewer %U\nIcon=viewer.png\nNoDisplay=true\n";
    assert!(DesktopApp::parse(raw).is_err());
    let app = DesktopApp::parse_mime_handler(raw).unwrap();
    assert_eq!(app.name, "Installed Handler");
    assert_eq!(app.icon_name.as_deref(), Some("viewer"));
    assert!(DesktopApp::parse_mime_handler(&(raw.to_owned() + "Hidden=true\n")).is_err());
    assert!(DesktopApp::parse_mime_handler(&raw.replace("Exec=viewer %U\n", "")).is_err());
    assert!(DesktopApp::parse_mime_handler(&raw.replace("Type=Application", "Type=Link")).is_err());
}

#[test]
fn parses_and_normalizes_desktop_entry() {
    let app = DesktopApp::parse("[Desktop Entry]\nType=Application\nName=Firefox\nExec=firefox --new-window %u\nCategories=Network;WebBrowser;\nIcon=firefox.png\n").unwrap();
    assert_eq!(app.name, "Firefox");
    assert_eq!(app.program, "firefox");
    assert_eq!(app.args, ["--new-window"]);
    assert_eq!(app.categories, ["network", "webbrowser"]);
    assert_eq!(app.icon_name.as_deref(), Some("firefox"));
}

#[test]
fn rejects_hidden_non_application_and_missing_try_exec() {
    for (raw, expected) in [
        ("[Desktop Entry]\nType=Link\nName=X\nExec=x\n", "unsupported-type"),
        ("[Desktop Entry]\nType=Application\nName=X\nExec=x\nHidden=true\n", "hidden-or-nodisplay"),
        ("[Desktop Entry]\nType=Application\nName=X\nExec=x\nTryExec=/definitely/missing/niwoe\n", "tryexec-unavailable"),
    ] {
        assert_eq!(DesktopApp::parse(raw).unwrap_err(), expected);
    }
}

#[test]
fn visibility_is_niwoe_specific() {
    assert!(DesktopApp::parse(
        "[Desktop Entry]\nType=Application\nName=X\nExec=x\nOnlyShowIn=NIWOE;\n"
    )
    .is_ok());
    assert_eq!(
        DesktopApp::parse("[Desktop Entry]\nType=Application\nName=X\nExec=x\nOnlyShowIn=GNOME;\n")
            .unwrap_err(),
        "onlyshowin-excludes-niwoe"
    );
    assert_eq!(
        DesktopApp::parse("[Desktop Entry]\nType=Application\nName=X\nExec=x\nNotShowIn=NIWOE;\n")
            .unwrap_err(),
        "notshowin-includes-niwoe"
    );
}

#[test]
fn exec_tokenization_removes_field_codes_and_preserves_quotes() {
    let app = DesktopApp::parse(
        "[Desktop Entry]\nType=Application\nName=X\nExec=app \"two words\" escaped\\sspace %u %%\n",
    )
    .unwrap();
    assert_eq!(app.program, "app");
    assert_eq!(app.args, ["two words", "escaped", "space", "%"]);
}

#[test]
fn helper_and_broken_standalone_entries_are_not_launcher_apps() {
    for desktop_id in NON_LAUNCHER_DESKTOP_IDS {
        assert!(!is_primary_launcher_entry(desktop_id));
    }
    for desktop_id in [
        "kitty.desktop",
        "thunar.desktop",
        "org.gnome.Calculator.desktop",
        "org.gnome.TextEditor.desktop",
    ] {
        assert!(is_primary_launcher_entry(desktop_id));
    }
}

fn app_dirs(tag: &str) -> (PathBuf, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("niwoe-catalog-{tag}-{}", std::process::id()));
    let _ = fs::remove_dir_all(&base);
    let (local, system) = (base.join("local"), base.join("system"));
    fs::create_dir_all(local.join("sub")).unwrap();
    fs::create_dir_all(system.join("sub")).unwrap();
    (base, local, system)
}

fn write_entry(path: PathBuf, name: &str, extra: &str) {
    fs::write(
        path,
        format!("[Desktop Entry]\nType=Application\nName={name}\nExec=app-{name}\n{extra}"),
    )
    .unwrap();
}

#[test]
fn a_hidden_user_entry_hides_the_system_entry_with_the_same_id() {
    let (base, local, system) = app_dirs("hidden");
    write_entry(local.join("foo.desktop"), "Foo", "Hidden=true\n");
    write_entry(system.join("foo.desktop"), "Foo", "");
    write_entry(local.join("nd.desktop"), "Nd", "NoDisplay=true\n");
    write_entry(system.join("nd.desktop"), "Nd", "");
    write_entry(system.join("bar.desktop"), "Bar", "");
    let apps = DesktopApp::load_from_dirs(vec![local, system]);
    let ids: Vec<_> = apps.iter().map(|a| a.desktop_id.as_str()).collect();
    assert_eq!(ids, ["bar.desktop"]);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn the_first_directory_wins_and_an_override_shows_once() {
    let (base, local, system) = app_dirs("override");
    write_entry(local.join("foo.desktop"), "Foo Local", "");
    write_entry(system.join("foo.desktop"), "Foo", "");
    let apps = DesktopApp::load_from_dirs(vec![local, system]);
    let names: Vec<_> = apps.iter().map(|a| a.name.as_str()).collect();
    assert_eq!(names, ["Foo Local"]);
    let _ = fs::remove_dir_all(&base);
}

#[test]
fn subfolders_join_the_desktop_file_id_with_dashes() {
    let (base, local, system) = app_dirs("subdir");
    write_entry(system.join("sub/foo.desktop"), "Sub Foo", "");
    write_entry(local.join("sub-foo.desktop"), "Local Foo", "Hidden=true\n");
    write_entry(system.join("sub/bar.desktop"), "Sub Bar", "");
    // Same name and Exec, different IDs: both stay.
    write_entry(system.join("baz.desktop"), "Sub Bar", "");
    let apps = DesktopApp::load_from_dirs(vec![local, system]);
    let mut ids: Vec<_> = apps.iter().map(|a| a.desktop_id.as_str()).collect();
    ids.sort();
    assert_eq!(ids, ["baz.desktop", "sub-bar.desktop"]);
    let _ = fs::remove_dir_all(&base);
}
