//! niwoe-pkgd – the NIWOE package service.
//!
//! Started by D-Bus activation on the system bus as root
//! (`system/dbus/org.niwoe.Packages1.service`), owns `org.niwoe.Packages1`,
//! and ends itself after a minute without work. The shell (and later the
//! store) stays unprivileged and talks to it only over D-Bus; polkit
//! decides who may do what. Interface, rights and threat model:
//! `docs/update-dienst.md`.

mod activity;
mod follow;
mod job;
mod kernels;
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

    fn list(&self) -> Vec<String> {
        snapshot::list_in(Path::new(SNAPSHOT_DIR))
    }

    fn set_aside(&self) -> bool {
        std::fs::read_to_string("/proc/self/mountinfo").is_ok_and(|m| snapshot::set_aside(&m))
    }

    fn free_bytes(&self) -> Option<u64> {
        snapshot::free_bytes(Path::new("/"))
    }

    fn boot_free_bytes(&self) -> Option<u64> {
        snapshot::own_file_system(Path::new("/boot"))
            .then(|| snapshot::free_bytes(Path::new("/boot")).unwrap_or(0))
    }

    fn kernels(&self) -> Result<Vec<String>, String> {
        kernels::of_snapshots(Path::new(SNAPSHOT_DIR)).map_err(|e| e.to_string())
    }

    fn prune(&self, keep: usize, taken: &str) -> Vec<String> {
        snapshot::prune_in(Path::new(SNAPSHOT_DIR), keep, taken)
    }

    fn discard(&self, taken: &str) -> Result<(), String> {
        snapshot::discard_in(Path::new(SNAPSHOT_DIR), taken)
    }

    fn take(&self, reason: Reason) -> Result<String, String> {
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
    if let Err(e) = xbps::close_lock(Path::new("/var/db/xbps/lock")) {
        tracing::warn!("xbps lock: {e}");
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

/// After giving up the name: calls that reached us before are answered,
/// and the service ends once nothing happened for this long.
const QUIET_EXIT: std::time::Duration = std::time::Duration::from_secs(2);

async fn serve() -> zbus::Result<()> {
    let activity = Arc::new(activity::Activity::default());
    let (events, receiver) = tokio::sync::mpsc::channel(service::EVENT_QUEUE);
    let service = service::Service::new(activity.clone(), events, Arc::new(SystemSnapshots));
    let conn = zbus::connection::Builder::system()?
        .name(service::BUS_NAME)?
        .serve_at(service::PATH, service)?
        .build()
        .await?;
    tracing::info!("serving {}", service::BUS_NAME);
    let (idle_tx, idle_rx) = tokio::sync::oneshot::channel();
    let waiting = activity.clone();
    std::thread::Builder::new()
        .name("niwoe-pkgd-idle".into())
        .spawn(move || {
            waiting.wait_idle(service::IDLE_EXIT);
            let _ = idle_tx.send(());
        })
        .map_err(|e| zbus::Error::Failure(e.to_string()))?;
    tokio::spawn(service::forward(conn.clone(), receiver));
    let _ = idle_rx.await;
    // Give the name up first: from now on the bus starts a new instance
    // for new calls instead of handing them to one that is leaving.
    if let Err(e) = conn.release_name(service::BUS_NAME).await {
        tracing::warn!("release name: {e}");
    }
    let _ = tokio::task::spawn_blocking(move || activity.wait_idle(QUIET_EXIT)).await;
    tracing::info!("idle, exiting");
    Ok(())
}
