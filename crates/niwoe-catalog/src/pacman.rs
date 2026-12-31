//! Readers for the output of pacman's query calls, run without root and
//! with `LC_ALL=C`; they only read `/var/lib/pacman`:
//!
//! - `pacman -Qs`: the installed packages, versions and descriptions;
//! - `pacman -Ss <regex>`: the same for packages of the repositories, as
//!   of the last time the package service fetched the index;
//! - `pacman -Qo <file>…`: which package owns which desktop entry;
//! - `pacman -Si|-Qi <pkg>…`: `Key : value` properties;
//! - `pacman -Sp --print-format '%n %s' <pkg>`: what an installation
//!   would bring along;
//! - `pacman-conf`: the repositories and whether they must be signed.
//!
//! Every reader takes the text and ignores lines it does not understand.

/// What the shell passes to `--print-format` for [`parse_plan`].
pub const PLAN_FORMAT: &str = "%n %s";

/// A name the package service accepts: ASCII letters and digits plus
/// `@ + - . _`, starting with a letter or digit, no package file. The same
/// rule as `niwoe-pkgd`'s, so the store never sends what it refuses.
pub fn valid_package_name(name: &str) -> bool {
    let bytes = name.as_bytes();
    !bytes.is_empty()
        && bytes.len() <= 96
        && bytes[0].is_ascii_alphanumeric()
        && bytes
            .iter()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'@' | b'+' | b'-' | b'.' | b'_'))
        && !name.contains("..")
        && !name.ends_with(".pkg.tar.zst")
}

/// One package of `pacman -Ss` or `pacman -Qs`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Listed<'a> {
    pub name: &'a str,
    pub version: &'a str,
    pub summary: &'a str,
}

/// `extra/gimp 3.2.8-2 (group) [installed]`, then its description on an
/// indented line. The groups and the mark are left out.
pub fn parse_list(stdout: &str) -> impl Iterator<Item = Listed<'_>> {
    let mut lines = stdout.lines().peekable();
    std::iter::from_fn(move || loop {
        let line = lines.next()?;
        if line.starts_with(char::is_whitespace) {
            continue;
        }
        let mut fields = line.split_whitespace();
        let Some((_, name)) = fields.next().and_then(|f| f.split_once('/')) else {
            continue;
        };
        let Some(version) = fields.next().filter(|_| valid_package_name(name)) else {
            continue;
        };
        let summary = lines
            .next_if(|next| next.starts_with(char::is_whitespace))
            .map_or("", str::trim);
        return Some(Listed {
            name,
            version,
            summary,
        });
    })
}

/// `/usr/share/applications/thunar.desktop is owned by thunar 4.20.11-1`
/// → (package name, desktop id `thunar.desktop`).
pub fn parse_owners(stdout: &str) -> impl Iterator<Item = (&str, &str)> {
    stdout.lines().filter_map(|line| {
        let (path, owner) = line.rsplit_once(" is owned by ")?;
        let name = owner.split_whitespace().next()?;
        let id = path.rsplit('/').next()?;
        id.ends_with(".desktop").then_some((name, id))
    })
}

/// Whether packages under these signature rules (`pacman-conf SigLevel`,
/// one word a line) need a signature by a trusted key. `Optional`, `Never`
/// and `TrustAll` let others through; no rules at all count as that.
pub fn must_be_signed(rules: &str) -> bool {
    let has = |word: &str| rules.lines().any(|l| l.trim() == word);
    has("PackageRequired") && has("PackageTrustedOnly")
}

/// The value of a `Key : value` line of `pacman -Si`, of the first package
/// if there are several; "None" is no value.
pub fn show_value<'a>(stdout: &'a str, key: &str) -> Option<&'a str> {
    stdout.lines().find_map(|line| {
        let (k, v) = line.split_once(" : ")?;
        (k.trim_end() == key)
            .then(|| v.trim())
            .filter(|v| !v.is_empty() && *v != "None")
    })
}

/// The names after `key` in the output of `-Qi`; "None" is none.
pub fn show_list(stdout: &str, key: &str) -> Vec<String> {
    let names = show_value(stdout, key).unwrap_or_default();
    let names = names.split_whitespace().filter(|name| *name != "None");
    names.map(str::to_owned).collect()
}

/// pacman writes sizes as `950.00 B`, `1434.87 KiB`, `9.65 MiB`; in bytes.
pub fn parse_size(text: &str) -> Option<u64> {
    let (number, unit) = text.trim().split_once(' ')?;
    let value: f64 = number.parse().ok()?;
    let power = ["B", "KiB", "MiB", "GiB", "TiB"]
        .iter()
        .position(|u| *u == unit.trim())?;
    Some((value * 1024_f64.powi(power as i32)).round() as u64)
}

/// The installed sizes of all packages in the output of `pacman -Si`.
pub fn sum_installed_sizes(stdout: &str) -> u64 {
    stdout
        .lines()
        .filter_map(|line| line.split_once(" : "))
        .filter(|(key, _)| key.trim_end() == "Installed Size")
        .filter_map(|(_, value)| parse_size(value))
        .sum()
}

/// What installing a program brings, summed up.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Plan {
    /// Packages installed besides the one asked for.
    pub extra: usize,
    /// Bytes to download in all.
    pub download: u64,
    /// Bytes the installation takes on disk in all.
    pub installed_size: u64,
}

/// Lines in [`PLAN_FORMAT`] → (package, bytes to download).
pub fn parse_plan(stdout: &str) -> Vec<(&str, u64)> {
    stdout
        .lines()
        .filter_map(|line| {
            let (name, size) = line.split_once(' ')?;
            valid_package_name(name).then_some((name, size.trim().parse().ok()?))
        })
        .collect()
}

#[cfg(test)]
#[path = "pacman_tests.rs"]
mod tests;
