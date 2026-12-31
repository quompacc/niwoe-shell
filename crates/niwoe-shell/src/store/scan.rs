//! What pacman knows, read without root on a worker thread: the store's
//! programs in the repositories, the installed packages, which package owns
//! which desktop entry, the repositories and their signatures, and the
//! details of one program when its page opens.
//!
//! Workers fill the shared [`Shared`] state and wake the event loop once
//! per burst; the shell copies what changed (an `Arc`, a small map). The
//! draw path never runs pacman. Only copies on this computer are read;
//! fetching the index is the package service's ([`CHECKED_DB`]).

use std::collections::HashMap;
use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, OnceLock};
use std::time::{Duration, Instant};

use niwoe_catalog::pacman;

/// A query over pacman's local copies; no mirror is asked.
const QUERY_TIMEOUT: Duration = Duration::from_secs(30);
/// Where the package service keeps the repositories as its last check saw
/// them. pacman's own copy only follows with the next change of the system;
/// on a new one it is empty. Installed packages are the same in both.
const CHECKED_DB: &str = "/var/lib/niwoe-pkgd";
/// Where programs put their desktop entries.
const DESKTOP_DIR: &str = "/usr/share/applications";

/// The packages as pacman reported them.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Scan {
    /// Catalogue packages in the repositories: name → (version, summary).
    pub(crate) available: HashMap<String, (String, String)>,
    /// Installed packages: name → (version, summary).
    pub(crate) installed: HashMap<String, (String, String)>,
    /// Package → desktop ids it ships, in the order of their names.
    pub(crate) owners: HashMap<String, Vec<String>>,
    /// Repository (its name in pacman.conf) → every package of it needs a
    /// signature by a trusted key.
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
    pub(crate) plan: Option<pacman::Plan>,
    /// The installed packages that need it: it cannot be removed.
    pub(crate) needed_by: Vec<String>,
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
    if !pacman::valid_package_name(package) {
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

/// What `program` prints; with `partly`, also when it reports a failure
/// for some of what was asked. `None` without an answer.
fn run(program: &str, args: &[&str], partly: bool) -> Option<String> {
    let mut command = Command::new(program);
    command.env("LC_ALL", "C").args(args);
    let out = crate::process::output_with_timeout(&mut command, QUERY_TIMEOUT)?;
    if !out.status.success() {
        tracing::info!(
            "{program} {:?} exited {:?}: {}",
            args.first(),
            out.status,
            String::from_utf8_lossy(&out.stderr).trim()
        );
        if !partly {
            return None;
        }
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

pub(crate) fn query(args: &[&str]) -> Option<String> {
    let checked = std::path::Path::new(CHECKED_DB).join("sync/core.db");
    let mut all = Vec::with_capacity(args.len() + 2);
    if checked.is_file() {
        all.extend(["--dbpath", CHECKED_DB]);
    }
    all.extend(args);
    run("pacman", &all, false)
}

/// The catalogue's names as one anchored pattern for `pacman -Ss`, so it
/// lists only them (the whole index is over 1 MB).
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
    pattern.push_str(")$");
    pattern
}

/// The desktop entries of the system, sorted.
fn desktop_files() -> Vec<String> {
    let mut files: Vec<String> = std::fs::read_dir(DESKTOP_DIR)
        .into_iter()
        .flatten()
        .flatten()
        .filter_map(|e| e.path().into_os_string().into_string().ok())
        .filter(|path| path.ends_with(".desktop"))
        .collect();
    files.sort();
    files
}

/// The repositories of pacman.conf and whether their packages must be
/// signed. One without rules of its own follows the general ones.
fn repositories() -> Vec<(String, bool)> {
    let conf = |args: &[&str]| run("pacman-conf", args, false).unwrap_or_default();
    let general = conf(&["SigLevel"]);
    conf(&["--repo-list"])
        .lines()
        .map(|name| {
            let own = conf(&[&format!("--repo={name}"), "SigLevel"]);
            let rules = if own.trim().is_empty() {
                &general
            } else {
                &own
            };
            (name.to_string(), pacman::must_be_signed(rules))
        })
        .collect()
}

fn run_scan() -> Option<Scan> {
    let mut scan = Scan::default();
    let mut extra = niwoe_catalog::extra::load(&niwoe_catalog::extra::dir());
    let mut icons = std::mem::take(&mut extra.icons);
    scan.flathub = Arc::new(crate::flathub::scan(&mut icons));
    scan.icons = Arc::new(icons);
    scan.extra = Arc::new(extra);
    let fact = |p: &pacman::Listed<'_>| (p.version.to_string(), p.summary.to_string());
    let installed = query(&["-Qs"])?;
    scan.installed = pacman::parse_list(&installed)
        .map(|p| (p.name.to_string(), fact(&p)))
        .collect();
    let files = desktop_files();
    if !files.is_empty() {
        let args: Vec<&str> = ["-Qo", "--"]
            .into_iter()
            .chain(files.iter().map(String::as_str))
            .collect();
        // A desktop entry no package owns is reported, the others are too.
        let owners = run("pacman", &args, true).unwrap_or_default();
        for (package, id) in pacman::parse_owners(&owners) {
            scan.owners
                .entry(package.to_string())
                .or_default()
                .push(id.to_string());
        }
    }
    scan.repositories = repositories();
    let pattern = catalogue_pattern(niwoe_catalog::builtin().iter().map(|e| &e.package));
    // Without a repository index (never fetched) the installed programs
    // still show.
    if let Some(found) = query(&["-Ss", "--", &pattern]) {
        for p in pacman::parse_list(&found) {
            // The first repository that has it is the one pacman takes.
            scan.available
                .entry(p.name.to_string())
                .or_insert_with(|| fact(&p));
        }
    }
    Some(scan)
}

fn read_detail(package: &str, installed: bool) -> Option<Detail> {
    // The repository's entry; for a program installed from elsewhere, the
    // local one.
    let show = query(&["-Si", "--", package]).or_else(|| query(&["-Qi", "--", package]))?;
    let value = |key| pacman::show_value(&show, key).unwrap_or("").to_string();
    let mut detail = Detail {
        version: value("Version"),
        license: value("Licenses").replace("  ", ", "),
        homepage: value("URL"),
        repository: value("Repository"),
        description: value("Description"),
        installed_size: pacman::show_value(&show, "Installed Size")
            .and_then(pacman::parse_size)
            .unwrap_or(0),
        plan: None,
        needed_by: Vec::new(),
        flathub: None,
    };
    if installed {
        if let Some(show) = query(&["-Qi", "--", package]) {
            detail.needed_by = pacman::show_list(&show, "Required By");
        }
    } else {
        detail.plan = plan(package);
        if let Some(plan) = detail.plan.filter(|p| p.installed_size > 0) {
            detail.installed_size = plan.installed_size;
        }
    }
    Some(detail)
}

/// What installing `package` would fetch; pacman only prints it.
fn plan(package: &str) -> Option<pacman::Plan> {
    let out = query(&["-Sp", "--print-format", pacman::PLAN_FORMAT, "--", package])?;
    let list = pacman::parse_plan(&out);
    let args: Vec<&str> = ["-Si", "--"]
        .into_iter()
        .chain(list.iter().map(|(name, _)| *name))
        .collect();
    let sizes = (!list.is_empty()).then(|| query(&args)).flatten();
    Some(pacman::Plan {
        extra: list.iter().filter(|(name, _)| *name != package).count(),
        download: list.iter().map(|(_, size)| size).sum(),
        installed_size: sizes.as_deref().map_or(0, pacman::sum_installed_sizes),
    })
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_pattern_escapes_what_regex_would_read() {
        assert_eq!(
            super::catalogue_pattern(["gtk+3", "0ad", "linux6.18"].iter()),
            r"^(gtk\+3|0ad|linux6\.18)$"
        );
    }

    /// Against the pacman of an Arch system, as a user without rights:
    /// `cargo test -p niwoe-shell real_pacman -- --ignored`.
    #[test]
    #[ignore = "needs Arch with its repository index"]
    fn real_pacman_answers_the_store() {
        let start = std::time::Instant::now();
        let scan = super::run_scan().expect("pacman");
        println!("scan: {:?}", start.elapsed());
        let missing: Vec<_> = niwoe_catalog::builtin()
            .iter()
            .filter(|e| !scan.available.contains_key(&e.package))
            .map(|e| &e.package)
            .collect();
        assert!(missing.is_empty(), "not in the repositories: {missing:?}");
        assert!(scan.installed.len() > 50 && scan.installed.contains_key("glibc"));
        let extra = scan.repositories.iter().find(|(name, _)| name == "extra");
        assert_eq!(extra, Some(&("extra".to_string(), true)));
        println!("{:?} {:?}", scan.repositories, scan.owners);
        assert!(super::plan("gibt-es-nicht").is_none());
        for (package, installed) in [("gnome-mines", false), ("glibc", true)] {
            let start = std::time::Instant::now();
            let detail = super::read_detail(package, installed).expect(package);
            println!("{package} in {:?}: {detail:?}", start.elapsed());
            assert!(!detail.version.is_empty() && detail.installed_size > 0);
            assert!(detail.homepage.starts_with("https://"));
            assert_eq!(detail.plan.is_some(), !installed);
        }
        let mines = super::plan("gnome-mines").unwrap();
        // How much comes along depends on what is installed here.
        assert!(mines.download > 0 && mines.installed_size > mines.download);
    }
}
