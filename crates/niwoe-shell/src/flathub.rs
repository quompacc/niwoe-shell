//! Programs from Flathub, beside the package service: flatpak runs as the
//! user and installs into the user's own directory, so nothing here needs
//! root or a password (docs/flatpak.md).
//!
//! Flathub is off until the user turns it on in the store; being on is the
//! remote "flathub" in the user's flatpak, there is no setting of ours. Runs
//! show in the same [`crate::updates::View`] as the package service's: the
//! shell does one thing at a time.

#[path = "flathub/run.rs"]
mod run;

use crate::updates::{update, Entry, Finished, Job, Running};
use niwoe_catalog::flathub::App;
use niwoe_catalog::flatpak::{info_value, parse_size, permissions, Permission};
use std::collections::HashMap;
use std::path::PathBuf;
use std::process::Command;
use std::time::Duration;

pub(crate) const REMOTE: &str = "flathub";
/// Flathub's address with its key, from our package: the key is not taken
/// from the net.
const REPO_FILE: &str = "/usr/share/niwoe/flathub.flatpakrepo";
/// Reading what is installed.
const LOCAL_TIMEOUT: Duration = Duration::from_secs(20);
/// Asking Flathub.
const REMOTE_TIMEOUT: Duration = Duration::from_secs(60);

/// What a run does with flatpak.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Task {
    Install(String),
    Remove(String),
    /// Everything of Flathub; `after` the package service's update.
    Update {
        after: Vec<String>,
    },
    TurnOn,
    TurnOff,
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Source {
    /// flatpak is not installed.
    #[default]
    Missing,
    Off,
    On,
}

/// Flathub's part of a read of the packages.
#[derive(Debug, Default, Clone, PartialEq)]
pub(crate) struct Scan {
    pub(crate) source: Source,
    pub(crate) apps: Vec<App>,
    /// Installed programs: id → version.
    pub(crate) installed: HashMap<String, String>,
}

/// The facts of a program's page that only Flathub has.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub(crate) struct Facts {
    pub(crate) app: App,
    /// `None` when Flathub could not be asked.
    pub(crate) permissions: Option<Vec<Permission>>,
    /// Void's package of the same name.
    pub(crate) void: Option<String>,
    /// Its base has to come along.
    pub(crate) base_missing: bool,
}

fn data_dir() -> Option<PathBuf> {
    let set = |name: &str| std::env::var_os(name).filter(|v| !v.is_empty());
    set("FLATPAK_USER_DIR").map(PathBuf::from).or_else(|| {
        set("XDG_DATA_HOME")
            .map(PathBuf::from)
            .or_else(|| set("HOME").map(|h| PathBuf::from(h).join(".local/share")))
            .map(|d| d.join("flatpak"))
    })
}

/// Flathub's catalogue, as flatpak keeps it.
fn catalogue_dir() -> Option<PathBuf> {
    let arch = std::env::consts::ARCH;
    Some(data_dir()?.join(format!("appstream/{REMOTE}/{arch}/active")))
}

fn ask(args: &[&str], timeout: Duration) -> Option<String> {
    let mut command = Command::new("flatpak");
    command.env("LC_ALL", "C.UTF-8").args(args);
    let out = crate::process::output_with_timeout(&mut command, timeout)?;
    if !out.status.success() {
        let error = String::from_utf8_lossy(&out.stderr);
        tracing::info!("flatpak {args:?}: {}", error.trim());
        return None;
    }
    Some(String::from_utf8_lossy(&out.stdout).into_owned())
}

fn language() -> &'static str {
    match niwoe_i18n::current() {
        niwoe_i18n::Language::German => "de",
        niwoe_i18n::Language::English => "en",
    }
}

