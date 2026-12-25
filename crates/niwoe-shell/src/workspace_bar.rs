//! The named workspaces in the taskbar of the compact layout, each with its
//! line symbol and its programs; behind them the free ones for all the rest.

use std::time::{Duration, Instant};

use niwoe_app_catalog::DesktopApp;
use niwoe_config::{WorkspaceApp, WorkspaceConfig};
use niwoe_i18n::{mark, t, tr};
use niwoe_ui::effect::Symbol;

use crate::panel::PinnedApp;
use crate::tasks::{pin_of, same_program, Shown, Task, TaskWindow};
use crate::wayland::{WindowInfo, WorkspaceEntry};
use crate::workspace_settings::{app_id_of, MAX_APPS};

/// The line symbols to choose from, by the names they are saved under.
pub(crate) const SYMBOLS: [(&str, Symbol); 12] = [
    ("terminal", Symbol::Terminal),
    ("globe", Symbol::Globe),
    ("folder", Symbol::Folder),
    ("code", Symbol::Code),
    ("cube", Symbol::Package),
    ("music", Symbol::Music),
    ("mail", Symbol::Mail),
    ("document", Symbol::Document),
    ("image", Symbol::Image),
    ("video", Symbol::Video),
    ("game", Symbol::Gamepad),
    ("window", Symbol::Window),
];

pub(crate) fn symbol_of(workspace: &WorkspaceConfig) -> Symbol {
    let known = SYMBOLS.iter().find(|(name, _)| *name == workspace.symbol);
    known.map_or(Symbol::Window, |(_, symbol)| *symbol)
}

/// Where a workspace of the taskbar is.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) enum Place {
    /// One of the settings page, on whichever monitor.
    Named(String),
    /// One of niri's own on this monitor, by its number.
    Free(u8),
}

/// What makes a [`Task`] a workspace.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Area {
    pub(crate) place: Place,
    /// `None` shows the symbol of the program on it.
    pub(crate) symbol: Option<Symbol>,
    /// In view on this monitor.
    pub(crate) shown: bool,
    /// Its programs, and which of them have a window on it.
    pub(crate) programs: Vec<(PinnedApp, bool)>,
}

/// The workspaces of one monitor's bar: the named ones of every monitor,
/// then those of its own that hold something, then an empty one.
pub(crate) fn list(
    config: &[WorkspaceConfig],
    entries: &[WorkspaceEntry],
    windows: &[WindowInfo],
    apps: &[DesktopApp],
    shown: Shown<'_>,
) -> Vec<Task> {
    let mut tasks: Vec<Task> = config
        .iter()
        .map(|workspace| {
            let on = windows
                .iter()
                .filter(|w| w.workspace_name.as_deref() == Some(&workspace.name));
            let programs = workspace
                .apps
                .iter()
                .filter_map(|given| apps.iter().find(|a| a.desktop_id == given.desktop_id))
                .map(|app| {
                    let runs = |w: &WindowInfo| belongs_to(w, app, apps);
                    (pin_of(app), on.clone().any(runs))
                })
                .collect();
            let in_view =
                |e: &WorkspaceEntry| e.workspace == shown.workspace && e.name == workspace.name;
            let area = Area {
                place: Place::Named(workspace.name.clone()),
                symbol: Some(symbol_of(workspace)),
                shown: entries.iter().any(in_view),
                programs,
            };
            task_of(workspace.name.clone(), None, area, on)
        })
        .collect();
    let mut empty: Option<u8> = None;
    let free = entries
        .iter()
        .filter(|entry| !config.iter().any(|named| named.name == entry.name));
    for entry in free {
        let on = windows.iter().filter(|w| {
            w.workspace == entry.workspace
                && w.output.as_deref().unwrap_or_default() == shown.output
        });
        let in_view = entry.workspace == shown.workspace;
        let Some(first) = on.clone().next() else {
            // The one in view stands for all empty ones.
            if empty.is_none() || in_view {
                empty = Some(entry.workspace);
            }
            continue;
        };
        let program = first
            .app_id
            .as_deref()
            .and_then(|id| crate::hub_state::window_app(id, apps));
        let icon = program.and_then(|app| app.icon_name.clone());
        let area = Area {
            place: Place::Free(entry.workspace),
            symbol: None,
            shown: in_view,
            programs: Vec::new(),
        };
        let name = crate::hub_state::window_name(first, apps);
        tasks.push(task_of(
            name,
            icon.or_else(|| first.app_id.clone()),
            area,
            on,
        ));
    }
    if let Some(number) = empty {
        let area = Area {
            place: Place::Free(number),
            symbol: Some(Symbol::Plus),
            shown: number == shown.workspace,
            programs: Vec::new(),
        };
        let name = t!("Free workspace").to_string();
        tasks.push(task_of(name, None, area, std::iter::empty()));
    }
    tasks
}

