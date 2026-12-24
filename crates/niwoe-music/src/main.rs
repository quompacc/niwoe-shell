//! niwoe-music – NIWOE's music collection: albums, artists, songs and lists
//! of the user's folders, and music from YouTube. mpv plays.
//! Docs: `docs/musik.md`.

mod covers;
mod library;
mod player;
mod scan;
mod store;
mod tags;
mod ui;
mod youtube;

const LOG_FILE: &str = "music.log";

fn main() {
    init_logging();
    niwoe_sys::panic_log::install("niwoe-music", "music-panic.log");
    let Some(_lock) = only_one() else {
        show_running();
        return;
    };
    if let Err(e) = ui::run() {
        tracing::error!("{e}");
        eprintln!("niwoe-music: {e}");
        std::process::exit(1);
    }
}

/// The lock of this session's collection; `None` when one is open already.
fn only_one() -> Option<Option<std::fs::File>> {
    let display = std::env::var("WAYLAND_DISPLAY").ok();
    let name = niwoe_sys::single_instance::session_lock_name("niwoe-music", display.as_deref());
    let Some(dir) = std::env::var_os("XDG_RUNTIME_DIR") else {
        return Some(None);
    };
    match niwoe_sys::single_instance::try_lock(&std::path::Path::new(&dir).join(name)) {
        Ok(Some(lock)) => Some(Some(lock)),
        Ok(None) => None,
        Err(e) => {
            tracing::warn!("lock: {e}");
            Some(None)
        }
    }
}

/// Bring the window that is open to the front.
fn show_running() {
    let shown = niwoe_niri::socket_path().and_then(|niri| {
        let windows = niwoe_niri::windows(&niri)?;
        let ours = |w: &&niwoe_niri::Window| w.app_id.as_deref() == Some(ui::APP_ID);
        match windows.iter().find(ours) {
            Some(w) => {
                let action = niwoe_niri::Action::FocusWindow { id: w.id };
                niwoe_niri::run_action(&niri, action)
            }
            None => Ok(()),
        }
    });
    if let Err(e) = shown {
        tracing::warn!("niri: {e}");
    }
}

/// Log to `~/.local/state/niwoe/music.log`.
fn init_logging() {
    let filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));
    let builder = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_ansi(false)
        .log_internal_errors(false);
    match niwoe_sys::panic_log::open_private(LOG_FILE) {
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