fn read_catalogue(only: Option<&str>) -> Vec<App> {
    let Some(file) =
        catalogue_dir().and_then(|d| std::fs::File::open(d.join("appstream.xml")).ok())
    else {
        return Vec::new();
    };
    let mut input = std::io::BufReader::with_capacity(256 * 1024, file);
    niwoe_catalog::flathub::read(&mut input, language(), only).unwrap_or_else(|e| {
        tracing::warn!("flathub: catalogue: {e}");
        Vec::new()
    })
}

/// Reads Flathub's programs and what is installed; on a worker.
pub(crate) fn scan(icons: &mut HashMap<String, PathBuf>) -> Scan {
    let mut out = Scan::default();
    let Some(remotes) = ask(&["remotes", "--user", "--columns=name"], LOCAL_TIMEOUT) else {
        return out;
    };
    if !remotes.lines().any(|l| l.trim() == REMOTE) {
        out.source = Source::Off;
        return out;
    }
    out.source = Source::On;
    out.apps = read_catalogue(None);
    if let Some(dir) = catalogue_dir().map(|d| d.join("icons/128x128")) {
        icons.extend(
            out.apps
                .iter()
                .map(|a| (a.id.clone(), dir.join(format!("{}.png", a.id)))),
        );
    }
    let list = ["list", "--user", "--app", "--columns=application,version"];
    if let Some(list) = ask(&list, LOCAL_TIMEOUT) {
        out.installed = rows(&list)
            .map(|row| (row[0].to_string(), row.get(1).unwrap_or(&"").to_string()))
            .collect();
    }
    out
}

/// The lines of a list whose first column is a program's id.
fn rows(text: &str) -> impl Iterator<Item = Vec<&str>> {
    text.lines()
        .map(|l| l.split('\t').map(str::trim).collect::<Vec<_>>())
        .filter(|row| niwoe_catalog::flathub::valid_id(row[0]))
}

/// The facts of one program's page; on a worker, asks Flathub.
pub(crate) fn detail(id: &str, installed: bool) -> Option<crate::store::scan::Detail> {
    if !niwoe_catalog::flathub::valid_id(id) {
        return None;
    }
    let app = read_catalogue(Some(id)).into_iter().next()?;
    let mut detail = crate::store::scan::Detail {
        license: license(&app.license),
        homepage: app.homepage.clone(),
        ..Default::default()
    };
    let mut facts = Facts::default();
    let size = |text: &str, key| info_value(text, key).and_then(parse_size).unwrap_or(0);
    let metadata = if installed {
        // Its own size, as the list has it.
        if let Some(list) = ask(
            &["list", "--user", "--app", "--columns=application,size"],
            LOCAL_TIMEOUT,
        ) {
            detail.installed_size = rows(&list)
                .find(|row| row[0] == id)
                .and_then(|row| parse_size(row.get(1)?))
                .unwrap_or(0);
        }
        ask(&["info", "--user", "--show-metadata", id], LOCAL_TIMEOUT)
    } else {
        let info = ask(&["remote-info", "--user", REMOTE, id], REMOTE_TIMEOUT);
        if let Some(info) = info {
            let runtimes = ["list", "--user", "--runtime", "--columns=ref"];
            let have = ask(&runtimes, LOCAL_TIMEOUT).unwrap_or_default();
            facts.base_missing =
                !app.runtime.is_empty() && !have.lines().any(|l| l.trim() == app.runtime);
            let mut plan = niwoe_catalog::xbps::Plan {
                extra: usize::from(facts.base_missing),
                download: size(&info, "Download Size"),
                installed_size: size(&info, "Installed Size"),
            };
            detail.installed_size = plan.installed_size;
            if facts.base_missing {
                let runtime = format!("runtime/{}", app.runtime);
                if let Some(base) =
                    ask(&["remote-info", "--user", REMOTE, &runtime], REMOTE_TIMEOUT)
                {
                    plan.download += size(&base, "Download Size");
                }
            }
            detail.plan = Some(plan);
        }
        let args = ["remote-info", "--user", "--show-metadata", REMOTE, id];
        ask(&args, REMOTE_TIMEOUT)
    };
    facts.permissions = metadata.as_deref().map(permissions);
    facts.void = app.void_names().into_iter().find(|name| {
        let mut command = Command::new("xbps-query");
        command.args(["-R", "-p", "homepage", name]);
        crate::process::output_with_timeout(&mut command, LOCAL_TIMEOUT).is_some_and(|out| {
            let homepage = String::from_utf8_lossy(&out.stdout);
            out.status.success() && niwoe_catalog::flathub::same_project(&homepage, &app.urls)
        })
    });
    facts.app = app;
    detail.flathub = Some(Box::new(facts));
    Some(detail)
}

