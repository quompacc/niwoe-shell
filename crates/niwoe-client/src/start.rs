//! Threads and other programs.

use std::process::{Command, Stdio};

use niwoe_sys::activation::TOKEN;

pub fn in_thread(name: &str, work: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(work) {
        tracing::warn!("{name}: {e}");
    }
}

/// Start a program on its own; with the compositor's `token` it may come to
/// the front.
pub fn run(mut command: Command, token: Option<&str>) {
    match token {
        Some(token) => command.env(TOKEN, token),
        None => command.env_remove(TOKEN),
    };
    command
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null());
    std::os::unix::process::CommandExt::process_group(&mut command, 0);
    match command.spawn() {
        Ok(mut child) => in_thread("wait", move || drop(child.wait())),
        Err(e) => tracing::warn!("{:?}: {e}", command.get_program()),
    }
}

/// Log to `file` in `~/.local/state/niwoe`: whoever starts a window leaves
/// its output anywhere.
pub fn log(file_name: &str) {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .log_internal_errors(false);
    match niwoe_sys::panic_log::open_private(file_name) {
        Some(file) => {
            if file
                .metadata()
                .is_ok_and(|m| m.len() > niwoe_sys::stdio::MAX_LOG_LEN)
            {
                let _ = file.set_len(0);
            }
            builder.with_writer(std::sync::Mutex::new(file)).init();
        }
        None => builder
            .with_writer(niwoe_sys::stdio::QuietStdout::default)
            .init(),
    }
}
