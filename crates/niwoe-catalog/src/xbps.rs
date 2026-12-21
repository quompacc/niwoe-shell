//! Readers for the output of xbps's query tools, run without root:
//!
//! - `xbps-query -Rs ""`: every package of the repositories, `[*]` when
//!   installed, with its newest version and English short description;
//! - `xbps-query -l`: the installed packages and their versions;
//! - `xbps-query -o '/usr/share/applications/*.desktop'`: which package
//!   owns which desktop entry;
//! - `xbps-query -L`: the repositories and whether they are signed;
//! - `xbps-query [-R] --show <pkg>`: `key: value` properties;
//! - `xbps-install -n <pkg>`: what an installation would bring along.
//!
//! Every reader takes the text and ignores lines it does not understand.

/// `name-version_revision` split into name and `version_revision`.
pub fn split_pkgver(pkgver: &str) -> Option<(&str, &str)> {
    let (name, version) = pkgver.rsplit_once('-')?;
    let (_, revision) = version.rsplit_once('_')?;
    (!name.is_empty()
        && !version.is_empty()
        && !revision.is_empty()
        && revision.bytes().all(|b| b.is_ascii_digit()))
    .then_some((name, version))
}

/// A name the package service accepts: ASCII letters and digits plus
/// `+ - . _`, starting with a letter or digit, no exact version. The same
/// rule as `niwoe-pkgd`'s, so the store never sends what it refuses.
pub fn valid_package_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 96
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'+' | b'-' | b'.' | b'_'))
        && !name.contains("..")
        && split_pkgver(name).is_none()
}

/// One package of `xbps-query -Rs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Available<'a> {
    pub installed: bool,
    pub name: &'a str,
    pub version: &'a str,
    pub summary: &'a str,
}

/// `[*] firefox-162.0.1_1  Mozilla Firefox web browser`.
pub fn parse_search(stdout: &str) -> impl Iterator<Item = Available<'_>> {
    stdout.lines().filter_map(|line| {
        let rest = line.strip_prefix('[')?;
        let (mark, rest) = rest.split_once(']')?;
        let rest = rest.trim_start();
        let (pkgver, summary) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let (name, version) = split_pkgver(pkgver)?;
        Some(Available {
            installed: mark == "*",
            name,
            version,
            summary: summary.trim(),
        })
    })
}

/// `ii FeatherPad-1.6.4_1   Lightweight …` → (name, version, summary).
/// Only packages in state `ii` (installed and configured) or `uu`/`hr`
/// (unpacked, half-removed) count as present.
pub fn parse_installed(stdout: &str) -> impl Iterator<Item = (&str, &str, &str)> {
    stdout.lines().filter_map(|line| {
        let rest = line.trim_start();
        let (state, rest) = rest.split_once(char::is_whitespace)?;
        if !matches!(state, "ii" | "uu" | "hr") {
            return None;
        }
        let rest = rest.trim_start();
        let (pkgver, summary) = rest.split_once(char::is_whitespace).unwrap_or((rest, ""));
        let (name, version) = split_pkgver(pkgver)?;
        Some((name, version, summary.trim()))
    })
}

/// `firefox-162.0.1_1: /usr/share/applications/firefox.desktop (regular file)`
/// → (package name, desktop id `firefox.desktop`).
pub fn parse_owners(stdout: &str) -> impl Iterator<Item = (&str, &str)> {
    stdout.lines().filter_map(|line| {
        let (pkgver, rest) = line.split_once(": ")?;
        let (name, _) = split_pkgver(pkgver)?;
        let path = rest.split_whitespace().next()?;
        let id = path.rsplit('/').next()?;
        id.ends_with(".desktop").then_some((name, id))
    })
}

/// ` 14846 https://repo-de.voidlinux.org/current (RSA signed)` →
/// (repository, signed).
pub fn parse_repositories(stdout: &str) -> impl Iterator<Item = (&str, bool)> {
    stdout.lines().filter_map(|line| {
        let mut fields = line.split_whitespace();
        let count = fields.next()?;
        if !count.bytes().all(|b| b.is_ascii_digit()) && count != "-1" {
            return None;
        }
        let url = fields.next()?;
        Some((url, line.contains("(RSA signed)")))
    })
}

/// The scalar properties of `xbps-query --show`: `key: value` lines.
/// Lists (indented lines below a bare `key:`) are skipped.
pub fn show_value<'a>(stdout: &'a str, key: &str) -> Option<&'a str> {
    stdout.lines().find_map(|line| {
        let (k, v) = line.split_once(':')?;
        (!line.starts_with(char::is_whitespace) && k == key)
            .then(|| v.trim())
            .filter(|v| !v.is_empty())
    })
}

/// xbps writes sizes as `1293KB`, `264KB`, `3MB`, `950B`; in bytes.
pub fn parse_size(text: &str) -> Option<u64> {
    let text = text.trim();
    let digits_end = text
        .find(|c: char| !c.is_ascii_digit() && c != '.')
        .unwrap_or(text.len());
    let (number, unit) = text.split_at(digits_end);
    let value: f64 = number.parse().ok()?;
    let scale = match unit.trim() {
        "B" | "" => 1.0,
        "KB" => 1024.0,
        "MB" => 1024.0 * 1024.0,
        "GB" => 1024.0 * 1024.0 * 1024.0,
        _ => return None,
    };
    Some((value * scale).round() as u64)
}

/// What `xbps-install -n <pkg>` plans, summed up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Plan {
    /// Packages installed besides the one asked for.
    pub extra: usize,
    /// Bytes to download in all.
    pub download: u64,
    /// Bytes the installation takes on disk in all.
    pub installed_size: u64,
}

/// Lines `pkgver action arch repository installed_size download_size`.
pub fn parse_plan(stdout: &str, package: &str) -> Plan {
    let mut plan = Plan::default();
    for line in stdout.lines() {
        let fields: Vec<&str> = line.split_whitespace().collect();
        let [pkgver, action, _arch, _repo, installed, download] = fields[..] else {
            continue;
        };
        if !matches!(action, "install" | "update") {
            continue;
        }
        let Some((name, _)) = split_pkgver(pkgver) else {
            continue;
        };
        if name != package {
            plan.extra += 1;
        }
        plan.installed_size += installed.parse::<u64>().unwrap_or(0);
        plan.download += download.parse::<u64>().unwrap_or(0);
    }
    plan
}

#[cfg(test)]
#[path = "xbps_tests.rs"]
mod tests;