/// "LicenseRef-proprietary=https://…" is no name for a person.
fn license(text: &str) -> String {
    if text.starts_with("LicenseRef-proprietary") {
        return niwoe_i18n::t!("Proprietary").into();
    }
    text.split('=').next().unwrap_or("").to_string()
}

/// Renews the catalogue and asks for updates, when Flathub is on.
pub(crate) fn check() {
    spawn(|| {
        let on = ask(&["remotes", "--user", "--columns=name"], LOCAL_TIMEOUT)
            .is_some_and(|r| r.lines().any(|l| l.trim() == REMOTE));
        if !on {
            update(|v| v.flathub.clear());
            return;
        }
        ask(&["update", "--user", "--appstream", REMOTE], REMOTE_TIMEOUT);
        let entries = updates();
        update(|v| v.flathub = entries);
        // The catalogue may be new.
        crate::store::scan::request(true, crate::store::SCAN_MAX_AGE);
    });
}

fn updates() -> Vec<Entry> {
    let list = ["list", "--user", "--app", "--columns=application,version"];
    let have = ask(&list, LOCAL_TIMEOUT).unwrap_or_default();
    let have: HashMap<&str, &str> = rows(&have)
        .map(|r| (r[0], r.get(1).copied().unwrap_or("")))
        .collect();
    let new = |kind| {
        let columns = "--columns=application,version,download-size";
        ask(
            &["remote-ls", "--user", "--updates", kind, columns, REMOTE],
            REMOTE_TIMEOUT,
        )
        .unwrap_or_default()
    };
    entries(&new("--app"), &new("--runtime"), &have)
}

/// The programs with an update, then their bases as one line.
fn entries(apps: &str, runtimes: &str, have: &HashMap<&str, &str>) -> Vec<Entry> {
    let size = |row: &[&str]| row.get(2).and_then(|s| parse_size(s)).unwrap_or(0);
    let mut out: Vec<Entry> = rows(apps)
        .map(|row| Entry {
            name: row[0].to_string(),
            current: have.get(row[0]).copied().unwrap_or("").to_string(),
            new: row.get(1).copied().unwrap_or("").to_string(),
            download: size(&row),
            effect: String::new(),
        })
        .collect();
    let bases: Vec<u64> = rows(runtimes).map(|row| size(&row)).collect();
    if !bases.is_empty() {
        out.push(Entry {
            name: BASES.to_string(),
            download: bases.iter().sum(),
            ..Entry::default()
        });
    }
    out
}

/// The name of the entry for all bases in the list of updates.
pub(crate) const BASES: &str = "flathub-bases";

fn spawn(f: impl FnOnce() + Send + 'static) {
    let spawned = std::thread::Builder::new()
        .name("niwoe-flathub".into())
        .spawn(f);
    if let Err(e) = spawned {
        tracing::warn!("flathub: {e}");
    }
}

