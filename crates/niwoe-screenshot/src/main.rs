//! `niwoe-screenshot [--start area|screen|window] [--standalone]`: the
//! screenshot tool. The shell starts it (Print, the camera in the bar) and
//! reads one result line from its standard output (see
//! `niwoe_ctl::screenshot::Outcome`); logs go to standard error. With
//! `--standalone` (no shell) it only takes photos. `--magnify` enlarges the
//! frozen screen around the pointer instead (`app/magnify.rs`). `--share`
//! asks what another program may see: the desktop portal starts it
//! (`xdg-desktop-portal-wlr`, `chooser_cmd`) and reads `Monitor: NAME`,
//! `Window: NAME`, or nothing if the user says no.

mod app;

use niwoe_i18n::t;
use std::io::Write;
use std::process::ExitCode;

use niwoe_ctl::screenshot::{Outcome, Start};
use niwoe_screenshot::session::Target;

/// Log lines to stderr; a stream that went away loses them quietly.
#[derive(Clone, Copy, Default)]
struct QuietStderr;

impl Write for QuietStderr {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let _ = std::io::stderr().write_all(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

struct Args {
    start: Target,
    standalone: bool,
    magnify: bool,
    share: bool,
}

fn parse_args(args: &[String]) -> Result<Args, String> {
    let mut out = Args {
        start: Target::Area,
        standalone: false,
        magnify: false,
        share: false,
    };
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        match arg.as_str() {
            "--start" => {
                let word = it
                    .next()
                    .ok_or(t!("--start needs area, screen or window"))?;
                out.start = match Start::parse(word).ok_or(t!("unknown: {word}", word = word))? {
                    Start::Area => Target::Area,
                    Start::Screen => Target::Screen,
                    Start::Window => Target::Window,
                };
            }
            "--standalone" => out.standalone = true,
            "--magnify" => out.magnify = true,
            // One window shows less than the whole screen
            "--share" => (out.share, out.start) = (true, Target::Window),
            other => return Err(t!("unknown argument: {word}", word = other)),
        }
    }
    Ok(out)
}

/// Whether a process called `niwoe-lock` of user `uid` runs: then the
/// session is locked (or locking), and the tool must not show anything.
fn lock_running(uid: u32) -> bool {
    let Ok(dir) = std::fs::read_dir("/proc") else {
        return false;
    };
    dir.flatten().any(|entry| {
        use std::os::unix::fs::MetadataExt;
        let path = entry.path();
        entry.metadata().is_ok_and(|m| m.uid() == uid)
            && std::fs::read_to_string(path.join("comm"))
                .is_ok_and(|c| c.trim_end() == "niwoe-lock")
    })
}

/// Write the result line and let go of stdout, so the shell's read ends
/// while the process may still offer the clipboard.
fn report(outcome: &Outcome, share: bool) {
    let mut out = std::io::stdout();
    if !share || matches!(outcome, Outcome::Shared(_)) {
        let _ = writeln!(out, "{}", outcome.line());
    }
    let _ = out.flush();
    if let Ok(null) = std::fs::File::options().write(true).open("/dev/null") {
        use std::os::fd::AsRawFd;
        // SAFETY: dup2 onto stdout's slot with a valid descriptor.
        unsafe { libc::dup2(null.as_raw_fd(), 1) };
    }
}

fn main() -> ExitCode {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(QuietStderr::default)
        .with_ansi(false)
        .log_internal_errors(false)
        .init();
    niwoe_sys::panic_log::install("niwoe-screenshot", "screenshot-panic.log");
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args = match parse_args(&args) {
        Ok(args) => args,
        Err(error) => {
            eprintln!("niwoe-screenshot: {error}");
            return ExitCode::from(2);
        }
    };
    // SAFETY: getuid cannot fail.
    if lock_running(unsafe { libc::getuid() }) {
        tracing::warn!("the session is locked; no screenshot");
        report(&Outcome::Cancelled, args.share);
        return ExitCode::SUCCESS;
    }
    // One tool at a time per session; a second Print while it is open
    // does nothing. The lock goes once the tool is closed (the clipboard
    // wait after it holds none).
    let lock_path = std::env::var_os("XDG_RUNTIME_DIR").map(|dir| {
        let display = std::env::var("WAYLAND_DISPLAY").ok();
        std::path::PathBuf::from(dir).join(niwoe_sys::single_instance::session_lock_name(
            "niwoe-screenshot",
            display.as_deref(),
        ))
    });
    let mut instance = match lock_path
        .as_deref()
        .map(niwoe_sys::single_instance::try_lock)
    {
        Some(Ok(None)) => {
            tracing::info!("the tool is already open");
            report(&Outcome::Cancelled, args.share);
            return ExitCode::SUCCESS;
        }
        Some(Ok(Some(file))) => Some(file),
        _ => None,
    };
    let options = app::Options {
        start: args.start,
        video_available: !args.standalone
            && app::recorder_installed(std::env::var_os("PATH").as_deref()),
        magnify: args.magnify,
        share: args.share,
    };
    let mut reported = false;
    let result = app::run(options, &mut |outcome| {
        report(outcome, args.share);
        reported = true;
        instance = None;
    });
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            tracing::error!("{error}");
            if !reported {
                report(&Outcome::Failed(error), args.share);
            }
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn arguments() {
        let a = parse_args(&["--start".into(), "window".into(), "--standalone".into()]).unwrap();
        assert_eq!(a.start, Target::Window);
        assert!(a.standalone && !a.magnify);
        assert!(parse_args(&["--magnify".into()]).unwrap().magnify);
        let share = parse_args(&["--share".into()]).unwrap();
        assert!(share.share && share.start == Target::Window);
        assert!(parse_args(&["--start".into()]).is_err());
        assert!(parse_args(&["--start".into(), "x".into()]).is_err());
        assert!(parse_args(&["-v".into()]).is_err());
        assert_eq!(parse_args(&[]).unwrap().start, Target::Area);
    }
}
