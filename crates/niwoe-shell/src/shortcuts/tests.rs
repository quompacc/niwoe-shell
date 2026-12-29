use super::*;

/// The shortcuts of NIWOE's shipped configuration (the reader's fixture).
pub(crate) fn shipped() -> Vec<Shortcut> {
    let text = include_str!("../../../niwoe-niri/src/fixtures/niwoe-config.kdl");
    from_binds(&niwoe_niri::binds::from_text(text).unwrap())
}

fn bind(key: &str, action: &str, args: &[&str]) -> Bind {
    let text = format!(
        "recent-windows {{ off; }}\nbinds {{ {key} {{ {action} {}; }} }}",
        args.iter()
            .map(|a| format!("{a:?}"))
            .collect::<Vec<_>>()
            .join(" ")
    );
    niwoe_niri::binds::from_text(&text).unwrap().remove(0)
}

#[test]
fn keys_are_labelled_in_german() {
    assert_eq!(key_labels("Mod+Shift+Q"), ["Super", "Umschalt", "Q"]);
    assert_eq!(
        key_labels("Mod+Shift+Ctrl+Left"),
        ["Super", "Strg", "Umschalt", "←"]
    );
    assert_eq!(key_labels("Mod+Return"), ["Super", "Enter"]);
    assert_eq!(key_labels("Mod+space"), ["Super", "Leertaste"]);
    assert_eq!(key_labels("Ctrl+Alt+Delete"), ["Strg", "Alt", "Entf"]);
    assert_eq!(key_labels("Mod+Page_Down"), ["Super", "Bild ↓"]);
    assert_eq!(key_labels("Mod+WheelScrollDown"), ["Super", "Mausrad ↓"]);
    assert_eq!(key_labels("XF86AudioRaiseVolume"), ["Lauter"]);
    assert_eq!(key_labels("XF86AudioMute"), ["Stumm"]);
    assert_eq!(key_labels("XF86Calculator"), ["Calculator"]);
    assert_eq!(key_labels("Mod+3"), ["Super", "3"]);
    assert_eq!(key_labels("Mod+f11"), ["Super", "F11"]);
    assert_eq!(key_labels("Super+Alt+comma"), ["Super", "Alt", ","]);
    assert_eq!(key_labels("Print"), ["Druck"]);
    assert_eq!(key_labels("ISO_Level3_Shift+e"), ["AltGr", "E"]);
}

#[test]
fn actions_are_described_and_grouped() {
    for (key, action, args, title, group) in [
        (
            "Mod+Q",
            "close-window",
            &[][..],
            "Fenster schließen",
            Group::Windows,
        ),
        (
            "Mod+3",
            "focus-workspace",
            &["3"],
            "Zu Arbeitsfläche 3",
            Group::Workspaces,
        ),
        (
            "Mod+O",
            "toggle-overview",
            &[],
            "Übersicht öffnen oder schließen",
            Group::Workspaces,
        ),
        (
            "Mod+Space",
            "spawn",
            &["niwoe-ctl", "hub", "toggle"],
            "Hub öffnen oder schließen",
            Group::HubAndBar,
        ),
        (
            "Mod+L",
            "spawn",
            &["niwoe-ctl", "lock"],
            "Bildschirm sperren",
            Group::System,
        ),
        (
            "Mod+Return",
            "spawn",
            &["niwoe-ctl", "launch", "terminal"],
            "Terminal öffnen",
            Group::Programs,
        ),
        (
            "Mod+T",
            "spawn",
            &["/usr/bin/kitty"],
            "kitty starten",
            Group::Programs,
        ),
        (
            "Mod+D",
            "spawn-sh",
            &["fuzzel --list"],
            "fuzzel starten",
            Group::Programs,
        ),
        (
            "XF86AudioPlay",
            "spawn",
            &["playerctl", "play-pause"],
            "playerctl starten",
            Group::System,
        ),
        (
            "Mod+Minus",
            "set-column-width",
            &["-10%"],
            "Fenster schmaler",
            Group::Windows,
        ),
        (
            "Mod+Shift+Left",
            "focus-monitor-left",
            &[],
            "Bildschirm links wählen",
            Group::Workspaces,
        ),
        (
            "Mod+Ctrl+Shift+Left",
            "move-column-to-monitor-left",
            &[],
            "Fenster auf den Bildschirm links",
            Group::Windows,
        ),
        (
            "Print",
            "screenshot",
            &[],
            "Bildschirmfoto eines Bereichs",
            Group::System,
        ),
        (
            "Mod+Z",
            "focus-column-right-or-first",
            &[],
            "Focus column right or first",
            Group::Windows,
        ),
        (
            "Mod+K",
            "do-something-new",
            &[],
            "Do something new",
            Group::System,
        ),
    ] {
        let bind = bind(key, action, args);
        assert_eq!(describe(&bind), title, "{key}");
        assert_eq!(super::group(&bind), group, "{key}");
    }
}

