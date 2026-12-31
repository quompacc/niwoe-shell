//! Whether a restart finishes an update. Arch has no switch for this, so
//! two sources are read, both cheap and read-only:
//!
//! - the running kernel is older than the newest installed one (a module
//!   directory in `/usr/lib/modules` with its `/boot/vmlinuz-<version>`);
//! - the marker `/run/niwoe/restart-required`, which a later NIWOE updater
//!   sets. `/run` is a tmpfs, so the marker goes away with the restart. Its
//!   optional content is one short line with the reason.
//!
//! Without either, a new login may do: the session still runs programs whose
//! files an update replaced.
//!
//! Read when the shell starts, when the status menu opens and after packages
//! changed, on a worker; never polled.

use std::cmp::Ordering;
use std::io::Read;
use std::path::Path;

const MODULES: &str = "/usr/lib/modules";
const BOOT: &str = "/boot";
const RUNNING: &str = "/proc/sys/kernel/osrelease";
const MARKER: &str = "/run/niwoe/restart-required";
/// The marker's reason is read at most this far and shown as one line.
const MARKER_BYTES: u64 = 256;
const REASON_CHARS: usize = 120;

/// A restart or a new login is waiting; `reason` is the marker's line, if it
/// gave one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct RestartNeed {
    pub reason: Option<String>,
    /// Logging out and in is enough.
    pub relogin: bool,
}

impl RestartNeed {
    /// The session action that finishes the update.
    pub(crate) fn action(&self) -> &'static str {
        if self.relogin {
            "power-logout"
        } else {
            "power-restart"
        }
    }
}

/// Reads the system's paths.
pub(crate) fn detect() -> Option<RestartNeed> {
    let running = std::fs::read_to_string(RUNNING).ok();
    detect_in(
        Path::new(MODULES),
        Path::new(BOOT),
        running.as_deref().map(str::trim),
        Path::new(MARKER),
    )
    .or_else(|| {
        old_session(Path::new("/proc"), std::process::id()).then_some(RestartNeed {
            reason: None,
            relogin: true,
        })
    })
}

/// Whether the shell or what started it (its watchdog, the compositor) runs
/// from a file that is gone: the kernel then adds "(deleted)" to its name.
fn old_session(proc: &Path, shell: u32) -> bool {
    let mut pid = shell;
    // The chain is short; the bound only guards against nonsense.
    for _ in 0..8 {
        let at = proc.join(pid.to_string());
        let Ok(program) = std::fs::read_link(at.join("exe")) else {
            return false;
        };
        let program = program.to_string_lossy();
        let name = program.rsplit('/').next().unwrap_or_default();
        if !name.starts_with("niwoe-") {
            return false;
        }
        if name.ends_with(" (deleted)") {
            return true;
        }
        let status = std::fs::read_to_string(at.join("status")).unwrap_or_default();
        let parent = status.lines().find_map(|line| line.strip_prefix("PPid:"));
        let Some(parent) = parent.and_then(|text| text.trim().parse().ok()) else {
            return false;
        };
        pid = parent;
    }
    false
}

fn detect_in(
    modules: &Path,
    boot: &Path,
    running: Option<&str>,
    marker: &Path,
) -> Option<RestartNeed> {
    if let Some(reason) = read_marker(marker) {
        return Some(RestartNeed {
            reason,
            relogin: false,
        });
    }
    let running = running.filter(|r| !r.is_empty())?;
    let newest = newest_kernel(modules, boot)?;
    (compare_versions(&newest, running) == Ordering::Greater).then_some(RestartNeed {
        reason: None,
        relogin: false,
    })
}

/// `None` without a marker; `Some(None)` for a marker without a reason.
fn read_marker(path: &Path) -> Option<Option<String>> {
    let file = std::fs::File::open(path).ok()?;
    let mut bytes = Vec::new();
    if file.take(MARKER_BYTES).read_to_end(&mut bytes).is_err() {
        return Some(None);
    }
    let text = String::from_utf8_lossy(&bytes);
    let line: String = text
        .lines()
        .next()
        .unwrap_or_default()
        .chars()
        .filter(|c| !c.is_control())
        .take(REASON_CHARS)
        .collect();
    let line = line.trim();
    Some((!line.is_empty()).then(|| line.to_string()))
}

/// The newest kernel that is fully installed: modules and image.
fn newest_kernel(modules: &Path, boot: &Path) -> Option<String> {
    std::fs::read_dir(modules)
        .ok()?
        .filter_map(Result::ok)
        .filter_map(|entry| entry.file_name().into_string().ok())
        .filter(|version| boot.join(format!("vmlinuz-{version}")).is_file())
        .max_by(|a, b| compare_versions(a, b))
}

/// Compares kernel versions like `6.12.10_1` part by part: runs of digits
/// as numbers, everything else as text, so `6.12.10` is newer than `6.9.2`.
pub(crate) fn compare_versions(a: &str, b: &str) -> Ordering {
    let (mut a, mut b) = (parts(a), parts(b));
    loop {
        match (a.next(), b.next()) {
            (None, None) => return Ordering::Equal,
            (None, Some(_)) => return Ordering::Less,
            (Some(_), None) => return Ordering::Greater,
            (Some(x), Some(y)) => {
                let order = match (x.parse::<u64>(), y.parse::<u64>()) {
                    (Ok(x), Ok(y)) => x.cmp(&y),
                    _ => x.cmp(y),
                };
                if order != Ordering::Equal {
                    return order;
                }
            }
        }
    }
}