fn task_of<'a>(
    name: String,
    icon: Option<String>,
    area: Area,
    windows: impl Iterator<Item = &'a WindowInfo>,
) -> Task {
    let (away, here): (Vec<_>, Vec<_>) = windows.partition(|window| window.minimized);
    let entries = |windows: Vec<&WindowInfo>| {
        let entry = |window: &WindowInfo| TaskWindow {
            id: window.id.clone(),
            title: window.title.clone(),
        };
        windows.into_iter().map(entry).collect()
    };
    Task {
        name,
        icon,
        pin: None,
        launch: area.programs.first().map(|(app, _)| app.clone()),
        here: entries(here),
        elsewhere: entries(away),
        active: None,
        area: Some(area),
    }
}

fn belongs_to(window: &WindowInfo, app: &DesktopApp, apps: &[DesktopApp]) -> bool {
    let known = window
        .app_id
        .as_deref()
        .and_then(|id| crate::hub_state::window_app(id, apps));
    known.is_some_and(|known| known.desktop_id == app.desktop_id)
}

/// The workspace the program started by this command is given to.
pub(crate) fn home_of_command<'a>(
    config: &'a [WorkspaceConfig],
    apps: &[DesktopApp],
    program: &str,
    args: &[String],
) -> Option<&'a str> {
    let app = apps
        .iter()
        .filter(|app| !app.terminal)
        .find(|app| same_program(&pin_of(app), program, args))?;
    crate::workspace_settings::home_of(config, &app.desktop_id)
}

/// How long a program may take to show its first window.
const STARTING: Duration = Duration::from_secs(60);

/// A program the shell started: from the Hub, the taskbar or at login. Its
/// window belongs on the program's workspace, also when the user went on
/// meanwhile. A window another program opened, such as a film from the file
/// manager, stays where the user is.
#[derive(Debug, Clone)]
pub(crate) struct Started {
    program: String,
    args: Vec<String>,
    at: Instant,
}

impl Started {
    pub(crate) fn new(program: &str, args: &[String], at: Instant) -> Self {
        Self {
            program: program.into(),
            args: args.to_vec(),
            at,
        }
    }

    pub(crate) fn is_due(&self, now: Instant) -> bool {
        now.saturating_duration_since(self.at) < STARTING
    }

    /// The window is one of this program.
    fn opened(&self, window: &WindowInfo, apps: &[DesktopApp]) -> bool {
        let started = apps
            .iter()
            .filter(|app| !app.terminal)
            .find(|app| same_program(&pin_of(app), &self.program, &self.args));
        let Some((app, id)) = started.zip(window.app_id.as_deref()) else {
            return false;
        };
        belongs_to(window, app, apps) || app_id_of(app).eq_ignore_ascii_case(id)
    }
}

/// Take the program that `window` is the first window of out of `started`.
pub(crate) fn take_started(
    started: &mut Vec<Started>,
    window: &WindowInfo,
    apps: &[DesktopApp],
    now: Instant,
) -> bool {
    started.retain(|one| one.is_due(now));
    let found = started.iter().position(|one| one.opened(window, apps));
    found.map(|at| started.remove(at)).is_some()
}

/// Windows away from the workspace their program is given to, with that
/// workspace. `only` limits it to some programs.
pub(crate) fn strays(
    config: &[WorkspaceConfig],
    windows: &[WindowInfo],
    apps: &[DesktopApp],
    only: impl Fn(&WindowInfo, &WorkspaceApp) -> bool,
) -> Vec<(String, String)> {
    let mut out = Vec::new();
    for window in windows.iter().filter(|window| !window.minimized) {
        let Some(id) = window.app_id.as_deref() else {
            continue;
        };
        let known = crate::hub_state::window_app(id, apps);
        let mine = |given: &WorkspaceApp| {
            let same = known.is_some_and(|app| app.desktop_id == given.desktop_id);
            (same || given.app_id.eq_ignore_ascii_case(id)) && only(window, given)
        };
        let home = config.iter().find(|w| w.apps.iter().any(mine));
        if let Some(home) = home.filter(|w| window.workspace_name.as_deref() != Some(&w.name)) {
            out.push((window.id.clone(), home.name.clone()));
        }
    }
    out
}

