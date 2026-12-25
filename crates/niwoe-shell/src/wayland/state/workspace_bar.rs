//! The workspaces of the taskbar in the running session: a click on one,
//! where programs start, and the first setup.

use std::time::Instant;

use niwoe_config::TaskbarShows;
use niwoe_i18n::t;
use wayland_client::QueueHandle;

use crate::tasks::{Shown, Task};
use crate::wayland::shared_popup::TaskChoice;
use crate::wayland::{NiwoeShell, RepaintReason};
use crate::workspace_bar::{self, Area, Place, Started};

/// Rows of the card besides the programs that are not open: windows, a
/// line, giving it a program, closing.
const WINDOWS: usize = 4;
const PROGRAMS: usize = 4;

impl NiwoeShell {
    /// The taskbar shows workspaces and not single programs.
    pub(crate) fn bar_shows_workspaces(&self) -> bool {
        crate::bar_place::compact()
            && self.workspace_settings.bar.shows == Some(TaskbarShows::Workspaces)
    }

    pub(in crate::wayland) fn workspace_tasks(&self, output: &str) -> Vec<Task> {
        let view = self.compositor.view(output);
        workspace_bar::list(
            &self.workspace_settings.config,
            &view.entries,
            &self.compositor.windows,
            &self.launcher.state.apps,
            Shown {
                output: &view.output,
                workspace: view.active,
                focused: None,
            },
        )
    }

    /// Go to the workspace; the one already in view shows its programs.
    pub(in crate::wayland) fn click_workspace(
        &mut self,
        qh: &QueueHandle<Self>,
        index: usize,
        task: &Task,
        area: &Area,
    ) {
        let Some(screen) = self.popup_screen().map(|screen| screen.name.clone()) else {
            return;
        };
        if area.shown {
            if self.compositor.focused_output.as_deref() != Some(&screen) {
                self.go_to_place(&area.place, &screen);
            }
            let empty = task.windows().next().is_none();
            if !(empty && matches!(area.place, Place::Free(_))) {
                self.open_task_menu(qh, index);
            }
            return;
        }
        self.go_to_place(&area.place, &screen);
        if !task.here.is_empty() {
            return;
        }
        if let Some(window) = task.elsewhere.first() {
            // Only minimised ones: the click asks for them.
            self.niri_focus_window(&window.id);
        } else if self.workspace_settings.bar.start_empty {
            if let Some((app, _)) = area.programs.first() {
                self.start_pinned(qh, app);
            }
        }
    }

    fn go_to_place(&self, place: &Place, screen: &str) {
        match place {
            Place::Free(number) => {
                self.niri_focus_workspace_on(screen, *number);
            }
            Place::Named(name) => {
                let on = |view: &&crate::wayland::types::OutputView| {
                    view.entries.iter().any(|entry| entry.name == *name)
                };
                let there = self.compositor.views.iter().find(on);
                let away = there.is_some_and(|view| view.output != screen);
                if away && self.bar_shows_workspaces() && self.workspace_settings.bar.fetch {
                    self.niri_move_workspace_to_monitor(name, screen);
                }
                self.niri_focus_named_workspace(name);
            }
        }
    }

    /// The shell starts this program: its first window belongs on its
    /// workspace.
    pub(crate) fn note_started(&mut self, program: &str, args: &[String]) {
        let now = Instant::now();
        let started = &mut self.workspace_settings.started;
        started.retain(|one| one.is_due(now));
        started.push(Started::new(program, args, now));
    }

    /// Before a program starts: go to its workspace, or to a free one when
    /// it has none, so its window opens in view.
    pub(crate) fn make_way_for(&mut self, program: &str, args: &[String], in_terminal: bool) {
        let terminal = in_terminal
            .then(crate::launcher::terminal_program)
            .flatten();
        let (program, args) = match &terminal {
            Some(terminal) => (terminal.as_str(), &[][..]),
            None => (program, args),
        };
        self.note_started(program, args);
        let Some(screen) = self.popup_screen() else {
            return;
        };
        let config = &self.workspace_settings.config;
        let apps = &self.launcher.state.apps;
        if let Some(home) = workspace_bar::home_of_command(config, apps, program, args) {
            let view = self.compositor.view(&screen.name);
            let shown = view
                .entries
                .iter()
                .any(|entry| entry.workspace == view.active && entry.name == home);
            if !shown {
                self.go_to_place(&Place::Named(home.to_string()), &screen.name);
            }
            return;
        }
        if !self.bar_shows_workspaces() || !self.workspace_settings.bar.others_free {
            return;
        }
        let tasks = self.workspace_tasks(&screen.name);
        let areas = || tasks.iter().filter_map(|task| task.area.as_ref());
        let on_named = areas().any(|area| area.shown && matches!(area.place, Place::Named(_)));
        if on_named {
            // The last one is the empty one.
            if let Some(free @ Place::Free(_)) = areas().next_back().map(|area| &area.place) {
                self.go_to_place(free, &screen.name);
            }
        }
    }

