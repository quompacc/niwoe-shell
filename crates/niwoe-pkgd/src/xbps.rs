//! The xbps programs, their argument vectors, and what the download step
//! needs: which files of a plan to fetch and whether the cache may take
//! them.

use std::path::{Path, PathBuf};

use crate::names;
use crate::parse::Planned;
use crate::runner::Program;
use crate::snapshot::Reason;

pub struct Tools {
    pub install: PathBuf,
    pub remove: PathBuf,
    pub query: PathBuf,
    pub reconfigure: PathBuf,
    /// Downloads one file per URL into the working directory.
    pub fetch: PathBuf,
    /// xbps' package database lock.
    pub lock: PathBuf,
    pub marker_dir: PathBuf,
    /// Where the programs' output goes (root only, see `follow.rs`).
    pub output: PathBuf,
    /// xbps' package cache (its default; see [`own_cachedir`]).
    pub cache: PathBuf,
    /// xbps' configuration directories.
    pub conf_dirs: Vec<PathBuf>,
    pub boot: PathBuf,
    /// Void's script that removes old kernels.
    pub vkpurge: PathBuf,
    /// `niwoe-rollback`: returns to a snapshot, writes the boot menu.
    pub rollback: PathBuf,
}

impl Tools {
    pub fn system() -> Self {
        Self {
            install: "/usr/bin/xbps-install".into(),
            remove: "/usr/bin/xbps-remove".into(),
            query: "/usr/bin/xbps-query".into(),
            reconfigure: "/usr/bin/xbps-reconfigure".into(),
            fetch: "/usr/bin/xbps-fetch".into(),
            lock: "/var/db/xbps/lock".into(),
            marker_dir: crate::marker::DIR.into(),
            output: "/var/log/niwoe-pkgd".into(),
            cache: "/var/cache/xbps".into(),
            conf_dirs: vec!["/etc/xbps.d".into(), "/usr/share/xbps.d".into()],
            boot: "/boot".into(),
            vkpurge: "/usr/bin/vkpurge".into(),
            rollback: "/usr/bin/niwoe-rollback".into(),
        }
    }

    pub fn program(path: &Path, args: &[&str], names: &[String]) -> Program {
        let mut argv: Vec<String> = args.iter().map(|a| a.to_string()).collect();
        if !names.is_empty() {
            argv.push("--".into());
            argv.extend(names.iter().cloned());
        }
        Program::new(path, argv)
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

    pub fn dry_program(self, tools: &Tools, names: &[String]) -> Program {
        match self {
            Kind::Update => Tools::program(&tools.install, &["-n", "-u"], names),
            Kind::Install => Tools::program(&tools.install, &["-n"], names),
            Kind::Remove => Tools::program(&tools.remove, &["-n", "-R"], names),
        }
    }

    pub fn program(self, tools: &Tools, names: &[String]) -> Program {
        match self {
            Kind::Update => Tools::program(&tools.install, &["-y", "-u"], names),
            Kind::Install => Tools::program(&tools.install, &["-y"], names),
            Kind::Remove => Tools::program(&tools.remove, &["-y", "-R"], names),
        }
    }
}

/// The files of `plan` that come from a remote repository, as
/// `(url, file name in the cache)`. Anything that does not look exactly
/// like xbps' own naming is left out; xbps then downloads it itself.
pub fn download_files(plan: &[Planned]) -> Vec<(String, String)> {
    plan.iter()
        .filter(|p| {
            matches!(
                p.action.as_str(),
                "install" | "update" | "reinstall" | "downgrade"
            )
        })
        .filter(|p| names::valid_name(&p.name) && plain(&p.version, b"._+~"))
        .filter(|p| !p.arch.is_empty() && plain(&p.arch, b"_-"))
        .filter(|p| remote(&p.repository))
        .map(|p| {
            let file = format!("{}-{}.{}.xbps", p.name, p.version, p.arch);
            let url = format!("{}/{file}", p.repository.trim_end_matches('/'));
            (url, file)
        })
        .collect()
}

fn plain(text: &str, extra: &[u8]) -> bool {
    !text.is_empty()
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || extra.contains(&b))
}

fn remote(url: &str) -> bool {
    (url.starts_with("https://") || url.starts_with("http://"))
        && url.len() < 1024
        && url.bytes().all(|b| b.is_ascii_graphic())
        && !url.contains("/../")
}

