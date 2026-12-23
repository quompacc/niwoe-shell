//! What xbps knows, read without root on a worker thread: the store's
//! programs in the repositories, the installed packages, which package owns
//! which desktop entry, the repositories and their signatures, and the
//! details of one program when its page opens.
//!
//! Workers fill the shared [`Shared`] state and wake the event loop once
//! per burst; the shell copies what changed (an `Arc`, a small map). The
//! draw path never runs xbps.

use std::collections::HashMap;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use niwoe_catalog::xbps;

/// A query over the local repository index; slow mirrors are not asked.
const QUERY_TIMEOUT: Duration = Duration::from_secs(30);
/// Where programs put their desktop entries.
const DESKTOP_GLOB: &str = "/usr/share/applications/*.desktop";

/// The packages as xbps reported them.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Scan {
    /// Catalogue packages in the repositories: name → (version, summary).
    pub(crate) available: HashMap<String, (String, String)>,
    /// Installed packages: name → (version, summary).
    pub(crate) installed: HashMap<String, (String, String)>,
    /// Package → desktop ids it ships, in xbps's order.
    pub(crate) owners: HashMap<String, Vec<String>>,
    /// Repository → signed.
    pub(crate) repositories: Vec<(String, bool)>,
    /// The generated descriptions and icons (`niwoe_catalog::extra`);
    /// empty without the package `niwoe-catalog`.
    pub(crate) extra: Arc<niwoe_catalog::extra::Data>,
    /// Its icon files, shared with `super::art`.
    pub(crate) icons: Arc<HashMap<String, std::path::PathBuf>>,
    /// Flathub's programs, when the user turned it on.
    pub(crate) flathub: Arc<crate::flathub::Scan>,
}

/// The facts of a program's page.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Detail {
    pub(crate) version: String,
    pub(crate) license: String,
    pub(crate) homepage: String,
    pub(crate) repository: String,
    /// The package's own English short description.
    pub(crate) description: String,
    /// Bytes on disk: the package when installed, else all it brings.
    pub(crate) installed_size: u64,
    /// For a program not installed: what installing it fetches.
    pub(crate) plan: Option<xbps::Plan>,
    /// For a program from Flathub.
    pub(crate) flathub: Option<Box<crate::flathub::Facts>>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum DetailState {
    Loading,
    Ready(Detail),
    Failed,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub(crate) enum ScanState {
    #[default]
    Idle,
    Loading,
    Ready,
    Failed,
}

#[derive(Default)]
struct Shared {
    scan: Option<Arc<Scan>>,
    state: ScanState,
    scanned_at: Option<Instant>,
    details: HashMap<String, DetailState>,
}

static SHARED: OnceLock<Mutex<Shared>> = OnceLock::new();
static CHANGED: AtomicBool = AtomicBool::new(false);

fn shared() -> &'static Mutex<Shared> {
    SHARED.get_or_init(Default::default)
}

fn change(f: impl FnOnce(&mut Shared)) {
    if let Ok(mut s) = shared().lock() {
        f(&mut s);
    }
    if !CHANGED.swap(true, Ordering::AcqRel) {
        crate::wake::wake();
    }
}

/// Wakes the shell for news that is not in [`Shared`] (rastered icons).
pub(crate) fn notify() {
    change(|_| {});
}

/// Whether the store's data changed since the last call.
pub(crate) fn take_changed() -> bool {
    CHANGED.swap(false, Ordering::AcqRel)
}

/// The newest scan and its state, for the shell.
pub(crate) fn current() -> (Option<Arc<Scan>>, ScanState) {
    shared()
        .lock()
        .map(|s| (s.scan.clone(), s.state.clone()))
        .unwrap_or_default()
}

/// The pages' details known so far.
pub(crate) fn details() -> HashMap<String, DetailState> {
    shared()
        .lock()
        .map(|s| s.details.clone())
        .unwrap_or_default()
}

/// Reads the packages again unless a read runs or a recent one is fresh.
/// `force` after the store changed something.
pub(crate) fn request(force: bool, max_age: Duration) {
    let start = shared()
        .lock()
        .map(|mut s| {
            let fresh = s.scanned_at.is_some_and(|at| at.elapsed() < max_age);
            if s.state == ScanState::Loading || (fresh && !force) {
                return false;
            }
            s.state = ScanState::Loading;
            true
        })
        .unwrap_or(false);
    if start {
        spawn("niwoe-store-scan", move || {
            let scan = run_scan();
            change(|s| {
                s.scanned_at = Some(Instant::now());
                if force {
                    // Sizes and plans change with what is installed; the
                    // open page asks again.
                    s.details.clear();
                }
                match scan {
                    Some(scan) => {
                        s.scan = Some(Arc::new(scan));
                        s.state = ScanState::Ready;
                    }
                    None => s.state = ScanState::Failed,
                }
            });
        });
    }
}

