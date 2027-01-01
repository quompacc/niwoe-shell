//! The programs in the bar. At the bottom of the screen the pinned ones in
//! their order, then every other program with a window on the workspace
//! shown. One symbol per program, however many windows it has.
//! At the top only those with a minimised window or one that waits.

use std::path::Path;

use crate::launcher::DesktopApp;
use crate::panel::PinnedApp;
use crate::wayland::WindowInfo;

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct TaskWindow {
    pub(crate) id: String,
    pub(crate) title: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub(crate) struct Task {
    pub(crate) name: String,
    pub(crate) icon: Option<String>,
    /// Its place among the pinned programs.
    pub(crate) pin: Option<usize>,
    /// How to start it; `None` for a window whose program is unknown.
    pub(crate) launch: Option<PinnedApp>,
    /// Its windows on the workspace shown.
    pub(crate) here: Vec<TaskWindow>,
    /// Its minimised windows of this workspace, and for a pinned program
    /// those in view on another monitor.
    pub(crate) elsewhere: Vec<TaskWindow>,
    /// The windows of a pinned program on workspaces out of sight. The menu
    /// lists them; a click opens a new one here and leads nobody away.
    pub(crate) away: Vec<TaskWindow>,
    /// The window of `here` that has the focus.
    pub(crate) active: Option<usize>,
    /// Its window that opened while the user was busy elsewhere.
    pub(crate) waiting: Option<String>,
}

/// What a click on a task does.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum TaskClick {
    Start,
    Focus(String),
    Minimize(String),
    Nothing,
}

impl Task {
    fn new(name: String, icon: Option<String>, launch: Option<PinnedApp>) -> Self {
        Self {
            name,
            icon,
            pin: None,
            launch,
            here: Vec::new(),
            elsewhere: Vec::new(),
            away: Vec::new(),
            active: None,
            waiting: None,
        }
    }

    /// Every window, those on the workspace shown first.
    pub(crate) fn windows(&self) -> impl Iterator<Item = &TaskWindow> + Clone {
        self.near().chain(&self.away)
    }

    /// The windows a click goes through.
    fn near(&self) -> impl Iterator<Item = &TaskWindow> + Clone {
        self.here.iter().chain(&self.elsewhere)
    }

    /// Bring its window to the front, or the next one when one of several
    /// has the focus already, but first one that waits; put the only one away; start it when there is
    /// none on this workspace.
    pub(crate) fn click(&self) -> TaskClick {
        if let Some(waiting) = &self.waiting {
            return TaskClick::Focus(waiting.clone());
        }
        let next = match self.active {
            Some(active) if self.near().count() == 1 => {
                let window = self.here.get(active);
                return window.map_or(TaskClick::Nothing, |w| TaskClick::Minimize(w.id.clone()));
            }
            Some(active) => self.near().cycle().nth(active + 1),
            None => self.near().next(),
        };
        next.map_or(TaskClick::Start, |window| {
            TaskClick::Focus(window.id.clone())
        })
    }
}

/// The view of one monitor the tasks are listed for.
#[derive(Clone, Copy)]
pub(crate) struct Shown<'a> {
    pub(crate) output: &'a str,
    pub(crate) workspace: u8,
    pub(crate) focused: Option<&'a str>,
    /// The workspace in view on every monitor.
    pub(crate) in_view: &'a [(&'a str, u8)],
}

impl Shown<'_> {
    fn has(self, window: &WindowInfo) -> bool {
        window.workspace == self.workspace
            && window.output.as_deref().unwrap_or_default() == self.output
    }

    fn sees(self, window: &WindowInfo) -> bool {
        let output = window.output.as_deref().unwrap_or_default();
        !window.minimized && self.in_view.contains(&(output, window.workspace))
    }
}

