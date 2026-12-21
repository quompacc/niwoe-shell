//! Reading xbps output. Everything runs with `LANG=C`, so the texts are the
//! English ones from the xbps sources (0.60). Tests use recorded output.

/// `name-version_revision` → (`name`, `version_revision`).
pub fn split_pkgver(pkgver: &str) -> Option<(&str, &str)> {
    let (name, version) = pkgver.rsplit_once('-')?;
    let (_, revision) = version.rsplit_once('_')?;
    (!name.is_empty()
        && !version.is_empty()
        && !revision.is_empty()
        && revision.bytes().all(|b| b.is_ascii_digit()))
    .then_some((name, version))
}

/// One line of `xbps-install -n` / `xbps-remove -n`:
/// `pkgver action arch repository installed_size download_size`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub name: String,
    pub version: String,
    pub action: String,
    pub arch: String,
    /// Where xbps takes it from (a URL or a local directory).
    pub repository: String,
    pub download_size: u64,
}

pub fn parse_dry_run(stdout: &str) -> Vec<Planned> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pkgver = fields.next()?;
            let action = fields.next()?;
            if !matches!(
                action,
                "install" | "update" | "remove" | "configure" | "reinstall" | "downgrade" | "hold"
            ) {
                return None;
            }
            let (name, version) = split_pkgver(pkgver)?;
            let arch = fields.next().unwrap_or_default();
            let repository = fields.next().unwrap_or_default();
            let download_size = fields.nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            Some(Planned {
                name: name.to_string(),
                version: version.to_string(),
                action: action.to_string(),
                arch: arch.to_string(),
                repository: repository.to_string(),
                download_size,
            })
        })
        .collect()
}

/// `xbps-query -l`: `ii pkgver description`. Returns (state, name, version).
pub fn parse_installed(stdout: &str) -> Vec<(String, String, String)> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let state = fields.next()?;
            let (name, version) = split_pkgver(fields.next()?)?;
            (state.len() == 2).then(|| (state.to_string(), name.to_string(), version.to_string()))
        })
        .collect()
}

