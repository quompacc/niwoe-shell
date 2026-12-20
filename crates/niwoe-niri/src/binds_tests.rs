use super::*;
use std::fs;

/// A private folder, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new(name: &str) -> Self {
        let path = std::env::temp_dir().join(format!(
            "niwoe-binds-{name}-{}-{:?}",
            std::process::id(),
            std::thread::current().id()
        ));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).unwrap();
        Self(path)
    }

    fn write(&self, name: &str, text: &str) -> PathBuf {
        let path = self.0.join(name);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, text).unwrap();
        path
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

fn normal(binds: &[Bind]) -> Vec<&Bind> {
    binds.iter().filter(|b| !b.switcher).collect()
}

fn find<'a>(binds: &'a [Bind], key: &str) -> &'a Bind {
    binds
        .iter()
        .find(|b| b.key == key)
        .unwrap_or_else(|| panic!("{key} missing"))
}

#[test]
fn the_shipped_configuration_is_read_completely() {
    let dir = Scratch::new("shipped");
    let main = dir.write("config.kdl", include_str!("fixtures/niwoe-config.kdl"));
    let binds = read_from(&main, None).unwrap();
    let text = include_str!("fixtures/niwoe-config.kdl");
    let section = text.split("\nbinds {").nth(1).unwrap();
    let section = &section[..section.find("\n}").unwrap()];
    let written = section
        .lines()
        .filter(|l| l.contains("hotkey-overlay-title"))
        .count();
    assert_eq!(normal(&binds).len(), written);
    // Every binding carries a German title.
    assert!(binds
        .iter()
        .all(|b| matches!(&b.title, Title::Text(t) if !t.is_empty())));

    let close = find(&binds, "Mod+Q");
    assert_eq!(close.action, "close-window");
    assert!(!close.repeat);
    let hub = find(&binds, "Mod+Space");
    assert_eq!(hub.action, "spawn");
    assert_eq!(hub.args, ["niwoe-ctl", "hub", "toggle"]);
    let wheel = find(&binds, "Mod+WheelScrollDown");
    assert_eq!(wheel.cooldown_ms, Some(150));
    assert_eq!(wheel.action, "focus-workspace-down");
    assert_eq!(find(&binds, "Mod+3").args, ["3"]);
    let louder = find(&binds, "XF86AudioRaiseVolume");
    assert!(louder.allow_when_locked);
    assert!(!find(&binds, "Mod+Escape").allow_inhibiting);
    assert_eq!(find(&binds, "Mod+Minus").args, ["-10%"]);

    // The switcher's own section replaces niri's built-in bindings.
    let switcher: Vec<_> = binds.iter().filter(|b| b.switcher).collect();
    assert_eq!(switcher.len(), 2);
    assert_eq!(switcher[0].key, "Alt+Tab");
    assert_eq!(switcher[0].action, "next-window");
}

#[test]
fn includes_follow_niris_order_and_paths() {
    let dir = Scratch::new("includes");
    let home = Scratch::new("includes-home");
    home.write("mine.kdl", "binds { Mod+H { spawn \"from-home\"; } }");
    dir.write(
        "parts/keys.kdl",
        "binds { Mod+Q hotkey-overlay-title=null { close-window; }\n Mod+N { spawn \"nested\"; } }\n\
         include \"more.kdl\"",
    );
    dir.write("parts/more.kdl", "binds { Mod+M { maximize-column; } }");
    let main = dir.write(
        "config.kdl",
        "binds {\n Mod+Q { close-window; }\n Mod+T { spawn \"kitty\"; }\n}\n\
         include \"parts/keys.kdl\"\n\
         include optional=true \"generated/missing.kdl\"\n\
         include \"~/mine.kdl\"\n\
         binds { mod+t { spawn \"alacritty\"; } }\n\
         layout { include \"ignored.kdl\"; }",
    );
    let binds = read_from(&main, Some(&home.0)).unwrap();
    let keys: Vec<_> = normal(&binds).iter().map(|b| b.key.as_str()).collect();
    // A later section replaces earlier bindings of the same key, also when
    // written differently, and moves them to its own place.
    assert_eq!(keys, ["Mod+Q", "Mod+N", "Mod+M", "Mod+H", "mod+t"]);
    assert_eq!(find(&binds, "Mod+Q").title, Title::Hidden);
    assert_eq!(find(&binds, "mod+t").args, ["alacritty"]);
}

