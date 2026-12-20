//! niwoe-pkgd – the NIWOE package service.
//!
//! Started by D-Bus activation on the system bus as root
//! (`system/dbus/org.niwoe.Packages1.service`), owns `org.niwoe.Packages1`,
//! and ends itself after a minute without work. The shell (and later the
//! store) stays unprivileged and talks to it only over D-Bus; polkit
//! decides who may do what. Interface, rights and threat model:
//! `docs/update-dienst.md`.

mod follow;
mod job;
mod marker;
mod names;
mod parse;
mod runner;
mod service;
mod snapshot;
mod track;
mod xbps;

use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use job::Snapshots;
use snapshot::Reason;

/// Snapshots of `/` in `/.snapshots` (see `snapshot.rs`).
struct SystemSnapshots;

const SNAPSHOT_DIR: &str = "/.snapshots";

impl Snapshots for SystemSnapshots {
    fn support(&self) -> Result<(), String> {
        snapshot::support(Path::new("/"))
    }

    fn free_bytes(&self) -> Option<u64> {
        snapshot::free_bytes(Path::new("/"))
    }

    fn take(&self, reason: Reason) -> Result<(String, Vec<String>), String> {
        snapshot::take_in(
            Path::new("/"),
            Path::new(SNAPSHOT_DIR),
            reason,
            SystemTime::now(),
        )
    }
}

fn main() {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .init();
    // SAFETY: geteuid/umask have no preconditions.
    if unsafe { libc::geteuid() } != 0 {
        eprintln!("niwoe-pkgd: must run as root (started by D-Bus activation)");
        std::process::exit(1);
    }
    unsafe {
        libc::umask(0o022);
    }
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            tracing::error!("runtime: {e}");
            std::process::exit(1);
        }
    };
    if let Err(e) = runtime.block_on(serve()) {
        tracing::error!("{e}");
        std::process::exit(1);
    }
}

async fn serve() -> zbus::Result<()> {
    let activity = Arc::new(service::Activity::default());
    let (events, receiver) = tokio::sync::mpsc::unbounded_channel();
    let service = service::Service::new(activity.clone(), events, Arc::new(SystemSnapshots));
    let conn = zbus::connection::Builder::system()?
        .name(service::BUS_NAME)?
        .serve_at(service::PATH, service)?
        .build()
        .await?;
    tracing::info!("serving {}", service::BUS_NAME);
    std::thread::Builder::new()
        .name("niwoe-pkgd-idle".into())
        .spawn(move || {
            activity.wait_idle(service::IDLE_EXIT);
            tracing::info!("idle, exiting");
            std::process::exit(0);
        })
        .map_err(|e| zbus::Error::Failure(e.to_string()))?;
    service::forward(conn, receiver).await;
    Ok(())
}