    /// Once at the start: workspaces saved with Thunar get our file manager.
    pub(in crate::wayland) fn hand_over_files(&mut self) {
        let settings = &mut self.workspace_settings;
        let apps = &self.launcher.state.apps;
        let default = || crate::default_apps::query_default("inode/directory");
        if workspace_bar::hand_over_files(&mut settings.config, apps, default) {
            crate::workspace_settings::save(&settings.config, settings.bar);
            tracing::info!("workspaces: our file manager takes Thunar's place");
        }
    }

    /// Give the taskbar its workspaces the first time it could show them,
    /// but not while the layouts are only being tried out.
    pub(crate) fn set_up_workspace_bar(&mut self) {
        let trying = self.launcher.state.open && self.launcher.welcome.is_some();
        let settings = &mut self.workspace_settings;
        if !crate::bar_place::compact()
            || trying
            || settings.bar.shows.is_some()
            || self.launcher.state.apps.is_empty()
        {
            return;
        }
        let browser = crate::default_apps::query_default("x-scheme-handler/https");
        settings.config = workspace_bar::first_setup(
            &settings.config,
            &self.launcher.state.apps,
            browser.as_deref(),
        );
        settings.bar.shows = Some(TaskbarShows::Workspaces);
        settings.gather = settings
            .config
            .iter()
            .flat_map(|w| w.apps.clone())
            .collect();
        crate::workspace_settings::save(&settings.config, settings.bar);
        tracing::info!("taskbar: {} workspaces set up", settings.config.len());
        self.refresh_workspace_icons();
        self.invalidate_bars();
    }

    /// Put the windows of programs just given to a workspace on it, once
    /// niri has all of them; also the first one of a program the shell
    /// started, when the user went on before it opened.
    pub(in crate::wayland) fn gather_windows(&mut self, opened: Option<u64>) {
        let settings = &mut self.workspace_settings;
        let config = &settings.config;
        let apps = &self.launcher.state.apps;
        let windows = &self.compositor.windows;
        let there = |name: &str| {
            let views = &self.compositor.views;
            views
                .iter()
                .any(|view| view.entries.iter().any(|entry| entry.name == name))
        };
        let ready = config.iter().all(|workspace| there(&workspace.name));
        let mut moves = Vec::new();
        if ready && !settings.gather.is_empty() {
            moves = workspace_bar::strays(config, windows, apps, |_, given| {
                settings.gather.contains(given)
            });
        }
        let mut late = Vec::new();
        let opened = opened.filter(|_| ready).map(|id| id.to_string());
        let window = windows.iter().find(|w| Some(&w.id) == opened.as_ref());
        if let Some(window) = window {
            let started = &mut settings.started;
            if workspace_bar::take_started(started, window, apps, Instant::now()) {
                let one = std::slice::from_ref(window);
                late = workspace_bar::strays(config, one, apps, |_, _| true);
            }
        }
        for (window, workspace) in &moves {
            let follow = self.compositor.focused_window_id.as_ref() == Some(window);
            self.niri_move_window_to_named(window, workspace, follow);
        }
        // Who went on meanwhile stays there.
        for (window, workspace) in &late {
            self.niri_move_window_to_named(window, workspace, false);
        }
        if ready {
            self.workspace_settings.gather.clear();
        }
    }

    pub(crate) fn save_workspace_settings(&mut self) {
        let settings = &self.workspace_settings;
        crate::workspace_settings::save(&settings.config, settings.bar);
    }

    pub(crate) fn change_workspace_bar(
        &mut self,
        qh: &QueueHandle<Self>,
        change: impl FnOnce(&mut niwoe_config::WorkspaceBar),
    ) {
        change(&mut self.workspace_settings.bar);
        self.save_workspace_settings();
        self.warm_task_icons();
        self.invalidate_bars();
        self.draw_panel(qh, RepaintReason::Pointer);
    }
}

/// The rows of a workspace's card: its windows, its programs that are not
/// open, and what can be done with it.
pub(super) fn rows_of(task: &Task, area: &Area) -> (Vec<(String, TaskChoice)>, usize) {
    let mut rows = Vec::new();
    for window in task.windows().take(WINDOWS) {
        let title = Some(window.title.trim()).filter(|title| !title.is_empty());
        let label = title.unwrap_or(t!("Window")).to_string();
        rows.push((label, TaskChoice::Focus(window.id.clone())));
    }
    let listed = rows.len();
    let closed = area.programs.iter().filter(|(_, open)| !open);
    for (app, _) in closed.take(PROGRAMS) {
        let label = t!("Start {name}", name = app.label);
        rows.push((label, TaskChoice::Start(app.clone())));
    }
    if let Place::Named(name) = &area.place {
        let label = t!("Put an app here …").to_string();
        rows.push((label, TaskChoice::Arrange(name.clone())));
    }
    let ids: Vec<String> = task.windows().map(|window| window.id.clone()).collect();
    match ids.len() {
        0 => {}
        1 => rows.push((t!("Close window").into(), TaskChoice::Close(ids))),
        _ => rows.push((t!("Close all windows").into(), TaskChoice::Close(ids))),
    }
    (rows, listed)
}
