//! What the "Updates" page says: the service's codes in plain German.

use niwoe_i18n::t;

/// What a phase of the service is called on the page.
pub(crate) fn phase_label(phase: &str) -> &'static str {
    match phase {
        "authorizing" => t!("Waiting for confirmation …"),
        "refreshing" => t!("Asking the repositories …"),
        "resolving" => t!("Planning the update …"),
        "snapshot" => t!("Taking a snapshot …"),
        "self-update" => t!("Updating the package manager first …"),
        "downloading" => t!("Downloading …"),
        "unpacking" => t!("Installing …"),
        "configuring" => t!("Configuring …"),
        "removing" => t!("Removing …"),
        "reconfiguring" => t!("Completing the configuration …"),
        "restoring" => t!("Restoring …"),
        _ => t!("Preparing …"),
    }
}

/// One sentence for a failure code from the service or the client.
pub(crate) fn error_message(code: &str) -> &'static str {
    match code {
        "network" => t!("No connection to the repositories. Please check the network connection."),
        "timeout" => t!("The repositories respond too slowly. The task was cancelled."),
        "signature" => t!("A package has no valid signature. It was not installed."),
        "untrusted-key" => {
            t!("A repository uses a key that is not confirmed yet. An administrator has to confirm it once in the terminal.")
        }
        "locked" => {
            t!("Another program is using the package manager right now. Please try again later.")
        }
        "busy" => t!("Another package manager task is already running."),
        "disk-full" => t!("Not enough free space for the update."),
        "low-space" => {
            t!("Too little free space for snapshot and update (at least 1 GB). Nothing was changed.")
        }
        "boot-full" => {
            t!("The boot partition /boot has too little space for the new kernel. Nothing was changed.")
        }
        "kernel-not-ready" => {
            t!("The new kernel is not ready to start yet. Please do not restart now. Details are in the log.")
        }
        "not-installed" => t!("Only installed apps are updated."),
        "snapshot-failed" => {
            t!("The snapshot could not be taken. There is no update without a snapshot; nothing was changed.")
        }
        "configure-failed" => {
            t!("The packages are installed, but not all of them could be configured. Details are in the log.")
        }
        "not-found" => t!("A package was not found in the repositories."),
        "unresolved" => {
            t!("Dependencies cannot be resolved right now. Checking again later usually helps.")
        }
        "conflict" => t!("Packages conflict with each other."),
        "protected" => {
            t!("This would remove part of the base system. Nothing was changed.")
        }
        "restart-first" => {
            t!("The system was reset to a snapshot. Please restart first.")
        }
        "no-snapshot" => t!("This snapshot no longer exists. Nothing was changed."),
        "rollback-failed" => t!("The snapshot could not be restored."),
        "xbps-outdated" => t!("The package manager has to be updated first."),
        "transaction-failed" => t!("The update failed. Details are in the log."),
        "cancelled" => t!("Cancelled. The packages were not updated."),
        "not-authorized" => t!("Not confirmed. Nothing was changed."),
        "no-service" => t!("The package service is not installed."),
        "service-lost" => t!("The package service ended unexpectedly. Please check again."),
        "no-bus" => t!("The system bus cannot be reached."),
        "flathub-failed" => t!("Flathub could not do this. Details are in the log."),
        "no-flatpak" => t!("The package flatpak is not installed."),
        _ => t!("Unexpected error in the package service."),
    }
}

/// "1,3 MB", "512 kB", "0 B" – decimal units like the file managers.
pub(crate) fn size(bytes: u64) -> String {
    const UNITS: [(&str, u64); 3] = [("GB", 1_000_000_000), ("MB", 1_000_000), ("kB", 1_000)];
    for (unit, scale) in UNITS {
        if bytes >= scale {
            let tenths = (bytes * 10 + scale / 2) / scale;
            return if tenths >= 100 {
                format!("{} {unit}", (bytes + scale / 2) / scale)
            } else {
                format!("{} {unit}", niwoe_i18n::decimal(tenths as f64 / 10.0, 1))
            };
        }
    }
    format!("{bytes} B")
}

pub(crate) fn count(n: usize) -> String {
    match n {
        0 => t!("All packages are up to date").into(),
        1 => t!("1 update").into(),
        n => t!("{count} updates", count = n),
    }
}

