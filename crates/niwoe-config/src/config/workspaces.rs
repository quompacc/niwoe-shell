/// A program that always opens on its workspace.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceApp {
    /// The `.desktop` file, e.g. "firefox.desktop".
    #[serde(rename = "desktop")]
    pub desktop_id: String,
    /// What the program's windows report to niri as app-id.
    pub app_id: String,
}

/// A named workspace from the "Arbeitsbereiche" page. niri keeps named
/// workspaces even when they are empty, in this order, before its own.
#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceConfig {
    pub name: String,
    #[serde(default)]
    pub apps: Vec<WorkspaceApp>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct WorkspacesToml {
    list: Vec<WorkspaceConfig>,
}

/// The `[workspaces]` section, without a leading blank line.
fn workspaces_to_toml(workspaces: &[WorkspaceConfig]) -> String {
    let mut out = String::from("[workspaces]\nlist = [\n");
    for workspace in workspaces {
        out.push_str(&format!("  {{ name = {:?}, apps = [", workspace.name));
        for (i, app) in workspace.apps.iter().enumerate() {
            if i > 0 {
                out.push_str(", ");
            }
            out.push_str(&format!(
                "{{ desktop = {:?}, app_id = {:?} }}",
                app.desktop_id, app.app_id
            ));
        }
        out.push_str("] },\n");
    }
    out.push_str("]\n");
    out
}

/// Replace (or drop) the `[workspaces]` section of `raw`.
fn set_workspaces_in_toml(raw: &str, workspaces: &[WorkspaceConfig]) -> String {
    let mut out = strip_toml_section(raw, "workspaces");
    if !workspaces.is_empty() {
        if !out.ends_with('\n') && !out.is_empty() {
            out.push('\n');
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&workspaces_to_toml(workspaces));
    }
    out
}

impl NiwoeConfig {
    /// Replace the `[workspaces]` section of config.toml.
    pub fn save_workspaces(workspaces: &[WorkspaceConfig]) {
        let config_path = config_directory().join("config.toml");
        let raw = fs::read_to_string(&config_path).unwrap_or_default();
        let out = set_workspaces_in_toml(&raw, workspaces);
        if let Some(parent) = config_path.parent() {
            let _ = fs::create_dir_all(parent);
        }
        if let Err(e) = write_atomic(&config_path, out.as_bytes()) {
            warn!("Failed to write workspaces to config: {}", e);
        } else {
            info!("Saved {} workspaces to {:?}", workspaces.len(), config_path);
        }
    }
}

#[cfg(test)]
mod workspaces_tests {
    use super::*;

    fn sample() -> Vec<WorkspaceConfig> {
        vec![
            WorkspaceConfig {
                name: "Allgemein".into(),
                apps: vec![],
            },
            WorkspaceConfig {
                name: "Kommunikation \"privat\"".into(),
                apps: vec![
                    WorkspaceApp {
                        desktop_id: "org.mozilla.Thunderbird.desktop".into(),
                        app_id: "thunderbird".into(),
                    },
                    WorkspaceApp {
                        desktop_id: "spotify.desktop".into(),
                        app_id: "spotify".into(),
                    },
                ],
            },
        ]
    }

    #[test]
    fn workspaces_round_trip_through_toml() {
        let raw = set_workspaces_in_toml("[general]\ntheme = \"light\"\n", &sample());
        let config = NiwoeConfig::parse(&raw).unwrap();
        assert_eq!(config.workspaces, sample());
        assert_eq!(config.general.theme, "light");
    }

    #[test]
    fn saving_again_replaces_and_empty_removes_the_section() {
        let once = set_workspaces_in_toml("[general]\ntheme = \"dark\"\n", &sample());
        let twice = set_workspaces_in_toml(&once, &sample()[..1]);
        assert_eq!(twice.matches("[workspaces]").count(), 1);
        assert_eq!(NiwoeConfig::parse(&twice).unwrap().workspaces.len(), 1);
        let none = set_workspaces_in_toml(&twice, &[]);
        assert!(!none.contains("workspaces"));
        assert!(NiwoeConfig::parse(&none).unwrap().workspaces.is_empty());
    }
}
