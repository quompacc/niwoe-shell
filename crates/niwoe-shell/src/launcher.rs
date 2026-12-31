use niwoe_client::launch;
use niwoe_i18n::t;
use std::{env, path::Path, process::Command};

pub use niwoe_app_catalog::DesktopApp;
use tracing::{info, warn};

#[derive(Debug, Clone)]
pub struct LauncherState {
    pub open: bool,
    pub apps: Vec<DesktopApp>,
}

impl LauncherState {
    pub fn new_with_apps(apps: Vec<DesktopApp>) -> Self {
        Self { open: false, apps }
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
        let before = launch::terminal_args(&terminal_program);
        let mut cmd = Command::new(terminal_program);
        cmd.args(before).arg(program);
        cmd
    } else {
        let mut cmd = Command::new(program);
        if args.is_empty() && launch::is_ours(program) {
            cmd.arg(launch::NEW_WINDOW);
        }
        cmd
    };
    cmd.args(args)
        .env("XDG_SESSION_TYPE", "wayland")
        .env("XDG_CURRENT_DESKTOP", crate::session_env::desktop())
        .env("XDG_SESSION_DESKTOP", "niwoe")
        .env("DESKTOP_SESSION", "niwoe");
    if is_firefox_program(program) && env::var_os("MOZ_ENABLE_WAYLAND").is_none() {
        cmd.env("MOZ_ENABLE_WAYLAND", "1");
    }
    Some(cmd)
}

/// The terminal NIWOE starts: `$TERMINAL` when the user chose one, else
/// Ptyxis, NIWOE's terminal. There is no other fallback: when it is missing
/// the shell says so ([`terminal_missing`]).
pub(crate) fn terminal_program() -> Option<String> {
    pick_terminal(
        env::var("TERMINAL").ok(),
        crate::spawn::is_executable_available,
    )
}

pub(crate) use launch::TERMINAL;

/// What a pinned program starts. NIWOE's own pin for the terminal named
/// kitty until 0.34; one the user set has kitty's icon.
pub(crate) fn pinned_today(app: &niwoe_config::PinnedAppConfig) -> String {
    let ours = app.program == "kitty" && app.icon.as_deref() == Some("utilities-terminal");
    match ours && crate::spawn::is_executable_available(TERMINAL) {
        true => TERMINAL.into(),
        false => app.program.clone(),
    }
}

/// Title and text of the notice when no terminal can be started.
pub(crate) fn terminal_missing() -> (&'static str, &'static str) {
    (
        t!("No terminal"),
        t!("Ptyxis is not installed. Install it with: sudo pacman -S ptyxis"),
    )
}

fn pick_terminal(chosen: Option<String>, installed: impl Fn(&str) -> bool) -> Option<String> {
    chosen
        .filter(|value| !value.trim().is_empty())
        .or_else(|| installed(TERMINAL).then(|| TERMINAL.to_string()))
}

#[cfg(test)]
mod terminal_tests {
    use super::{app_command, pick_terminal};

    #[test]
    fn our_terminal_always_opens_a_window() {
        let args = |program: &str, args: &[&str]| {
            let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
            let command = app_command(program, &args, false).unwrap();
            let args = command.get_args().map(|a| a.to_string_lossy().into_owned());
            args.collect::<Vec<_>>()
        };
        assert_eq!(args("ptyxis", &[]), ["--new-window"]);
        assert_eq!(args("ptyxis", &["--preferences"]), ["--preferences"]);
        assert!(args("firefox", &[]).is_empty());
    }

    #[test]
    fn terminal_is_the_users_choice_or_ours_and_nothing_else() {
        assert_eq!(pick_terminal(None, |_| true).as_deref(), Some("ptyxis"));
        assert_eq!(pick_terminal(None, |name| name != "ptyxis"), None);
        assert_eq!(
            pick_terminal(Some("alacritty".into()), |_| true).as_deref(),
            Some("alacritty")
        );
        assert_eq!(
            pick_terminal(Some(" ".into()), |_| true).as_deref(),
            Some("ptyxis")
        );
        assert_eq!(pick_terminal(None, |_| false), None);
    }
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