/// Subtitle of a package row: "1.18.4_1 → 1.18.6_1 · 664 kB".
pub(crate) fn versions(current: &str, new: &str, download: u64) -> String {
    let mut out = if current.is_empty() {
        t!("new: {version}", version = new)
    } else if current == new {
        // A new build of the same version, usual on Flathub.
        new.to_string()
    } else {
        format!("{current} → {new}")
    };
    if download > 0 {
        out.push_str(" · ");
        out.push_str(&size(download));
    }
    out
}

pub(crate) fn effect_label(effect: &str) -> Option<&'static str> {
    match effect {
        "restart" => Some(t!("Restart needed")),
        "relogin" => Some(t!("Log out needed")),
        _ => None,
    }
}

/// The result line after an update.
pub(crate) fn finished_title(success: bool, code: &str, changed: usize) -> String {
    if !success {
        return t!("Update not completed").into();
    }
    match (code, changed) {
        ("up-to-date", _) | (_, 0) => t!("Everything is up to date").into(),
        (_, 1) => t!("1 package updated").into(),
        (_, n) => t!("{count} packages updated", count = n),
    }
}

pub(crate) fn snapshot_line(snapshot: &str, support: Option<&(bool, String)>) -> String {
    if !snapshot.is_empty() {
        return format!("Snapshot: {snapshot}");
    }
    match support {
        Some((false, fs)) => t!("No snapshot possible: / is on {fs}, not on Btrfs.", fs = fs),
        _ => t!("No snapshot taken.").into(),
    }
}

/// The notice above the list, before an update.
pub(crate) fn snapshot_notice(support: Option<&(bool, String)>) -> String {
    match support {
        Some((true, _)) => {
            t!("Before the update, NIWOE takes a read-only snapshot of the system.").into()
        }
        Some((false, fs)) => t!(
            "No snapshot possible: / is on {fs}, not on Btrfs. The update works anyway.",
            fs = fs
        ),
        None => t!("Asking the package service …").into(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_code_of_the_service_has_its_own_sentence() {
        let fallback = error_message("something-new");
        for code in [
            "network",
            "timeout",
            "signature",
            "untrusted-key",
            "locked",
            "busy",
            "disk-full",
            "low-space",
            "boot-full",
            "kernel-not-ready",
            "not-installed",
            "snapshot-failed",
            "configure-failed",
            "not-found",
            "unresolved",
            "conflict",
            "xbps-outdated",
            "restart-first",
            "no-snapshot",
            "rollback-failed",
            "transaction-failed",
            "cancelled",
            "not-authorized",
            "no-service",
            "service-lost",
            "no-bus",
            "flathub-failed",
            "no-flatpak",
        ] {
            assert_ne!(error_message(code), fallback, "{code}");
        }
    }

    #[test]
    fn sizes_read_like_a_file_manager() {
        assert_eq!(size(0), "0 B");
        assert_eq!(size(999), "999 B");
        assert_eq!(size(679_646), "680 kB");
        assert_eq!(size(9_469), "9,5 kB");
        assert_eq!(size(3_482_669), "3,5 MB");
        assert_eq!(size(182_842_316), "183 MB");
        assert_eq!(size(1_500_000_000), "1,5 GB");
    }

    #[test]
    fn rows_and_results() {
        assert_eq!(count(0), "Alle Pakete sind aktuell");
        assert_eq!(count(1), "1 Aktualisierung");
        assert_eq!(count(4), "4 Aktualisierungen");
        assert_eq!(
            versions("1.18.4_1", "1.18.6_1", 679_646),
            "1.18.4_1 → 1.18.6_1 · 680 kB"
        );
        assert_eq!(versions("", "2_1", 0), "neu: 2_1");
        assert_eq!(versions("0.8.0", "0.8.0", 0), "0.8.0");
        assert_eq!(effect_label("restart"), Some("Neustart nötig"));
        assert_eq!(effect_label(""), None);
        assert_eq!(finished_title(true, "", 3), "3 Pakete aktualisiert");
        assert_eq!(finished_title(true, "up-to-date", 0), "Alles ist aktuell");
        assert_eq!(
            finished_title(false, "network", 0),
            "Aktualisierung nicht abgeschlossen"
        );
        assert_eq!(
            snapshot_line("", Some(&(false, "ext4".into()))),
            "Kein Snapshot möglich: / liegt auf ext4, nicht auf Btrfs."
        );
        assert_eq!(
            snapshot_line("niwoe-20261220-143005-update", None),
            "Snapshot: niwoe-20261220-143005-update"
        );
        assert_eq!(phase_label("unpacking"), "Wird installiert …");
    }
}