#[test]
fn titles_come_first_markup_is_dropped_and_hidden_ones_are_left_out() {
    let text = r#"recent-windows { off; }
binds {
    Mod+A hotkey-overlay-title="<b>Fett</b> &amp; klar" { close-window; }
    Mod+B hotkey-overlay-title=null { close-window; }
    Mod+C { close-window; }
    Mod+D hotkey-overlay-title="" { quit; }
}"#;
    let list = from_binds(&niwoe_niri::binds::from_text(text).unwrap());
    let titles: Vec<_> = list.iter().map(|s| s.title.as_str()).collect();
    assert_eq!(
        titles,
        ["Fett & klar", "Fenster schließen", "Sitzung beenden"]
    );
}

#[test]
fn the_shipped_shortcuts_are_grouped_in_page_order() {
    let list = shipped();
    assert!(list.len() > 60, "{}", list.len());
    assert!(list.windows(2).all(|w| w[0].group <= w[1].group));
    let find = |title: &str| {
        list.iter()
            .find(|s| s.title == title)
            .unwrap_or_else(|| panic!("{title}"))
    };
    let hub = find("Hub öffnen oder schließen");
    assert_eq!(hub.group, Group::HubAndBar);
    assert_eq!(hub.keys, ["Super", "Leertaste"]);
    assert_eq!(find("Terminal öffnen").group, Group::Programs);
    assert_eq!(find("Fenster schließen").group, Group::Windows);
    assert_eq!(find("Zu Arbeitsfläche 3").group, Group::Workspaces);
    assert_eq!(find("Bildschirm sperren").group, Group::System);
    assert_eq!(find("Lauter").keys, ["Lauter"]);
    let shot = find("Bildschirmfoto oder -video aufnehmen");
    assert_eq!(shot.group, Group::System);
    assert_eq!(shot.keys, ["Druck"]);
    // The switcher's own bindings are part of the list.
    assert_eq!(find("Zum nächsten Fenster wechseln").keys, ["Alt", "Tab"]);
    // Every key once.
    let mut ids: Vec<_> = list.iter().map(|s| s.id.as_str()).collect();
    ids.sort();
    ids.dedup();
    assert_eq!(ids.len(), list.len());
}

#[test]
fn unreadable_configurations_give_a_short_reason() {
    let dir = std::env::temp_dir().join(format!("niwoe-shortcuts-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("config.kdl");
    std::fs::write(&path, "binds {\n  Mod+Q { close-window; }\n").unwrap();
    let error = niwoe_niri::binds::read_from(&path, None).unwrap_err();
    assert_eq!(reason(&error), "config.kdl ist fehlerhaft (Zeile 3).");
    std::fs::remove_file(&path).unwrap();
    let error = niwoe_niri::binds::read_from(&path, None).unwrap_err();
    assert_eq!(reason(&error), "config.kdl fehlt.");
    let _ = std::fs::remove_dir_all(&dir);
}

/// Every title of the shipped niri configuration has its English text; a
/// title the user wrote stays.
#[test]
fn shipped_titles_are_shown_in_english_too() {
    let (german, english) = (
        shipped(),
        niwoe_i18n::with_language(niwoe_i18n::Language::English, shipped),
    );
    assert_eq!(german.len(), english.len());
    for (german, english) in german.iter().zip(&english) {
        assert_ne!(german.title, english.title, "{}", german.id);
    }
    niwoe_i18n::with_language(niwoe_i18n::Language::English, || {
        let title = |text: &str| localized(text.to_string());
        assert_eq!(title("Zu Arbeitsfläche 3"), "Go to workspace 3");
        assert_eq!(
            title("Arbeitsfläche darunter (Mausrad)"),
            "Workspace below (mouse wheel)"
        );
        assert_eq!(title("Mein Skript 7"), "Mein Skript 7");
        assert_eq!(title("Notizen (privat)"), "Notizen (privat)");
    });
}

#[test]
fn the_keys_of_our_compositor_are_shown_in_the_users_language() {
    let key = |key: &str, title: &str, group: &str| niwoe_niri::Key {
        key: key.into(),
        title: title.into(),
        group: group.into(),
    };
    let keys = [
        key("Mod+3", "Go to workspace 3", "workspaces"),
        key("Mod+T", "Windows side by side or free", "windows"),
        key("Mod+X", "Something newer", "?"),
    ];
    let list = niwoe_i18n::with_language(niwoe_i18n::Language::German, || own::from_keys(&keys));
    let titles: Vec<_> = list.iter().map(|s| s.title.as_str()).collect();
    let wanted = [
        "Fenster nebeneinander oder frei",
        "Zu Arbeitsfläche 3",
        "Something newer",
    ];
    assert_eq!(titles, wanted);
    assert_eq!(list[1].keys, ["Super", "3"]);
}