/// The first xbps configuration file that sets its own cache directory:
/// the files fetched beforehand would not be found there.
pub fn own_cachedir(conf_dirs: &[PathBuf]) -> Option<PathBuf> {
    for dir in conf_dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.extension().is_some_and(|e| e == "conf")
                && std::fs::read_to_string(&path)
                    .is_ok_and(|text| text.lines().any(|l| l.trim_start().starts_with("cachedir")))
            {
                return Some(path);
            }
        }
    }
    None
}

/// The cache directory may take downloaded files: a real directory of
/// the service's user that nobody else can write to (created 0755 when
/// missing, as xbps does).
pub fn cache_dir(dir: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    if let Err(e) = std::fs::symlink_metadata(dir) {
        if e.kind() != std::io::ErrorKind::NotFound {
            return Err(e);
        }
        std::fs::DirBuilder::new()
            .mode(0o755)
            .recursive(true)
            .create(dir)?;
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
    Ok(())
}

/// Closes the lock file to everyone but root. xbps creates it readable for
/// all, and `flock` needs no more than that: any user could hold it and
/// keep updates from ever running. xbps keeps the rights of a file it finds.
pub fn close_lock(path: &Path) -> std::io::Result<()> {
    use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
    std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(false)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW)
        .open(path)?
        .set_permissions(std::fs::Permissions::from_mode(0o600))
}

/// True while another process holds xbps' lock. Opens the file read-only
/// and never creates it.
pub fn lock_held(path: &Path) -> bool {
    use std::os::fd::AsRawFd;
    let Ok(file) = std::fs::File::open(path) else {
        return false;
    };
    // SAFETY: flock on our own descriptor; released right away.
    let rc = unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) };
    if rc == 0 {
        unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_UN) };
        return false;
    }
    std::io::Error::last_os_error().raw_os_error() == Some(libc::EWOULDBLOCK)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse::parse_dry_run;

    #[test]
    fn files_to_download_follow_xbps_naming() {
        let plan = parse_dry_run(
            "cairo-1.18.6_1 update x86_64 https://repo-de.voidlinux.org/current 1544960 679646\n\
             sl-5.05_1 remove x86_64 https://repo-de.voidlinux.org/current 36429 9469\n\
             font-x-1_1 install noarch https://repo-de.voidlinux.org/current/ 1 1\n\
             local-1_1 install x86_64 /srv/local-repo 1 1\n\
             odd-1_1 install x86_64 https://a.example/x?y=1&z=<a> 1 1\n\
             bad-1_1 install x8/6 https://a.example 1 1\n",
        );
        assert_eq!(
            download_files(&plan),
            [
                (
                    "https://repo-de.voidlinux.org/current/cairo-1.18.6_1.x86_64.xbps".into(),
                    "cairo-1.18.6_1.x86_64.xbps".into()
                ),
                (
                    "https://repo-de.voidlinux.org/current/font-x-1_1.noarch.xbps".into(),
                    "font-x-1_1.noarch.xbps".into()
                ),
                (
                    "https://a.example/x?y=1&z=<a>/odd-1_1.x86_64.xbps".into(),
                    "odd-1_1.x86_64.xbps".into()
                ),
            ]
        );
    }

    #[test]
    fn an_own_cache_directory_is_noticed() {
        let dir = std::env::temp_dir().join(format!("niwoe-xbpsconf-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("00-repo.conf"), "repository=https://x\n").unwrap();
        assert_eq!(own_cachedir(std::slice::from_ref(&dir)), None);
        std::fs::write(dir.join("10-cache.conf"), "  cachedir=/srv/cache\n").unwrap();
        assert_eq!(
            own_cachedir(&[dir.join("missing"), dir.clone()]),
            Some(dir.join("10-cache.conf"))
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_lock_is_closed_to_others() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("niwoe-lock-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mode = |p: &Path| std::fs::metadata(p).unwrap().permissions().mode() & 0o777;
        let lock = dir.join("lock");
        close_lock(&lock).unwrap();
        assert_eq!(mode(&lock), 0o600);
        std::fs::set_permissions(&lock, std::fs::Permissions::from_mode(0o644)).unwrap();
        close_lock(&lock).unwrap();
        assert_eq!(mode(&lock), 0o600);
        std::os::unix::fs::symlink(&lock, dir.join("link")).unwrap();
        assert!(close_lock(&dir.join("link")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn the_cache_must_be_our_own() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("niwoe-cache-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        cache_dir(&dir.join("xbps")).unwrap();
        std::fs::set_permissions(dir.join("xbps"), std::fs::Permissions::from_mode(0o777)).unwrap();
        assert!(cache_dir(&dir.join("xbps")).is_err());
        std::os::unix::fs::symlink(dir.join("xbps"), dir.join("link")).unwrap();
        assert!(cache_dir(&dir.join("link")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