pub(crate) fn list<'a>(
    pinned: &[PinnedApp],
    windows: impl IntoIterator<Item = &'a WindowInfo>,
    apps: &[DesktopApp],
    shown: Shown<'_>,
) -> Vec<Task> {
    let mut tasks: Vec<Task> = pinned
        .iter()
        .enumerate()
        .map(|(index, pin)| Task {
            pin: Some(index),
            ..Task::new(pin.label.clone(), pin.icon_name.clone(), Some(pin.clone()))
        })
        .collect();
    for window in windows {
        let app = window
            .app_id
            .as_deref()
            .and_then(|id| crate::hub_state::window_app(id, apps));
        let here = shown.has(window);
        let found = tasks.iter().position(|task| match &task.launch {
            Some(launch) => match app {
                Some(app) => same_program(launch, &app.program, &app.args),
                None => names_window(launch, window.app_id.as_deref()),
            },
            None => window.app_id.is_some() && task.icon == window.app_id,
        });
        let index = match found {
            Some(index) => index,
            None if here => {
                tasks.push(task_of(window, app));
                tasks.len() - 1
            }
            None => continue,
        };
        let task = &mut tasks[index];
        let entry = TaskWindow {
            id: window.id.clone(),
            title: window.title.clone(),
        };
        if window.waiting {
            task.waiting = Some(window.id.clone());
        }
        if here && !window.minimized {
            if shown.focused == Some(window.id.as_str()) {
                task.active = Some(task.here.len());
            }
            task.here.push(entry);
        } else if here || (task.pin.is_some() && shown.sees(window)) {
            task.elsewhere.push(entry);
        } else if task.pin.is_some() {
            task.away.push(entry);
        }
    }
    tasks
}

/// A program that is not pinned, from its first window.
fn task_of(window: &WindowInfo, app: Option<&DesktopApp>) -> Task {
    let Some(app) = app else {
        let name = crate::hub_state::window_name(window, &[]);
        return Task::new(name, window.app_id.clone(), None);
    };
    Task::new(
        app.name.clone(),
        app.icon_name.clone().or_else(|| window.app_id.clone()),
        Some(pin_of(app)),
    )
}

/// The program as a pinned one.
pub(crate) fn pin_of(app: &DesktopApp) -> PinnedApp {
    PinnedApp {
        label: app.name.clone(),
        program: app.program.clone(),
        args: app.args.clone(),
        terminal: app.terminal,
        icon_name: app.icon_name.clone(),
    }
}

/// Those of `desktop_ids` that are installed and not among `pinned`.
pub(crate) fn unpinned(
    desktop_ids: &[String],
    pinned: &[PinnedApp],
    apps: &[DesktopApp],
) -> Vec<PinnedApp> {
    desktop_ids
        .iter()
        .filter_map(|id| apps.iter().find(|app| app.desktop_id == *id))
        .filter(|app| {
            !pinned
                .iter()
                .any(|pin| same_program(pin, &app.program, &app.args))
        })
        .map(pin_of)
        .collect()
}

fn base(program: &str) -> &str {
    Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .unwrap_or(program)
}

/// These start several programs, told apart by what follows: all those
/// from Flathub, and the shell's own windows (the settings, the store).
const STARTERS: [&str; 2] = ["flatpak", "niwoe-ctl"];

pub(crate) fn same_program(pin: &PinnedApp, program: &str, args: &[String]) -> bool {
    base(&pin.program) == base(program) && (!STARTERS.contains(&base(program)) || pin.args == args)
}

/// A window without a desktop entry belongs to a pinned program of its name.
fn names_window(pin: &PinnedApp, app_id: Option<&str>) -> bool {
    let program = base(&pin.program);
    app_id.is_some_and(|id| {
        let last = id.rsplit('.').next().unwrap_or(id);
        !program.is_empty()
            && (id.eq_ignore_ascii_case(program) || last.eq_ignore_ascii_case(program))
    })
}

#[cfg(test)]
#[path = "tasks_tests.rs"]
mod tests;
