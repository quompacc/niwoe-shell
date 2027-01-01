//! pacman: its argument vectors, the service's own copy of the package
//! databases, and pacman's lock.
//!
//! Arch knows whole updates only: a package installed from a newer index
//! than the rest of the system may need libraries that are not there. So
//! looking for updates never touches the system's index. It refreshes a
//! copy ([`Tools::own_db`]) that shares the list of installed packages, and
//! the plan and the download work with that copy. Only right before an
//! update changes the system does the index take its place ([`adopt`]).

use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use crate::runner::Program;
use crate::snapshot::Reason;

pub struct Tools {
    pub pacman: PathBuf,
    /// pacman's database: `local`, `sync` and the lock `db.lck`.
    pub db: PathBuf,
    /// The copy that is refreshed when looking for updates.
    pub own_db: PathBuf,
    pub marker_dir: PathBuf,
    /// Where the programs' output goes (root only, see `follow.rs`).
    pub output: PathBuf,
    pub boot: PathBuf,
    /// `niwoe-rollback`: returns to a snapshot, writes the boot menu.
    pub rollback: PathBuf,
}

/// One planned package per line, see `parse::parse_plan`.
const FORMAT: &str = "%n|%v|%r|%s";

/// Packages with the keys others are checked with. An update brings them
/// first: with old keys the new packages of the rest would be refused.
pub const KEYRINGS: &[&str] = &["archlinux-keyring", "niwoe-keyring"];

impl Tools {
    pub fn system() -> Self {
        Self {
            pacman: "/usr/bin/pacman".into(),
            db: "/var/lib/pacman".into(),
            own_db: "/var/lib/niwoe-pkgd".into(),
            marker_dir: crate::marker::DIR.into(),
            output: "/var/log/niwoe-pkgd".into(),
            boot: "/boot".into(),
            rollback: "/usr/bin/niwoe-rollback".into(),
        }
    }

    pub fn lock(&self) -> PathBuf {
        self.db.join("db.lck")
    }

    pub fn program(path: &Path, args: &[&str], names: &[String]) -> Program {
        let mut argv: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        if !names.is_empty() {
            argv.push("--".into());
            argv.extend(names.iter().cloned());
        }
        Program::new(path, argv)
    }

    fn pacman(&self, args: &[&str], names: &[String]) -> Program {
        Self::program(&self.pacman, args, names)
    }

    /// Like [`Self::pacman`], with the copy of the database.
    fn own(&self, args: &[&str], names: &[String]) -> Program {
        let db = self.own_db.to_string_lossy();
        let mut all = args.to_vec();
        all.extend(["--dbpath", &db]);
        self.pacman(&all, names)
    }

    pub fn refresh(&self) -> Program {
        self.own(&["-Sy", "--logfile", "/dev/null"], &[])
    }

    pub fn installed(&self) -> Program {
        self.pacman(&["-Q"], &[])
    }

    /// Installed packages older than in the system's own index.
    pub fn outdated(&self) -> Program {
        self.pacman(&["-Qu"], &[])
    }

    /// The keys alone, before the rest of an update.
    pub fn download_keys(&self, names: &[String]) -> Program {
        self.own(&["-Sw", "--needed", "--noconfirm"], names)
    }

    pub fn install_keys(&self, names: &[String]) -> Program {
        self.pacman(&["-S", "--needed", "--noconfirm"], names)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Update,
    Install,
    Remove,
}

impl Kind {
    pub fn reason(self) -> Reason {
        match self {
            Kind::Update => Reason::Update,
            Kind::Install => Reason::Install,
            Kind::Remove => Reason::Remove,
        }
    }

    pub fn plan(self, tools: &Tools, names: &[String]) -> Program {
        let print = ["--print-format", FORMAT];
        match self {
            Kind::Update => tools.own(&[&["-Sup"][..], &print].concat(), &[]),
            Kind::Install => tools.pacman(&[&["-Sp", "--needed"][..], &print].concat(), names),
            // `-s`: with what only they needed. What others still need stays.
            Kind::Remove => tools.pacman(&[&["-Rsp"][..], &print].concat(), names),
        }
    }