#[test]
fn missing_and_broken_files_are_clear_errors() {
    let dir = Scratch::new("errors");
    let missing = dir.0.join("config.kdl");
    assert!(matches!(
        read_from(&missing, None),
        Err(ReadError::Missing(_))
    ));

    let main = dir.write("config.kdl", "binds { Mod+Q { close-window; }\n");
    match read_from(&main, None) {
        Err(ReadError::Syntax(_, error)) => assert_eq!(error.line, 2),
        other => panic!("{other:?}"),
    }

    let main = dir.write("config.kdl", "include \"nowhere.kdl\"");
    assert!(matches!(read_from(&main, None), Err(ReadError::Missing(_))));

    let main = dir.write("config.kdl", "include \"broken.kdl\"");
    dir.write("broken.kdl", "binds {");
    assert!(matches!(read_from(&main, None), Err(ReadError::Syntax(..))));

    dir.write("config.kdl", "include \"a.kdl\"");
    dir.write("a.kdl", "include \"config.kdl\"");
    assert!(matches!(
        read_from(&main, None),
        Err(ReadError::Includes(_, "the file includes itself"))
    ));

    let big = "// x\n".repeat((MAX_FILE_BYTES as usize / 5) + 1);
    dir.write("config.kdl", &big);
    assert!(matches!(
        read_from(&main, None),
        Err(ReadError::Unreadable(..))
    ));

    fs::write(&main, [b'a', b' ', 0xff, 0xfe]).unwrap();
    assert!(matches!(
        read_from(&main, None),
        Err(ReadError::Unreadable(..))
    ));
}

#[test]
fn include_depth_and_count_are_bounded() {
    let dir = Scratch::new("depth");
    for level in 0..12 {
        dir.write(
            &format!("l{level}.kdl"),
            &format!("include \"l{}.kdl\"", level + 1),
        );
    }
    dir.write("l12.kdl", "");
    let error = read_from(&dir.0.join("l0.kdl"), None).unwrap_err();
    assert!(
        matches!(error, ReadError::Includes(_, "includes nest too deeply")),
        "{error}"
    );
    // Nine levels below the main file still work, as in niri.
    dir.write("l9.kdl", "binds { Mod+Z { quit; } }");
    assert_eq!(
        read_from(&dir.0.join("l0.kdl"), None).unwrap()[0].key,
        "Mod+Z"
    );

    dir.write("leaf.kdl", "");
    dir.write("wide.kdl", &"include \"leaf.kdl\"\n".repeat(MAX_FILES + 1));
    assert!(matches!(
        read_from(&dir.0.join("wide.kdl"), None),
        Err(ReadError::Includes(_, "too many included files"))
    ));
}

#[test]
fn the_switcher_has_niris_defaults_unless_configured_or_off() {
    let dir = Scratch::new("switcher");
    let main = dir.write("config.kdl", "binds { Alt+Tab { focus-window-previous; } }");
    let binds = read_from(&main, None).unwrap();
    // Built-in Alt/Mod + Tab/grave, with and without Shift; the normal
    // Alt+Tab binding shadows the switcher's.
    let switcher: Vec<_> = binds.iter().filter(|b| b.switcher).collect();
    assert_eq!(switcher.len(), 7);
    assert!(!switcher.iter().any(|b| b.key == "Alt+Tab"));
    assert!(switcher
        .iter()
        .any(|b| b.key == "Mod+Shift+grave" && b.props == [("filter".into(), "app-id".into())]));

    dir.write("config.kdl", "recent-windows { off; }");
    assert!(read_from(&main, None).unwrap().is_empty());

    dir.write("config.kdl", "recent-windows { binds { } }");
    assert!(read_from(&main, None).unwrap().is_empty());
}

#[test]
fn bindings_without_one_action_are_skipped() {
    let dir = Scratch::new("skip");
    let main = dir.write(
        "config.kdl",
        "recent-windows { off; }\nbinds { Mod+A; Mod+B { }; Mod+C { close-window; }\n /-Mod+D { quit; }\n}",
    );
    let binds = read_from(&main, None).unwrap();
    let keys: Vec<_> = binds.iter().map(|b| b.key.as_str()).collect();
    assert_eq!(keys, ["Mod+C"]);
}

#[test]
fn keys_compare_like_niri() {
    assert_eq!(key_identity("Mod+Shift+Q"), key_identity("shift+MOD+q"));
    assert_eq!(key_identity("Ctrl+X"), key_identity("Control+x"));
    assert_ne!(key_identity("Mod+Q"), key_identity("Super+Q"));
    assert_ne!(key_identity("Mod+Q"), key_identity("Mod+Shift+Q"));
}

#[test]
fn one_document_is_read_without_its_includes() {
    let binds =
        from_text("include \"x.kdl\"\nbinds { Mod+Q { close-window; } }\nrecent-windows { off; }")
            .unwrap();
    assert_eq!(binds.len(), 1);
    assert_eq!(from_text("binds {").unwrap_err().line, 1);
}
