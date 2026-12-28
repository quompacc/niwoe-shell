//! niwoe-greeter: the NIWOE login (approved draft "NIWOE Boot und Login").
//!
//! It runs as a Wayland client in a niri of its own that greetd starts as
//! the greeter (`spawn-at-startup "niwoe-greeter"`), talks to greetd over
//! `$GREETD_SOCK`, and on success ends that niri so greetd starts the
//! session. A guard process starts it again after a crash.

mod config;
mod control;
mod flow;
mod greetd;
mod look;
mod niri_look;
mod picture;
mod power;
mod runtime;
mod sessions;
mod transition;
mod users;
mod view;
mod wayland;

use std::process::ExitCode;
use std::sync::OnceLock;

use config::{Parsed, Settings};
use niwoe_guard::{Ended, Next};

/// Exit code without a compositor, as the shell's.
pub const NO_COMPOSITOR: u8 = 3;
/// Exit code without greetd's socket (and not in the preview).
pub const NO_GREETD: u8 = 4;
/// Exit code for a wrong command line.
const USAGE: u8 = 2;

/// Crashes in a row after which the guard gives up.
const MAX_QUICK_CRASHES: u32 = 5;

static SETTINGS: OnceLock<(Settings, Option<std::path::PathBuf>)> = OnceLock::new();

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::from_default_env()
                .add_directive("niwoe_greeter=info".parse().expect("directive")),
        )
        .with_writer(niwoe_sys::stdio::QuietStdout::default)
        .log_internal_errors(false)
        .init();
    niwoe_sys::panic_log::install("niwoe-greeter", "greeter-panic.log");
    no_core_dumps();
    niwoe_i18n::init(None);
    let settings = match config::parse(std::env::args().skip(1), |key| std::env::var(key).ok()) {
        Parsed::Run(settings) => settings,
        Parsed::NiriLook(settings) => {
            let written = niri_look::write(
                &config::Look::load(&settings.config),
                &users::Memory::system(),
                std::path::Path::new(niwoe_wallpaper::login_look::STORE),
            );
            return match written {
                Ok(()) => ExitCode::SUCCESS,
                Err(error) => {
                    eprintln!("niwoe-greeter: {} not written: {error}", niri_look::FILE);
                    ExitCode::FAILURE
                }
            };
        }
        Parsed::Help => {
            println!("{}", config::USAGE);
            return ExitCode::SUCCESS;
        }
        Parsed::Wrong(message) => {
            eprintln!("niwoe-greeter: {message}\n\n{}", config::USAGE);
            return ExitCode::from(USAGE);
        }
    };
    if settings.preview {
        tracing::warn!("preview: no greetd, nobody is logged in");
        return ExitCode::from(runtime::run(&settings, None));
    }
    let Some(socket) = std::env::var_os("GREETD_SOCK").filter(|s| !s.is_empty()) else {
        eprintln!(
            "niwoe-greeter: GREETD_SOCK is not set; the login runs under greetd \
             (--preview shows it without)"
        );
        return ExitCode::from(NO_GREETD);
    };
    let _ = SETTINGS.set((settings, Some(socket.into())));
    let code = niwoe_guard::run("niwoe-greeter", run_guarded, decide);
    // Whatever ended the login: without its niri, greetd starts the
    // session or, after a failure, the greeter again.
    runtime::quit_compositor();
    code
}

fn run_guarded() -> u8 {
    let Some((settings, socket)) = SETTINGS.get() else {
        return 1;
    };
    runtime::run(settings, socket.clone())
}

fn decide(ended: &Ended) -> Next {
    match ended.code {
        Some(0) => Next::Exit(0),
        Some(code) if code == i32::from(NO_COMPOSITOR) => Next::Exit(NO_COMPOSITOR),
        _ if ended.stopped_on_request() => Next::Exit(ended.exit_code()),
        _ if ended.quick_failures < MAX_QUICK_CRASHES => Next::Restart,
        _ => Next::Exit(ended.exit_code()),
    }
}

/// The login holds a password in memory: no core dump may write it to
/// disk and no other process of the greeter user may read it through
/// ptrace or /proc (as the lock does).
fn no_core_dumps() {
    let none = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: plain syscalls on this process with valid arguments.
    unsafe {
        if libc::prctl(libc::PR_SET_DUMPABLE, 0, 0, 0, 0) != 0 {
            tracing::warn!("PR_SET_DUMPABLE: {}", std::io::Error::last_os_error());
        }
        if libc::setrlimit(libc::RLIMIT_CORE, &none) != 0 {
            tracing::warn!("RLIMIT_CORE: {}", std::io::Error::last_os_error());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ended(code: Option<i32>, signal: Option<i32>, quick_failures: u32) -> Ended {
        Ended {
            code,
            signal,
            quick_failures,
            ..Ended::default()
        }
    }

    #[test]
    fn a_crash_restarts_the_login_a_few_times() {
        assert_eq!(decide(&ended(Some(0), None, 0)), Next::Exit(0));
        assert_eq!(decide(&ended(Some(3), None, 0)), Next::Exit(NO_COMPOSITOR));
        assert_eq!(decide(&ended(Some(101), None, 1)), Next::Restart);
        assert_eq!(decide(&ended(None, Some(libc::SIGSEGV), 2)), Next::Restart);
        assert_eq!(
            decide(&ended(Some(101), None, MAX_QUICK_CRASHES)),
            Next::Exit(101)
        );
        assert_eq!(decide(&ended(None, Some(libc::SIGTERM), 0)), Next::Exit(1));
    }
}