    /// Fetches the packages and checks their signatures; changes nothing.
    pub fn download(self, tools: &Tools, names: &[String]) -> Option<Program> {
        match self {
            Kind::Update => Some(tools.own(&["-Suw", "--noconfirm"], &[])),
            Kind::Install => Some(tools.pacman(&["-Sw", "--needed", "--noconfirm"], names)),
            Kind::Remove => None,
        }
    }

    pub fn program(self, tools: &Tools, names: &[String]) -> Program {
        match self {
            Kind::Update => tools.pacman(&["-Su", "--noconfirm"], &[]),
            Kind::Install => tools.pacman(&["-S", "--needed", "--noconfirm"], names),
            Kind::Remove => tools.pacman(&["-Rs", "--noconfirm"], names),
        }
    }
}

/// The copy of the database is ready for pacman: an own directory with the
/// list of installed packages linked in. A lock there is ours alone, left
/// by a download that was cancelled.
pub fn prepare_own_db(tools: &Tools) -> std::io::Result<()> {
    use std::os::unix::fs::DirBuilderExt;
    let dir = &tools.own_db;
    if std::fs::symlink_metadata(dir).is_err() {
        // Readable for all: pacman downloads as a user without rights.
        std::fs::DirBuilder::new().mode(0o755).create(dir)?;
    }
    let meta = std::fs::symlink_metadata(dir)?;
    // SAFETY: geteuid has no preconditions.
    let me = unsafe { libc::geteuid() };
    if !meta.is_dir() || meta.uid() != me || meta.mode() & 0o022 != 0 {
        return Err(std::io::Error::other(format!(
            "{} ist kein eigenes, geschütztes Verzeichnis",
            dir.display()
        )));
    }
    let (link, local) = (dir.join("local"), tools.db.join("local"));
    if std::fs::read_link(&link).ok().as_ref() != Some(&local) {
        let _ = std::fs::remove_file(&link);
        std::os::unix::fs::symlink(&local, &link)?;
    }
    match std::fs::remove_file(dir.join("db.lck")) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e),
        _ => Ok(()),
    }
}

/// Puts the refreshed index in the place of the system's, file by file and
/// each whole. From here until the update is done the index is newer than
/// the system; `Tools::outdated` tells.
pub fn adopt(tools: &Tools) -> std::io::Result<()> {
    let to = tools.db.join("sync");
    std::fs::create_dir_all(&to)?;
    let mut found = false;
    for entry in std::fs::read_dir(tools.own_db.join("sync"))? {
        let from = entry?.path();
        let name = from.file_name().unwrap_or_default().to_string_lossy();
        if !name.ends_with(".db") && !name.ends_with(".db.sig") {
            continue;
        }
        found = true;
        let new = to.join(format!(".{name}.niwoe-new"));
        std::fs::copy(&from, &new)?;
        // pacman compares this time with the server's.
        let time = std::fs::metadata(&from)?.modified()?;
        let file = std::fs::File::options().write(true).open(&new)?;
        file.set_modified(time)?;
        file.sync_all()?;
        std::fs::rename(&new, to.join(&*name))?;
    }
    if found {
        Ok(())
    } else {
        Err(std::io::Error::other("kein Paketverzeichnis geladen"))
    }
}

/// True while another pacman holds the database. Its lock is a file that
/// stays when the computer goes off in the middle; such a one, older than
/// this start and with no pacman running, is removed.
pub fn lock_held(lock: &Path) -> bool {
    held(lock, pacman_runs)
}

fn held(lock: &Path, runs: fn() -> bool) -> bool {
    let Ok(meta) = std::fs::symlink_metadata(lock) else {
        return false;
    };
    let before_this_start = match (meta.modified(), started()) {
        (Ok(time), Some(start)) => time < start,
        _ => false,
    };
    if !before_this_start || runs() {
        return true;
    }
    tracing::warn!("removing the lock of a pacman that ended with the computer");
    std::fs::remove_file(lock).is_err()
}

