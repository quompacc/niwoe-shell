//! niwoe-preview – "Vorschau": shows pictures, PDF files and 3D bodies, shows
//! and edits texts, source code and Markdown: `niwoe-preview [file]`. With
//! `--pictures` and no file it shows the newest of the user's pictures. One
//! process per window, as the user, without any privilege. Docs:
//! `docs/vorschau.md`, for pictures `docs/bildvorschau.md`.

mod app;
mod bar;
mod book;
mod card;
mod cells;
mod edit;
mod faces;
mod file;
mod find;
mod keep;
mod keys;
mod libre;
mod mark;
mod marks;
mod model;
mod office;
mod page;
mod paper;
mod pdf;
mod picture;
mod point;
#[cfg(test)]
mod preview_tests;
mod raster;
mod render;
mod render_book;
mod render_page;
mod render_sheets;
mod sandbox;
mod search;
mod sheets;
mod solid;
mod solid_text;
mod solid_zip;
mod still;
mod syntax;
mod table;
mod ui;
mod words;
mod wrap;

use std::path::{Path, PathBuf};

const LOG_FILE: &str = "preview.log";

fn main() {
    init_logging();
    niwoe_sys::panic_log::install("niwoe-preview", "preview-panic.log");
    let here = std::env::current_dir().unwrap_or_else(|_| "/".into());
    let mut args = std::env::args_os().skip(1).peekable();
    if args.next_if(|a| a == "--picture").is_some() {
        // Files of strangers, looked at without having been asked for.
        niwoe_sys::limits::own(still::MEMORY);
        std::process::exit(i32::from(!still::run(args)));
    }
    let newest = args.next_if(|a| a == "--pictures").is_some();
    args.next_if(|a| a == "--");
    let all: Vec<PathBuf> = args.map(|a| start(&a, &here)).collect();
    let (mut pictures, files): (Vec<_>, Vec<_>) = all.into_iter().partition(|p| picture::is(p));
    if newest && pictures.is_empty() && files.is_empty() {
        pictures.push(picture::newest());
    }
    // One window for all pictures, one for each other file.
    let mut files = files.into_iter();
    let first = pictures.is_empty().then(|| files.next()).flatten();
    for path in files.take(11) {
        let own = std::env::current_exe().unwrap_or_else(|_| "niwoe-preview".into());
        if let Err(e) = std::process::Command::new(own).arg("--").arg(path).spawn() {
            tracing::warn!("another window: {e}");
        }
    }
    let ran = match pictures.is_empty() {
        true => ui::run(first),
        false => picture::run(pictures),
    };
    if let Err(e) = ran {
        tracing::error!("{e}");
        eprintln!("niwoe-preview: {e}");
        std::process::exit(1);
    }
}

/// The file of an argument: a path or a `file://` address.
fn start(given: &std::ffi::OsStr, here: &Path) -> PathBuf {
    let address = given.to_str().and_then(niwoe_folder::uri::to_path);
    address.unwrap_or_else(|| here.join(given))
}

/// Log to `~/.local/state/niwoe/preview.log`.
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
