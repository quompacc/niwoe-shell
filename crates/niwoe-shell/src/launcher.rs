use std::{env, path::Path, process::Command};

pub use niwoe_app_catalog::DesktopApp;
use tracing::{info, warn};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LauncherCategory {
    All,
}

#[derive(Debug, Clone)]
pub struct LauncherState {
    pub open: bool,
    pub apps: Vec<DesktopApp>,
    pub category: LauncherCategory,
}

impl LauncherState {
    pub fn new_with_apps(apps: Vec<DesktopApp>) -> Self {
        Self {
            open: false,
            apps,
            category: LauncherCategory::All,
        }
    }

    /// Flip the launcher open/closed. Does NOT rescan the desktop entries:
    /// scanning every applications dir (hundreds of fs reads + TryExec stats) is
    /// done off the event-loop thread via `NiwoeShell::request_launcher_apps_refresh`
    /// so opening the launcher never blocks the UI (LAUNCH-2). The grid renders
    /// immediately from the cached `apps`; a fresh list swaps in within a tick.
    pub fn toggle(&mut self) -> bool {
        self.open = !self.open;
        self.open
    }

    pub fn close(&mut self) {
        self.open = false;
    }

    pub(crate) fn launch_desktop_app(app: DesktopApp) {
        if app.program.trim().is_empty() {
            warn!("ignoring launch request for {}: empty argv", app.name);
            return;
        }
        info!(
            "launching {} (program={} args={:?})",
            app.name, app.program, app.args
        );
        if let Some(cmd) = app_command(&app.program, &app.args, app.terminal) {
            crate::spawn::detached_logged(cmd, &app.name);
        }
    }
}

/// Build the command line for an app: optionally inside the user's terminal,
/// with the session variables apps expect.
pub(crate) fn app_command(program: &str, args: &[String], terminal: bool) -> Option<Command> {
    let mut cmd = if terminal {
        let Some(terminal_program) = terminal_program() else {
            warn!("cannot launch {program:?} in a terminal: no terminal emulator found");
            return None;
        };
        let mut cmd = Command::new(terminal_program);
        cmd.arg("-e").arg(program);
        cmd
    } else {
        Command::new(program)
    };
    cmd.args(args)
        .env("XDG_SESSION_TYPE", "wayland")
        .env("XDG_CURRENT_DESKTOP", "NIWOE")
        .env("XDG_SESSION_DESKTOP", "niwoe")
        .env("DESKTOP_SESSION", "niwoe");
    if is_firefox_program(program) && env::var_os("MOZ_ENABLE_WAYLAND").is_none() {
        cmd.env("MOZ_ENABLE_WAYLAND", "1");
    }
    Some(cmd)
}

pub(crate) fn terminal_program() -> Option<String> {
    env::var("TERMINAL")
        .ok()
        .filter(|value| !value.trim().is_empty())
        .or_else(|| {
            [
                "foot",
                "alacritty",
                "kitty",
                "wezterm",
                "ghostty",
                "kgx",
                "konsole",
                "xterm",
            ]
            .into_iter()
            .find(|candidate| crate::spawn::is_executable_available(candidate))
            .map(str::to_string)
        })
}

fn is_firefox_program(program: &str) -> bool {
    Path::new(program)
        .file_name()
        .and_then(|name| name.to_str())
        .is_some_and(|name| {
            name.eq_ignore_ascii_case("firefox") || name.eq_ignore_ascii_case("firefox-esr")
        })
}

#[cfg(test)]
#[path = "launcher_tests.rs"]
mod tests;