/// Starts a run; the caller made sure that nothing else runs.
pub(crate) fn start(task: Task) {
    update(|v| {
        if !matches!(&task, Task::Update { after } if !after.is_empty()) {
            v.finished = None;
            v.log.clear();
        }
        v.running = Some(Running {
            job: Job::Flathub(task.clone()),
            phase: phase(&task).into(),
            cancellable: true,
            ..Running::default()
        });
    });
    spawn(move || {
        let result = work(&task);
        let changed = match (&task, &result) {
            (Task::Update { after }, _) => {
                let mut all = after.clone();
                if result.is_ok() {
                    all.extend(crate::updates::view().flathub.into_iter().map(|e| e.name));
                }
                all
            }
            (Task::Install(id) | Task::Remove(id), Ok(())) => vec![id.clone()],
            _ => Vec::new(),
        };
        let done = Finished {
            success: result.is_ok(),
            code: result.err().unwrap_or_default().into(),
            changed,
            ..Finished::default()
        };
        crate::updates::end_flathub(done);
    });
}

pub(crate) fn cancel() {
    run::cancel();
}

fn phase(task: &Task) -> &'static str {
    match task {
        Task::Install(_) | Task::Update { .. } => "downloading",
        Task::Remove(_) | Task::TurnOff => "removing",
        Task::TurnOn => "refreshing",
    }
}

/// The commands of a run. Ids are checked and come after the options, so
/// none can be read as one.
fn work(task: &Task) -> Result<(), &'static str> {
    let valid = niwoe_catalog::flathub::valid_id;
    match task {
        Task::Install(id) if valid(id) => run::flatpak(&["install", "--user", "-y", REMOTE, id]),
        Task::Remove(id) if valid(id) => {
            run::flatpak(&["uninstall", "--user", "-y", id])?;
            tidy();
            Ok(())
        }
        Task::Install(_) | Task::Remove(_) => Err("not-found"),
        Task::Update { .. } => {
            run::flatpak(&["update", "--user", "-y"])?;
            tidy();
            Ok(())
        }
        Task::TurnOn => {
            let add = [
                "remote-add",
                "--user",
                "--if-not-exists",
                "--from",
                REMOTE,
                REPO_FILE,
            ];
            run::flatpak(&add)?;
            let catalogue = run::flatpak(&["update", "--user", "--appstream", REMOTE]);
            if catalogue.is_err() {
                // Without its catalogue there is nothing to show: as before.
                ask(&["remote-delete", "--user", REMOTE], LOCAL_TIMEOUT);
            }
            catalogue
        }
        Task::TurnOff => {
            tidy();
            run::flatpak(&["remote-delete", "--user", REMOTE])
        }
    }
}

/// Bases no program needs any more go; they are the big part.
fn tidy() {
    ask(
        &["uninstall", "--user", "-y", "--noninteractive", "--unused"],
        REMOTE_TIMEOUT * 5,
    );
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_updates_name_programs_and_sum_the_bases() {
        let have = HashMap::from([("org.gnome.Calculator", "50.1")]);
        let apps = "org.gnome.Calculator\t51.1\t2.0\u{a0}MB\nnonsense\t1\t1 MB\n";
        let bases = "org.gnome.Platform\t\t400 MB\norg.gnome.Platform.Locale\t\t1 MB\n";
        let list = entries(apps, bases, &have);
        assert_eq!(list.len(), 2);
        assert_eq!(
            (list[0].current.as_str(), list[0].new.as_str()),
            ("50.1", "51.1")
        );
        assert_eq!(list[0].download, 2_000_000);
        assert_eq!(
            (list[1].name.as_str(), list[1].download),
            (BASES, 401_000_000)
        );
        assert!(entries("", "", &have).is_empty());
    }

    #[test]
    fn an_id_that_is_none_never_reaches_flatpak() {
        for bad in ["--system", "gimp", "org.x.y; rm"] {
            assert_eq!(work(&Task::Install(bad.into())), Err("not-found"));
            assert_eq!(work(&Task::Remove(bad.into())), Err("not-found"));
        }
    }

    #[test]
    fn licences_are_named_for_people() {
        niwoe_i18n::with_language(niwoe_i18n::Language::German, || {
            assert_eq!(license("LicenseRef-proprietary=https://x/y"), "Proprietär");
        });
        assert_eq!(license("GPL-3.0-or-later"), "GPL-3.0-or-later");
    }
}