/// Packages that are not fully installed (`uu` unpacked, `hr` half removed …).
pub fn unconfigured(installed: &[(String, String, String)]) -> Vec<String> {
    installed
        .iter()
        .filter(|(state, _, _)| state != "ii")
        .map(|(_, name, _)| name.clone())
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ErrorKind {
    /// Ranked: when xbps reports several, the first in this order explains
    /// the failure best.
    XbpsOutdated,
    UntrustedKey,
    Signature,
    DiskFull,
    Network,
    Configure,
    NotFound,
    Unresolved,
    Conflict,
    Failed,
}

impl ErrorKind {
    /// The code sent over D-Bus; the shell turns it into German text.
    pub fn code(self) -> &'static str {
        match self {
            ErrorKind::XbpsOutdated => "xbps-outdated",
            ErrorKind::UntrustedKey => "untrusted-key",
            ErrorKind::Signature => "signature",
            ErrorKind::DiskFull => "disk-full",
            ErrorKind::Network => "network",
            ErrorKind::Configure => "configure-failed",
            ErrorKind::NotFound => "not-found",
            ErrorKind::Unresolved => "unresolved",
            ErrorKind::Conflict => "conflict",
            ErrorKind::Failed => "transaction-failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line<'a> {
    /// `[*] Updating repository …`
    Syncing,
    Downloading,
    Verifying,
    Collecting,
    /// From here on xbps changes the system.
    Unpacking,
    Configuring,
    PkgdbUpgrade,
    /// `file.xbps: [664KB 45%] …` (one line a second without a terminal).
    DownloadProgress {
        file: &'a str,
        percent: u8,
    },
    /// `pkgver: unpacking ...`, `oldpkgver: updating to ver ...`,
    /// `pkgver: removing ...`, `Removing `pkgver' ...` – touches the system.
    Changing(&'a str),
    Configure(&'a str),
    /// `pkgver: updated successfully.` and friends.
    Done(&'a str),
    LockWait,
    Error(ErrorKind),
    Other,
}

pub fn classify(line: &str) -> Line<'_> {
    let line = line.trim();
    if let Some(rest) = line.strip_prefix("[*] ") {
        return match rest {
            "Downloading packages" => Line::Downloading,
            "Verifying package integrity" => Line::Verifying,
            "Collecting package files" => Line::Collecting,
            "Unpacking packages" => Line::Unpacking,
            "Configuring unpacked packages" => Line::Configuring,
            _ if rest.starts_with("pkgdb upgrade") => Line::PkgdbUpgrade,
            _ if rest.starts_with("Updating repository") => Line::Syncing,
            _ => Line::Other,
        };
    }
    if line.contains("package database locked, waiting") {
        return Line::LockWait;
    }
    if let Some(kind) = error_kind(line) {
        return Line::Error(kind);
    }
    if let Some(pkgver) = line.strip_suffix(": unpacking ...") {
        return Line::Changing(pkgver);
    }
    if let Some(pkgver) = line.strip_suffix(": removing ...") {
        return Line::Changing(pkgver);
    }
    if let Some((pkgver, _)) = line.split_once(": updating to ") {
        return Line::Changing(pkgver);
    }
    if let Some(pkgver) = line
        .strip_prefix("Removing `")
        .and_then(|r| r.strip_suffix("' ..."))
    {
        return Line::Changing(pkgver);
    }
    if let Some(pkgver) = line.strip_suffix(": configuring ...") {
        return Line::Configure(pkgver);
    }
    for suffix in [
        ": updated successfully.",
        ": installed successfully.",
        ": removed successfully.",
    ] {
        if let Some(pkgver) = line.strip_suffix(suffix) {
            return Line::Done(pkgver);
        }
    }
    if let Some(pkgver) = line
        .strip_prefix("Removed `")
        .and_then(|r| r.strip_suffix("' successfully."))
    {
        return Line::Done(pkgver);
    }
    if let Some(progress) = download_progress(line) {
        return progress;
    }
    Line::Other
}

fn download_progress(line: &str) -> Option<Line<'_>> {
    let (file, rest) = line.split_once(": [")?;
    if !file.ends_with(".xbps") && !file.ends_with(".sig2") {
        return None;
    }
    let (inside, _) = rest.split_once(']')?;
    let percent = inside.rsplit(' ').next()?.strip_suffix('%')?.parse().ok()?;
    Some(Line::DownloadProgress {
        file,
        percent: u8::min(percent, 100),
    })
}

fn error_kind(line: &str) -> Option<ErrorKind> {
    let lower = line.to_ascii_lowercase();
    let is_error =
        lower.starts_with("error:") || lower.contains("failed") || lower.contains("aborted");
    if lower.contains("the 'xbps' package must be updated") {
        return Some(ErrorKind::XbpsOutdated);
    }
    if lower.contains("failed to import pubkey") {
        return Some(ErrorKind::UntrustedKey);
    }
    if lower.contains("is not currently installed") {
        return Some(ErrorKind::NotFound);
    }
    if !is_error
        && !lower.contains("signature is not valid")
        && !lower.contains("not found in repository pool")
    {
        return None;
    }
    Some(if lower.contains("signature") {
        ErrorKind::Signature
    } else if lower.contains("insufficient disk space") || lower.contains("no space left") {
        ErrorKind::DiskFull
    } else if lower.contains("[reposync]")
        || lower.contains("failed to download")
        || lower.contains("failed to fetch")
    {
        ErrorKind::Network
    } else if lower.contains("[configure]") {
        ErrorKind::Configure
    } else if lower.contains("not found in repository pool") {
        ErrorKind::NotFound
    } else if lower.contains("unresolved") {
        ErrorKind::Unresolved
    } else if lower.contains("conflicting") || lower.contains("conflicts") {
        ErrorKind::Conflict
    } else {
        ErrorKind::Failed
    })
}

/// What an updated package asks of the user afterwards.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Effect {
    #[default]
    None,
    /// The session runs it: log out and in again.
    Relogin,
    /// Kernel or a base library every process uses: restart.
    Restart,
}

impl Effect {
    pub fn code(self) -> &'static str {
        match self {
            Effect::None => "",
            Effect::Relogin => "relogin",
            Effect::Restart => "restart",
        }
    }
}

pub fn is_kernel(name: &str) -> bool {
    match name.strip_prefix("linux") {
        Some("" | "-lts" | "-mainline" | "-rt") => true,
        Some(rest) => !rest.is_empty() && rest.bytes().all(|b| b.is_ascii_digit() || b == b'.'),
        None => false,
    }
}

/// NIWOE packages that do not run in the session: the package service
/// (started on demand, gone when idle), login and boot, data and tools.
/// Updating them needs no new login.
fn outside_the_session(name: &str) -> bool {
    matches!(
        name,
        "niwoe-pkgd"
            | "niwoe-greeter"
            | "niwoe-greetd"
            | "niwoe-greeter-session"
            | "niwoe-boot"
            | "niwoe-splash"
            | "niwoe-repo-key"
            | "niwoe-ctl"
            | "niwoe-catalog"
            | "niwoe-screenshot"
    )
}

pub fn effect_of(name: &str) -> Effect {
    if is_kernel(name)
        || matches!(
            name,
            "glibc" | "dbus" | "dbus-libs" | "elogind" | "eudev" | "runit" | "runit-void"
        )
    {
        Effect::Restart
    } else if matches!(
        name,
        "niri" | "mesa" | "mesa-dri" | "pipewire" | "wireplumber" | "xwayland-satellite"
    ) || (name.starts_with("niwoe") && !outside_the_session(name))
        || name.starts_with("xdg-desktop-portal")
    {
        Effect::Relogin
    } else {
        Effect::None
    }
}

/// The marker's one line for the status menu.
pub fn restart_reason(names: &[String]) -> Option<&'static str> {
    if names.iter().any(|n| is_kernel(n)) {
        Some("Neuer Kernel installiert")
    } else if names.iter().any(|n| effect_of(n) == Effect::Restart) {
        Some("Systembibliotheken aktualisiert")
    } else {
        None
    }
}

#[cfg(test)]
#[path = "parse_tests.rs"]
mod tests;