/// Runs of digits and runs of letters; separators (`.`, `_`, `-`) only split.
fn parts(version: &str) -> impl Iterator<Item = &str> {
    let mut rest = version;
    std::iter::from_fn(move || {
        rest = rest.trim_start_matches(|c: char| !c.is_ascii_alphanumeric());
        let first = rest.chars().next()?;
        let digit = first.is_ascii_digit();
        let end = rest
            .find(|c: char| !c.is_ascii_alphanumeric() || c.is_ascii_digit() != digit)
            .unwrap_or(rest.len());
        let (part, tail) = rest.split_at(end);
        rest = tail;
        Some(part)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Root(std::path::PathBuf);

    impl Root {
        fn new(tag: &str) -> Self {
            let root =
                std::env::temp_dir().join(format!("niwoe-restart-{tag}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&root);
            std::fs::create_dir_all(root.join("modules")).unwrap();
            std::fs::create_dir_all(root.join("boot")).unwrap();
            Self(root)
        }

        fn kernel(&self, version: &str, image: bool) {
            std::fs::create_dir_all(self.0.join("modules").join(version)).unwrap();
            if image {
                std::fs::write(self.0.join("boot").join(format!("vmlinuz-{version}")), b"")
                    .unwrap();
            }
        }

        fn detect(&self, running: Option<&str>) -> Option<RestartNeed> {
            detect_in(
                &self.0.join("modules"),
                &self.0.join("boot"),
                running,
                &self.0.join("restart-required"),
            )
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn a_replaced_shell_or_compositor_asks_for_a_new_login() {
        let root = Root::new("session");
        let process = |pid: u32, parent: u32, program: &str| {
            let at = root.0.join(pid.to_string());
            let _ = std::fs::remove_dir_all(&at);
            std::fs::create_dir_all(&at).unwrap();
            std::os::unix::fs::symlink(program, at.join("exe")).unwrap();
            std::fs::write(at.join("status"), format!("Name:\tx\nPPid:\t{parent}\n")).unwrap();
        };
        process(1, 0, "/usr/lib/systemd/systemd (deleted)");
        process(20, 1, "/usr/bin/bash (deleted)");
        process(30, 20, "/usr/bin/niwoe-compositor");
        process(40, 30, "/usr/bin/niwoe-shell");
        process(50, 40, "/usr/bin/niwoe-shell");
        // Of what does not belong to the session nothing is said.
        assert!(!old_session(&root.0, 50));
        process(30, 20, "/usr/bin/niwoe-compositor (deleted)");
        assert!(old_session(&root.0, 50));
        process(30, 20, "/usr/bin/niwoe-compositor");
        process(50, 40, "/usr/bin/niwoe-shell (deleted)");
        assert!(old_session(&root.0, 50));
        assert!(!old_session(&root.0, 99));
    }

    #[test]
    fn versions_compare_by_number_not_by_text() {
        assert_eq!(compare_versions("6.12.10_1", "6.9.2_1"), Ordering::Greater);
        assert_eq!(compare_versions("6.12.10_1", "6.12.10_2"), Ordering::Less);
        assert_eq!(compare_versions("6.12.10_1", "6.12.10_1"), Ordering::Equal);
        assert_eq!(compare_versions("6.12.10", "6.12.10_1"), Ordering::Less);
        assert_eq!(compare_versions("10.0.0", "9.99.99"), Ordering::Greater);
        assert_eq!(compare_versions("6.13.0rc1", "6.13.0rc2"), Ordering::Less);
    }

    #[test]
    fn a_newer_installed_kernel_waits_for_the_restart() {
        let root = Root::new("newer");
        root.kernel("6.9.2_1", true);
        root.kernel("6.12.10_1", true);
        assert_eq!(
            root.detect(Some("6.9.2_1")),
            Some(RestartNeed {
                reason: None,
                relogin: false
            })
        );
        assert_eq!(root.detect(Some("6.12.10_1")), None);
        // Unknown running kernel: no claim.
        assert_eq!(root.detect(None), None);
    }

    #[test]
    fn a_kernel_without_its_image_does_not_count() {
        let root = Root::new("image");
        root.kernel("6.9.2_1", true);
        root.kernel("6.12.10_1", false);
        assert_eq!(root.detect(Some("6.9.2_1")), None);
    }

    #[test]
    fn missing_directories_mean_no_restart() {
        let root = std::env::temp_dir().join(format!("niwoe-restart-none-{}", std::process::id()));
        assert_eq!(
            detect_in(
                &root.join("modules"),
                &root.join("boot"),
                Some("6.12.10_1"),
                &root.join("marker")
            ),
            None
        );
    }

    #[test]
    fn the_marker_wins_and_its_reason_is_one_bounded_line() {
        let root = Root::new("marker");
        root.kernel("6.12.10_1", true);
        let marker = root.0.join("restart-required");
        std::fs::write(&marker, b"").unwrap();
        assert_eq!(
            root.detect(Some("6.12.10_1")),
            Some(RestartNeed {
                reason: None,
                relogin: false
            })
        );
        std::fs::write(&marker, b"  glibc 2.41 \t\nsecond line\n").unwrap();
        assert_eq!(
            root.detect(Some("6.12.10_1")),
            Some(RestartNeed {
                relogin: false,
                reason: Some("glibc 2.41".into())
            })
        );
        std::fs::write(&marker, "x".repeat(4096)).unwrap();
        let reason = root.detect(None).unwrap().reason.unwrap();
        assert_eq!(reason.chars().count(), REASON_CHARS);
    }
}