fn started() -> Option<std::time::SystemTime> {
    let text = std::fs::read_to_string("/proc/uptime").ok()?;
    let secs: f64 = text.split_whitespace().next()?.parse().ok()?;
    std::time::SystemTime::now().checked_sub(std::time::Duration::from_secs_f64(secs))
}

fn pacman_runs() -> bool {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return true;
    };
    // Anybody can call a program that; only root's changes packages.
    let root = |e: &std::fs::DirEntry| e.metadata().is_ok_and(|m| m.uid() == 0);
    entries
        .flatten()
        .filter(root)
        .any(|e| std::fs::read_to_string(e.path().join("comm")).is_ok_and(|c| c.trim() == "pacman"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn tools(tag: &str) -> (PathBuf, Tools) {
        let dir = std::env::temp_dir().join(format!("niwoe-pacman-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("db/local")).unwrap();
        let tools = Tools {
            db: dir.join("db"),
            own_db: dir.join("own"),
            ..Tools::system()
        };
        (dir, tools)
    }

    #[test]
    fn only_the_copy_is_refreshed_and_only_a_change_uses_the_system() {
        let t = Tools::system();
        let own = "/var/lib/niwoe-pkgd";
        for program in [
            t.refresh(),
            Kind::Update.plan(&t, &[]),
            Kind::Update.download(&t, &[]).unwrap(),
            t.download_keys(&["archlinux-keyring".into()]),
        ] {
            assert!(program.args.iter().any(|a| a == own), "{program:?}");
        }
        let sl = ["sl".to_string()];
        for program in [
            t.installed(),
            t.outdated(),
            Kind::Update.program(&t, &[]),
            Kind::Install.plan(&t, &sl),
            Kind::Install.program(&t, &sl),
            Kind::Remove.program(&t, &sl),
        ] {
            assert!(!program.args.iter().any(|a| a == own), "{program:?}");
            assert!(!program.args[0].contains('y'), "{program:?}");
        }
    }

    #[test]
    fn the_index_takes_its_place_whole() {
        let (dir, tools) = tools("adopt");
        prepare_own_db(&tools).unwrap();
        assert!(adopt(&tools).is_err(), "nothing was loaded");
        let own = tools.own_db.join("sync");
        std::fs::create_dir_all(&own).unwrap();
        assert!(adopt(&tools).is_err(), "still nothing");
        std::fs::write(own.join("core.db"), "new").unwrap();
        std::fs::write(own.join("core.db.part"), "half").unwrap();
        std::fs::create_dir_all(tools.db.join("sync")).unwrap();
        std::fs::write(tools.db.join("sync/core.db"), "old").unwrap();
        adopt(&tools).unwrap();
        let sync = tools.db.join("sync");
        assert_eq!(
            std::fs::read_to_string(sync.join("core.db")).unwrap(),
            "new"
        );
        assert_eq!(std::fs::read_dir(&sync).unwrap().count(), 1);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_copy_is_our_own_and_free_of_a_left_lock() {
        use std::os::unix::fs::PermissionsExt;
        let (dir, tools) = tools("own");
        prepare_own_db(&tools).unwrap();
        std::fs::write(tools.own_db.join("db.lck"), "").unwrap();
        prepare_own_db(&tools).unwrap();
        assert!(!tools.own_db.join("db.lck").exists());
        assert_eq!(
            std::fs::read_link(tools.own_db.join("local")).unwrap(),
            tools.db.join("local")
        );
        std::fs::set_permissions(&tools.own_db, std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(prepare_own_db(&tools).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_lock_from_before_the_start_goes_another_stays() {
        let (dir, tools) = tools("lock");
        let lock = tools.lock();
        assert!(!held(&lock, || false));
        let file = std::fs::File::create(&lock).unwrap();
        assert!(held(&lock, || false));
        file.set_modified(std::time::UNIX_EPOCH).unwrap();
        assert!(held(&lock, || true));
        assert!(lock.exists());
        assert!(!held(&lock, || false));
        assert!(!lock.exists());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
