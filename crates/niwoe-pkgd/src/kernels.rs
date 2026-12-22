//! Which old kernels may go. Void never removes one by itself; each takes
//! about 235 MB of `/boot`, and an encrypted NIWOE has 2 GiB there.
//!
//! `vkpurge list` names the candidates: neither the running kernel nor one
//! a package owns (the newest of each installed series). Of these stay
//! - the newest, as a second way to start,
//! - with `/boot` on a file system of its own: the one each snapshot
//!   starts with. The snapshot holds its modules, but not the kernel.
//!
//! Without an own `/boot` a snapshot carries its kernels itself.

use std::path::Path;

/// `6.18.70_1`: also what vkpurge, a shell script, may take as argument.
fn is_version(text: &str) -> bool {
    text.len() < 64
        && text.starts_with(|c: char| c.is_ascii_digit())
        && text
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b'+'))
}

/// Numbers compare as numbers: 6.18.9 comes before 6.18.10.
fn order(version: &str) -> Vec<u64> {
    version
        .split(|c: char| !c.is_ascii_digit())
        .filter(|part| !part.is_empty())
        .map(|part| part.parse().unwrap_or(u64::MAX))
        .collect()
}

/// The versions to remove, oldest first, from vkpurge's `listed` output.
pub fn to_remove(listed: &str, needed: &[String]) -> Vec<String> {
    let mut old: Vec<&str> = listed
        .lines()
        .map(str::trim)
        .filter(|v| is_version(v))
        .collect();
    old.sort_by_key(|v| order(v));
    old.pop();
    old.into_iter()
        .filter(|v| !needed.iter().any(|n| n == v))
        .map(String::from)
        .collect()
}

/// The kernel each snapshot in `dir` starts with: its newest one. Older
/// ones lie there too, as a snapshot holds all that were installed; to
/// keep those as well would mean that none ever goes.
pub fn of_snapshots(dir: &Path) -> std::io::Result<Vec<String>> {
    let mut needed = Vec::new();
    for snapshot in std::fs::read_dir(dir)? {
        let modules = snapshot?.path().join("usr/lib/modules");
        let entries = match std::fs::read_dir(&modules) {
            Ok(entries) => entries,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => return Err(e),
        };
        let mut newest: Option<String> = None;
        for entry in entries {
            let Ok(name) = entry?.file_name().into_string() else {
                continue;
            };
            if is_version(&name) && newest.as_ref().is_none_or(|n| order(n) < order(&name)) {
                newest = Some(name);
            }
        }
        needed.extend(newest);
    }
    Ok(needed)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_newest_old_kernel_and_those_of_snapshots_stay() {
        let listed = "6.18.9_1\n6.18.10_1\n6.18.68_1\n6.12.99_1\n";
        assert_eq!(
            to_remove(listed, &[]),
            ["6.12.99_1", "6.18.9_1", "6.18.10_1"]
        );
        assert_eq!(
            to_remove(listed, &["6.18.10_1".into()]),
            ["6.12.99_1", "6.18.9_1"]
        );
        assert!(to_remove("6.18.68_1\n", &[]).is_empty());
        assert!(to_remove("", &[]).is_empty());
    }

    #[test]
    fn only_versions_reach_vkpurge() {
        let listed = "all\n*\n6.18.*\n6.1 8\n-x\n6.18.1_1\n6.18.2_1\n";
        assert_eq!(to_remove(listed, &[]), ["6.18.1_1"]);
    }

    #[test]
    fn a_snapshot_needs_its_newest_kernel_only() {
        let dir = std::env::temp_dir().join(format!("niwoe-kernels-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        for path in [
            "a/usr/lib/modules/6.18.9_1",
            "a/usr/lib/modules/6.18.10_1",
            "b/usr/lib/modules/6.18.9_1",
            "c/etc",
        ] {
            std::fs::create_dir_all(dir.join(path)).unwrap();
        }
        let mut needed = of_snapshots(&dir).unwrap();
        needed.sort();
        assert_eq!(needed, ["6.18.10_1", "6.18.9_1"]);
        assert!(of_snapshots(&dir.join("missing")).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