/// Fetches a program's details once.
pub(crate) fn request_detail(package: &str, installed: bool, flathub: bool) {
    if !xbps::valid_package_name(package) {
        return;
    }
    let start = shared()
        .lock()
        .map(|mut s| {
            if s.details.contains_key(package) {
                return false;
            }
            s.details.insert(package.to_string(), DetailState::Loading);
            true
        })
        .unwrap_or(false);
    if start {
        let package = package.to_string();
        spawn("niwoe-store-detail", move || {
            let detail = if flathub {
                crate::flathub::detail(&package, installed)
            } else {
                read_detail(&package, installed)
            };
            change(|s| {
                s.details.insert(
                    package,
                    detail.map_or(DetailState::Failed, DetailState::Ready),
                );
            });
        });
    }
}

fn spawn(name: &str, f: impl FnOnce() + Send + 'static) {
    if let Err(e) = std::thread::Builder::new().name(name.into()).spawn(f) {
        tracing::warn!("store: {name}: {e}");
    }
}

fn query(args: &[&str]) -> Option<String> {
    let mut command = Command::new("xbps-query");
    command.env("LC_ALL", "C").args(args);
    let out = crate::process::output_with_timeout(&mut command, QUERY_TIMEOUT)?;
    if !out.status.success() {
        tracing::info!(
            "xbps-query {args:?} exited {:?}: {}",
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        );
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

/// The catalogue's names as one anchored pattern for `xbps-query -Rs
/// --regex`, so xbps lists only them (the whole index is over 1 MB).
pub(crate) fn catalogue_pattern(names: impl Iterator<Item = impl AsRef<str>>) -> String {
    let mut pattern = String::from("^(");
    for (i, name) in names.enumerate() {
        if i > 0 {
            pattern.push('|');
        }
        for c in name.as_ref().chars() {
            if matches!(c, '+' | '.') {
                pattern.push('\\');
            }
            pattern.push(c);
        }
    }
    pattern.push_str(")-[^-]+_[0-9]+$");
    pattern
}

fn run_scan() -> Option<Scan> {
    let mut scan = Scan::default();
    let mut extra = niwoe_catalog::extra::load(&niwoe_catalog::extra::dir());
    let mut icons = std::mem::take(&mut extra.icons);
    scan.flathub = Arc::new(crate::flathub::scan(&mut icons));
    scan.icons = Arc::new(icons);
    scan.extra = Arc::new(extra);
    let installed = query(&["-l"])?;
    for (name, version, summary) in xbps::parse_installed(&installed) {
        scan.installed
            .insert(name.into(), (version.into(), summary.into()));
    }
    // No desktop entry at all is no error.
    if let Some(owners) = query(&["-o", DESKTOP_GLOB]) {
        for (package, id) in xbps::parse_owners(&owners) {
            scan.owners
                .entry(package.to_string())
                .or_default()
                .push(id.to_string());
        }
    }
    if let Some(repos) = query(&["-L"]) {
        scan.repositories = xbps::parse_repositories(&repos)
            .map(|(url, signed)| (url.to_string(), signed))
            .collect();
    }
    let pattern = catalogue_pattern(niwoe_catalog::builtin().iter().map(|e| &e.package));
    // Without a repository index (offline, never synced) the installed
    // programs still show.
    if let Some(found) = query(&["-Rs", "--regex", &pattern]) {
        for p in xbps::parse_search(&found) {
            scan.available
                .insert(p.name.into(), (p.version.into(), p.summary.into()));
        }
    }
    Some(scan)
}

fn read_detail(package: &str, installed: bool) -> Option<Detail> {
    // The repository's entry; for a program installed from elsewhere, the
    // local one.
    let show = query(&["-R", "--show", package]).or_else(|| query(&["--show", package]))?;
    let value = |key| xbps::show_value(&show, key).unwrap_or("").to_string();
    let mut detail = Detail {
        version: xbps::show_value(&show, "pkgver")
            .and_then(xbps::split_pkgver)
            .map_or_else(String::new, |(_, v)| v.to_string()),
        license: value("license"),
        homepage: value("homepage"),
        repository: value("repository"),
        description: value("short_desc"),
        installed_size: xbps::show_value(&show, "installed_size")
            .and_then(xbps::parse_size)
            .unwrap_or(0),
        plan: None,
        flathub: None,
    };
    if !installed {
        let mut command = Command::new("xbps-install");
        command.env("LC_ALL", "C").args(["-n", package]);
        if let Some(out) = crate::process::output_with_timeout(&mut command, QUERY_TIMEOUT) {
            let plan = xbps::parse_plan(&String::from_utf8_lossy(&out.stdout), package);
            if plan.installed_size > 0 {
                detail.installed_size = plan.installed_size;
            }
            detail.plan = Some(plan);
        }
    }
    Some(detail)
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_pattern_escapes_what_regex_would_read() {
        assert_eq!(
            super::catalogue_pattern(["gtk+3", "0ad", "linux6.18"].iter()),
            r"^(gtk\+3|0ad|linux6\.18)-[^-]+_[0-9]+$"
        );
    }
}