/// What a workspace of the first setup is for: its name and symbol, the
/// programs that belong there, and the categories that do too.
type Purpose = (
    &'static str,
    &'static str,
    &'static [&'static str],
    &'static [&'static str],
);

const PURPOSES: [Purpose; 6] = [
    (
        mark!("Terminal"),
        "terminal",
        &["kitty.desktop"],
        &["terminalemulator"],
    ),
    (mark!("Internet"), "globe", &[], &["webbrowser"]),
    (mark!("Files"), "folder", &[], &["filemanager"]),
    (
        mark!("Coding"),
        "code",
        &["code.desktop", "code-oss.desktop"],
        &["ide"],
    ),
    (
        mark!("Design"),
        "cube",
        &[
            "org.freecad.FreeCAD.desktop",
            "org.freecadweb.FreeCAD.desktop",
            "com.bambulab.BambuStudio.desktop",
        ],
        &["3dgraphics", "engineering"],
    ),
    (
        mark!("Media"),
        "music",
        &["org.niwoe.Music.desktop", "org.niwoe.Player.desktop"],
        &[],
    ),
];

/// The workspaces of the first setup with the programs that are installed.
/// `browser` comes first on its workspace. What the user made stays behind
/// them; one that never got a name or a program is dropped.
pub(crate) fn first_setup(
    old: &[WorkspaceConfig],
    apps: &[DesktopApp],
    browser: Option<&str>,
) -> Vec<WorkspaceConfig> {
    let kept: Vec<&WorkspaceConfig> = old
        .iter()
        .filter(|w| !w.apps.is_empty() || !crate::workspace_settings::is_unnamed(&w.name))
        .collect();
    let mut out: Vec<WorkspaceConfig> = Vec::new();
    for (name, symbol, ids, categories) in PURPOSES {
        let name = tr(name);
        if kept.iter().any(|w| w.name.eq_ignore_ascii_case(name)) {
            continue;
        }
        let named = ids
            .iter()
            .filter_map(|id| apps.iter().find(|a| a.desktop_id == *id));
        let fitting = apps.iter().filter(|app| {
            app.categories
                .iter()
                .any(|c| categories.contains(&c.as_str()))
        });
        let mut given: Vec<&DesktopApp> = named.chain(fitting).collect();
        given.sort_by_key(|app| Some(app.desktop_id.as_str()) != browser);
        let mut chosen: Vec<WorkspaceApp> = Vec::new();
        for app in given {
            let taken = |a: &WorkspaceApp| a.desktop_id == app.desktop_id;
            let elsewhere = kept.iter().any(|w| w.apps.iter().any(taken))
                || out.iter().any(|w| w.apps.iter().any(taken));
            if !elsewhere && !chosen.iter().any(taken) && chosen.len() < MAX_APPS {
                chosen.push(WorkspaceApp {
                    desktop_id: app.desktop_id.clone(),
                    app_id: app_id_of(app),
                });
            }
        }
        out.push(WorkspaceConfig {
            name: name.to_string(),
            symbol: symbol.into(),
            apps: chosen,
        });
    }
    out.extend(kept.into_iter().cloned());
    out.truncate(crate::workspace_settings::MAX.max(old.len()));
    out
}

/// Our file manager takes the place of Thunar, which NIWOE brought before
/// it. Only where folders open in ours by default and it has no workspace
/// yet, so who prefers Thunar keeps it. Whether something changed.
pub(crate) fn hand_over_files(
    list: &mut [WorkspaceConfig],
    apps: &[DesktopApp],
    default: impl FnOnce() -> Option<String>,
) -> bool {
    const OURS: &str = "org.niwoe.Files.desktop";
    const BEFORE: &str = "thunar.desktop";
    let has = |id: &str| {
        list.iter()
            .flat_map(|w| &w.apps)
            .any(|a| a.desktop_id == id)
    };
    let Some(ours) = apps.iter().find(|app| app.desktop_id == OURS) else {
        return false;
    };
    if !has(BEFORE) || has(OURS) || default().as_deref() != Some(OURS) {
        return false;
    }
    let given = list.iter_mut().flat_map(|w| &mut w.apps);
    for app in given.filter(|app| app.desktop_id == BEFORE) {
        *app = WorkspaceApp {
            desktop_id: OURS.into(),
            app_id: app_id_of(ours),
        };
    }
    true
}

#[cfg(test)]
#[path = "workspace_bar_tests.rs"]
mod tests;
