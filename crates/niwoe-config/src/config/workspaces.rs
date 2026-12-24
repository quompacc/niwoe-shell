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

/// A named workspace from the "Arbeitsflächen" page. niri keeps named
/// workspaces even when they are empty, in this order, before its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceConfig {
    pub name: String,
    /// The line symbol the taskbar shows for it, by its name there.
    #[serde(default)]
    pub symbol: String,
    #[serde(default)]
    pub apps: Vec<WorkspaceApp>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default, deny_unknown_fields)]
struct WorkspacesToml {
    bar: Option<TaskbarShows>,
    start_empty: Option<bool>,
    others_free: Option<bool>,
    fetch: Option<bool>,
    list: Vec<WorkspaceConfig>,
}

/// What the taskbar shows beside the start button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TaskbarShows {
    /// The named workspaces, each with its programs.
    Workspaces,
    /// Pinned and open programs, one symbol each.
    Programs,
}

/// How the taskbar treats workspaces.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkspaceBar {
    /// `None` until the workspaces were set up once.
    pub shows: Option<TaskbarShows>,
    /// A click on an empty workspace starts its first program.
    pub start_empty: bool,
    /// Programs given to no workspace start on a free one.
    pub others_free: bool,
    /// A click brings a workspace of another monitor over here.
    pub fetch: bool,
}

impl Default for WorkspaceBar {
    fn default() -> Self {
        Self {
            shows: None,
            start_empty: true,
            others_free: true,
            fetch: true,
        }
    }
}

impl WorkspacesToml {
    fn bar(&self) -> WorkspaceBar {
        let usual = WorkspaceBar::default();
        WorkspaceBar {
            shows: self.bar,
            start_empty: self.start_empty.unwrap_or(usual.start_empty),
            others_free: self.others_free.unwrap_or(usual.others_free),
            fetch: self.fetch.unwrap_or(usual.fetch),
        }
    }
}

/// The `[workspaces]` section, without a leading blank line.
fn workspaces_to_toml(workspaces: &[WorkspaceConfig], bar: WorkspaceBar) -> String {
    let mut out = String::from("[workspaces]\n");
    if let Some(shows) = bar.shows {
        let shows = match shows {
            TaskbarShows::Workspaces => "workspaces",
            TaskbarShows::Programs => "programs",
        };
        out.push_str(&format!(
            "bar = {shows:?}\nstart_empty = {}\nothers_free = {}\nfetch = {}\n",
            bar.start_empty, bar.others_free, bar.fetch
        ));
    }
    out.push_str("list = [\n");
    for workspace in workspaces {
        out.push_str(&format!("  {{ name = {:?}, ", workspace.name));
        if !workspace.symbol.is_empty() {
            out.push_str(&format!("symbol = {:?}, ", workspace.symbol));
        }
        out.push_str("apps = [");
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
fn set_workspaces_in_toml(raw: &str, workspaces: &[WorkspaceConfig], bar: WorkspaceBar) -> String {
    let mut out = strip_toml_section(raw, "workspaces");
    if !workspaces.is_empty() || bar.shows.is_some() {
        if !out.ends_with('\n') && !out.is_empty() {
            out.push('\n');
        }
        if !out.is_empty() {
            out.push('\n');
        }
        out.push_str(&workspaces_to_toml(workspaces, bar));
    }
    out
}

impl NiwoeConfig {
    /// Replace the `[workspaces]` section of config.toml.
    pub fn save_workspaces(workspaces: &[WorkspaceConfig], bar: WorkspaceBar) {
        let config_path = config_directory().join("config.toml");
        let raw = fs::read_to_string(&config_path).unwrap_or_default();
        let out = set_workspaces_in_toml(&raw, workspaces, bar);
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
                symbol: "folder".into(),
                apps: vec![],
            },
            WorkspaceConfig {
                name: "Kommunikation \"privat\"".into(),
                symbol: String::new(),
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
        let raw = set_workspaces_in_toml("[general]\ntheme = \"light\"\n", &sample(), WorkspaceBar::default());
        let config = NiwoeConfig::parse(&raw).unwrap();
        assert_eq!(config.workspaces, sample());
        assert_eq!(config.general.theme, "light");
    }

    #[test]
    fn saving_again_replaces_and_empty_removes_the_section() {
        let once = set_workspaces_in_toml("[general]\ntheme = \"dark\"\n", &sample(), WorkspaceBar::default());
        let twice = set_workspaces_in_toml(&once, &sample()[..1], WorkspaceBar::default());
        assert_eq!(twice.matches("[workspaces]").count(), 1);
        assert_eq!(NiwoeConfig::parse(&twice).unwrap().workspaces.len(), 1);
        let none = set_workspaces_in_toml(&twice, &[], WorkspaceBar::default());
        assert!(!none.contains("workspaces"));
        assert!(NiwoeConfig::parse(&none).unwrap().workspaces.is_empty());
    }

    #[test]
    fn how_the_bar_treats_them_stays_even_without_workspaces() {
        let bar = WorkspaceBar {
            shows: Some(TaskbarShows::Workspaces),
            start_empty: false,
            others_free: true,
            fetch: false,
        };
        let raw = set_workspaces_in_toml("", &[], bar);
        let config = NiwoeConfig::parse(&raw).unwrap();
        assert_eq!((config.workspace_bar, config.workspaces.len()), (bar, 0));
        // Never set up: the defaults, and no choice yet.
        let config = NiwoeConfig::parse("[workspaces]\nlist = []\n").unwrap();
        assert_eq!(config.workspace_bar, WorkspaceBar::default());
    }
}
