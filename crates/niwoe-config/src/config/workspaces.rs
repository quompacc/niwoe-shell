/// A named workspace from the "Arbeitsflächen" page. niri keeps named
/// workspaces even when they are empty, in this order, before its own.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct WorkspaceConfig {
    pub name: String,
}

/// Up to 0.27 the taskbar showed workspaces with programs bound to them.
/// What is left of that in a config: the programs a click on one started.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BoundPrograms {
    /// `.desktop` files, in the order of the taskbar.
    pub desktop_ids: Vec<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct WorkspacesToml {
    list: Vec<WorkspaceToml>,
    /// Only in configs up to 0.27; gone with the next save.
    bar: Option<String>,
}

#[derive(Debug, Clone, Default, Deserialize)]
#[serde(default)]
struct WorkspaceToml {
    name: String,
    symbol: String,
    apps: Vec<BoundToml>,
}

#[derive(Debug, Clone, Deserialize)]
struct BoundToml {
    desktop: String,
}

/// The workspaces the shell made by itself for that taskbar.
const MADE_FOR_THE_BAR: [&str; 8] = [
    "Terminal", "Internet", "Dateien", "Files", "Coding", "Design", "Medien", "Media",
];

impl WorkspacesToml {
    /// The workspaces, and what the old taskbar leaves to be taken over.
    /// Its own workspaces go with it, those of the user stay.
    fn read(self) -> (Vec<WorkspaceConfig>, Option<BoundPrograms>) {
        let old = self.bar.as_deref() == Some("workspaces");
        let first = |w: &WorkspaceToml| w.apps.first().map(|app| app.desktop.clone());
        let bound = old.then(|| BoundPrograms {
            desktop_ids: self.list.iter().filter_map(first).collect(),
        });
        let made = |w: &WorkspaceToml| {
            old && !w.symbol.is_empty() && MADE_FOR_THE_BAR.contains(&w.name.as_str())
        };
        let kept = self.list.into_iter().filter(|w| !made(w));
        let list = kept.map(|w| WorkspaceConfig { name: w.name }).collect();
        (list, bound)
    }
}

/// `raw` with this `[workspaces]` section, or without one when empty.
fn set_workspaces_in_toml(raw: &str, workspaces: &[WorkspaceConfig]) -> String {
    let mut out = strip_toml_section(raw, "workspaces");
    if workspaces.is_empty() {
        return out;
    }
    if !out.ends_with('\n') && !out.is_empty() {
        out.push('\n');
    }
    if !out.is_empty() {
        out.push('\n');
    }
    out.push_str("[workspaces]\nlist = [\n");
    for workspace in workspaces {
        out.push_str(&format!("  {{ name = {:?} }},\n", workspace.name));
    }
    out.push_str("]\n");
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

    fn named(names: &[&str]) -> Vec<WorkspaceConfig> {
        let name = |name: &&str| WorkspaceConfig {
            name: (*name).into(),
        };
        names.iter().map(name).collect()
    }

    #[test]
    fn workspaces_round_trip_through_toml() {
        let list = named(&["Allgemein", "Kommunikation \"privat\""]);
        let raw = set_workspaces_in_toml("[general]\ntheme = \"light\"\n", &list);
        let config = NiwoeConfig::parse(&raw).unwrap();
        assert_eq!(config.workspaces, list);
        assert_eq!(config.general.theme, "light");
        assert_eq!(config.bound_programs, None);
    }

    #[test]
    fn saving_again_replaces_and_empty_removes_the_section() {
        let once = set_workspaces_in_toml("[general]\ntheme = \"dark\"\n", &named(&["A", "B"]));
        let twice = set_workspaces_in_toml(&once, &named(&["A"]));
        assert_eq!(twice.matches("[workspaces]").count(), 1);
        assert_eq!(NiwoeConfig::parse(&twice).unwrap().workspaces.len(), 1);
        let none = set_workspaces_in_toml(&twice, &[]);
        assert!(!none.contains("workspaces"));
        assert!(NiwoeConfig::parse(&none).unwrap().workspaces.is_empty());
    }

    #[test]
    fn the_old_taskbar_leaves_its_programs_and_the_users_workspaces() {
        let old = r#"
[workspaces]
bar = "workspaces"
start_empty = true
others_free = true
fetch = true
list = [
  { name = "Terminal", symbol = "terminal", apps = [{ desktop = "kitty.desktop", app_id = "kitty" }] },
  { name = "Coding", symbol = "code", apps = [] },
  { name = "Kunde", apps = [{ desktop = "a.desktop", app_id = "a" }, { desktop = "b.desktop", app_id = "b" }] },
]
"#;
        let config = NiwoeConfig::parse(old).unwrap();
        assert_eq!(config.workspaces, named(&["Kunde"]));
        let bound = config.bound_programs.unwrap();
        assert_eq!(bound.desktop_ids, ["kitty.desktop", "a.desktop"]);
        // Whoever had single programs already keeps every workspace.
        let config = NiwoeConfig::parse(&old.replace("\"workspaces\"", "\"programs\"")).unwrap();
        assert_eq!(config.workspaces, named(&["Terminal", "Coding", "Kunde"]));
        assert_eq!(config.bound_programs, None);
        // Taken over once: the next start finds nothing to do.
        let after = set_workspaces_in_toml(old, &named(&["Kunde"]));
        assert_eq!(NiwoeConfig::parse(&after).unwrap().bound_programs, None);
    }
}
