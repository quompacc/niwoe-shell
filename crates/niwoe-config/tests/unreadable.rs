//! A config.toml that cannot be read stays as it is, whatever is saved.
//! Alone in its file: it sets the folder for the whole process.

use niwoe_config::{InputConfig, NiwoeConfig, WorkspaceConfig};

#[test]
fn no_save_replaces_what_it_cannot_read() {
    let base = std::env::temp_dir().join(format!("niwoe-unreadable-{}", std::process::id()));
    let file = base.join("niwoe/config.toml");
    std::fs::create_dir_all(file.parent().unwrap()).unwrap();
    // SAFETY: the only test of this process, before anything reads it.
    unsafe { std::env::set_var("XDG_CONFIG_HOME", &base) };
    let odd = b"[general]\ntheme = \"dark\" # \xff\n";
    std::fs::write(&file, odd).unwrap();

    let input = InputConfig {
        keyboard_layout: Some("de".into()),
        ..InputConfig::default()
    };
    let workspaces = [WorkspaceConfig { name: "A".into() }];
    NiwoeConfig::save_input(&input);
    NiwoeConfig::save_workspaces(&workspaces);
    NiwoeConfig::save_theme("light");
    NiwoeConfig::save_cursor("x", 24);
    NiwoeConfig::save_pinned_apps(&[]);
    NiwoeConfig::save_primary_output("DP-1");
    NiwoeConfig::save_idle_timeout(Some(60));
    assert_eq!(std::fs::read(&file).unwrap(), odd);

    // One that is not there is made, and keeps the one thing when the other comes.
    std::fs::remove_file(&file).unwrap();
    NiwoeConfig::save_input(&input);
    NiwoeConfig::save_workspaces(&workspaces);
    let now = NiwoeConfig::load();
    assert_eq!((now.input, now.workspaces.len()), (input, 1));
    let _ = std::fs::remove_dir_all(base);
}
