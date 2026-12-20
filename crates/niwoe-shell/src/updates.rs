//! Read-only package update status for the Settings "Updates" page.
//!
//! `xbps-install -Mun` asks the Void repositories which packages have
//! updates: `-M` keeps the fetched index in memory, so no root is needed,
//! and `-n` only reports. It needs the network and can take seconds, so it
//! runs once in a background thread and the page shows a placeholder until
//! the cached result lands. The parser is unit-tested against fixture
//! output.

use std::process::Command;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Mutex, OnceLock};

const MAX_LISTED: usize = 12;
/// Fetching the repository index over a slow mirror can take a while, but
/// not forever.
const XBPS_TIMEOUT: std::time::Duration = std::time::Duration::from_secs(120);

type UpdateRows = Vec<(String, String)>;

static CACHE: OnceLock<Mutex<Option<UpdateRows>>> = OnceLock::new();
static STARTED: AtomicBool = AtomicBool::new(false);
fn cache() -> &'static Mutex<Option<UpdateRows>> {
    CACHE.get_or_init(|| Mutex::new(None))
}

/// Non-blocking: returns the cached rows, kicking off the background xbps query
/// on first call. Never runs xbps on the calling (event-loop) thread, so the
/// shell cannot freeze on it.
pub fn updates_rows() -> Vec<(String, String)> {
    if !STARTED.swap(true, Ordering::SeqCst) {
        std::thread::spawn(|| {
            let rows = query_blocking();
            if let Ok(mut guard) = cache().lock() {
                *guard = Some(rows);
            }
            crate::wake::wake();
        });
    }
    cache()
        .lock()
        .ok()
        .and_then(|guard| guard.clone())
        .unwrap_or_else(|| vec![("Status".to_string(), "wird ermittelt …".to_string())])
}

fn query_blocking() -> Vec<(String, String)> {
    let mut command = Command::new("xbps-install");
    command.env("LC_ALL", "C").arg("-Mun");
    match crate::process::output_with_timeout(&mut command, XBPS_TIMEOUT) {
        Some(out) if out.status.success() => {
            rows_from(&parse_updates(&String::from_utf8_lossy(&out.stdout)))
        }
        Some(out) => {
            tracing::warn!(
                "xbps-install -Mun exited {:?}: {}",
                out.status,
                String::from_utf8_lossy(&out.stderr).trim()
            );
            unavailable()
        }
        None => {
            tracing::warn!("xbps-install -Mun did not run or timed out");
            unavailable()
        }
    }
}

fn unavailable() -> Vec<(String, String)> {
    vec![(
        "Paketstatus nicht verfügbar".into(),
        "Die Paketquellen konnten nicht abgefragt werden.".into(),
    )]
}

/// Package names with an update, from `xbps-install -n` output:
/// `pkgver action arch repository installed_size download_size`.
fn parse_updates(stdout: &str) -> Vec<String> {
    stdout
        .lines()
        .filter_map(|line| {
            let mut fields = line.split_whitespace();
            let pkgver = fields.next()?;
            (fields.next()? == "update").then_some(pkgver)
        })
        .filter_map(|pkgver| pkgver.rsplit_once('-').map(|(name, _)| name.to_string()))
        .filter(|name| !name.is_empty())
        .collect()
}

fn rows_from(packages: &[String]) -> Vec<(String, String)> {
    if packages.is_empty() {
        return vec![("Paketquellen".into(), "Alle Pakete sind aktuell".into())];
    }
    let mut rows = vec![("Verfügbare Updates".to_string(), packages.len().to_string())];
    for pkg in packages.iter().take(MAX_LISTED) {
        rows.push((pkg.clone(), "aktualisierbar".to_string()));
    }
    if packages.len() > MAX_LISTED {
        rows.push((
            "…".to_string(),
            format!("+{} weitere", packages.len() - MAX_LISTED),
        ));
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::{parse_updates, rows_from};

    #[test]
    fn parse_extracts_names_of_updates_only() {
        let out = "\
kitty-0.48.0_1 update x86_64 https://repo-default.voidlinux.org/current 1180160 512000
libfoo2-2.0_1 install x86_64 https://repo-default.voidlinux.org/current 20480 8192
xdg-desktop-portal-gtk-1.15.2_1 update x86_64 https://repo-default.voidlinux.org/current 300000 90000
";
        assert_eq!(
            parse_updates(out),
            vec!["kitty".to_string(), "xdg-desktop-portal-gtk".to_string()]
        );
    }

    #[test]
    fn parse_ignores_blanks_and_noise() {
        assert!(parse_updates("\n  \nfoo\n").is_empty());
    }

    #[test]
    fn rows_up_to_date_when_empty() {
        assert_eq!(
            rows_from(&[]),
            vec![("Paketquellen".into(), "Alle Pakete sind aktuell".into())]
        );
    }

    #[test]
    fn rows_count_and_overflow() {
        let packages: Vec<String> = (0..15).map(|i| format!("pkg{i}")).collect();
        let rows = rows_from(&packages);
        assert_eq!(
            rows[0],
            ("Verfügbare Updates".to_string(), "15".to_string())
        );
        assert!(rows.iter().any(|(l, _)| l == "…"));
    }
}
