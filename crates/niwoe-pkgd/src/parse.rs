//! Reading pacman's output. Everything runs with `LANG=C`, so the texts are
//! the English ones of pacman 7. Tests use recorded output.

/// One package of a plan, `pacman -S/-R --print-format "%n|%v|%r|%s"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Planned {
    pub name: String,
    pub version: String,
    /// Size of the package file; for a removal the installed size.
    pub size: u64,
}

pub fn parse_plan(stdout: &str) -> Vec<Planned> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut fields = line.split('|');
            let (name, version) = (fields.next()?, fields.next()?);
            let (_repository, size) = (fields.next()?, fields.next()?);
            (fields.next().is_none() && crate::names::valid_name(name) && !version.is_empty()).then(
                || Planned {
                    name: name.to_string(),
                    version: version.to_string(),
                    size: size.parse().unwrap_or(0),
                },
            )
        })
        .collect()
}

/// `pacman -Q`: `name version`.
pub fn parse_installed(stdout: &str) -> Vec<(String, String)> {
    stdout
        .lines()
        .filter_map(|line| {
            let (name, version) = line.split_once(' ')?;
            Some((name.to_string(), version.trim().to_string()))
        })
        .collect()
}

/// `pacman -Qu`: `name old -> new`. Those the administrator keeps back
/// (`IgnorePkg`) are marked and do not count.
pub fn parse_outdated(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter(|line| line.contains(" -> ") && !line.ends_with("[ignored]"))
        .filter_map(|line| line.split(' ').next())
        .map(String::from)
        .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ErrorKind {
    /// Ranked: when pacman reports several, the first in this order explains
    /// the failure best.
    UntrustedKey,
    Signature,
    DiskFull,
    /// The server no longer has this version of a package.
    Gone,
    Network,
    NotFound,
    Conflict,
    Unresolved,
    /// A package's script or a hook failed; pacman goes on.
    Script,
    Failed,
}

impl ErrorKind {
    /// The code sent over D-Bus; the shell turns it into German text.
    pub fn code(self) -> &'static str {
        match self {
            ErrorKind::UntrustedKey => "untrusted-key",
            ErrorKind::Signature => "signature",
            ErrorKind::DiskFull => "disk-full",
            ErrorKind::Gone | ErrorKind::Network => "network",
            ErrorKind::NotFound => "not-found",
            ErrorKind::Conflict => "conflict",
            ErrorKind::Unresolved => "unresolved",
            ErrorKind::Script => "configure-failed",
            ErrorKind::Failed => "transaction-failed",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Line<'a> {
    /// ` sl-5.05-6-x86_64 downloading...` (the package's name)
    Download(&'a str),
    /// The files are there and are checked.
    Verifying,
    /// `:: Processing package changes...`: from here on the system changes.
    Processing,
    /// `installing sl...`, `upgrading sl...`, `removing sl...`
    Changing(&'a str),
    /// `:: Running post-transaction hooks...`
    Hooks,
    /// `(2/7) Reloading system bus configuration...`
    Hook {
        number: u32,
        of: u32,
    },
    Locked,
    Error(ErrorKind),
    Other,
}

pub fn classify(line: &str) -> Line<'_> {
    let line = line.trim_end();
    if line.contains("unable to lock database") {
        return Line::Locked;
    }
    if let Some(kind) = error_kind(line) {
        return Line::Error(kind);
    }
    match line {
        "checking keyring..." => return Line::Verifying,
        ":: Processing package changes..." => return Line::Processing,
        ":: Running post-transaction hooks..." => return Line::Hooks,
        _ => {}
    }
    if let Some(file) = line
        .strip_prefix(' ')
        .and_then(|l| l.strip_suffix(" downloading..."))
    {
        // An index (`core`) has no version.
        return name_of_file(file).map_or(Line::Other, Line::Download);
    }
    for verb in [
        "installing ",
        "upgrading ",
        "reinstalling ",
        "downgrading ",
        "removing ",
    ] {
        if let Some(name) = line
            .strip_prefix(verb)
            .and_then(|l| l.strip_suffix("..."))
            .filter(|name| crate::names::valid_name(name))
        {
            return Line::Changing(name);
        }
    }
    hook(line).unwrap_or(Line::Other)
}

/// `name-version-release-arch` → `name`.
fn name_of_file(file: &str) -> Option<&str> {
    let mut parts = file.rsplitn(4, '-');
    let (_arch, _release, _version) = (parts.next()?, parts.next()?, parts.next()?);
    parts.next()
}

fn hook(line: &str) -> Option<Line<'_>> {
    let (inside, _) = line.strip_prefix('(')?.split_once(") ")?;
    let (number, of) = inside.split_once('/')?;
    let (number, of) = (number.trim().parse().ok()?, of.parse().ok()?);
    (of > 0).then_some(Line::Hook { number, of })
}

fn error_kind(line: &str) -> Option<ErrorKind> {
    // `sl: /usr/bin/sl exists in filesystem` and
    // `:: removing a breaks dependency 'a' required by b` name the cause
    // after the error they belong to.
    if line.contains(" exists in filesystem") {
        return Some(ErrorKind::Conflict);
    }
    if line.contains(" breaks dependency '") {
        return Some(ErrorKind::Unresolved);
    }
    // A question without an answer stands in front on the same line.
    let text = line.strip_prefix("error: ").or_else(|| {
        line.split_once("[Y/n] error: ")
            .or_else(|| line.split_once("[y/N] error: "))
            .map(|(_, rest)| rest)
    })?;
    let has = |parts: &[&str]| parts.iter().any(|p| text.contains(p));
    Some(
        if has(&["unknown trust", "marginal trust", "could not be imported"]) {
            ErrorKind::UntrustedKey
        } else if has(&[
            "signature",
            "invalid or corrupted",
            "failed to verify",
            "checksum",
        ]) {
            ErrorKind::Signature
        } else if has(&["not enough free disk space", "too full", "No space left"]) {
            ErrorKind::DiskFull
        } else if has(&["returned error: 404"]) {
            ErrorKind::Gone
        } else if has(&[
            "failed retrieving file",
            "failed to synchronize",
            "failed to retrieve",
        ]) {
            ErrorKind::Network
        } else if has(&["target not found"]) {
            ErrorKind::NotFound
        } else if has(&["conflict"]) {
            ErrorKind::Conflict
        } else if has(&["could not satisfy", "unable to satisfy", "unresolvable"]) {
            ErrorKind::Unresolved
        } else if has(&["command failed to execute", "scriptlet"]) {
            ErrorKind::Script
        } else {
            ErrorKind::Failed
        },
    )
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

/// Arch's kernels; each keeps one name and one file in `/boot`.
pub fn is_kernel(name: &str) -> bool {
    matches!(
        name,
        "linux" | "linux-lts" | "linux-zen" | "linux-hardened" | "linux-rt" | "linux-rt-lts"
    )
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
            | "niwoe-keyring"
            | "niwoe-ctl"
            | "niwoe-catalog"
            | "niwoe-screenshot"
    )
}

pub fn effect_of(name: &str) -> Effect {
    if is_kernel(name)
        || matches!(
            name,
            "glibc" | "systemd" | "systemd-libs" | "dbus" | "dbus-broker" | "nvidia-utils"
        )
    {
        Effect::Restart
    } else if matches!(
        name,
        "niri" | "mesa" | "pipewire" | "wireplumber" | "xwayland-satellite"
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
