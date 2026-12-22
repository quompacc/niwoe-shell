//! What the "Updates" page says: the service's codes in plain German.

/// What a phase of the service is called on the page.
pub(crate) fn phase_label(phase: &str) -> &'static str {
    match phase {
        "authorizing" => "Warte auf Bestätigung …",
        "refreshing" => "Paketquellen werden abgefragt …",
        "resolving" => "Aktualisierung wird geplant …",
        "snapshot" => "Snapshot wird angelegt …",
        "self-update" => "Paketverwaltung wird zuerst aktualisiert …",
        "downloading" => "Wird geladen …",
        "unpacking" => "Wird installiert …",
        "configuring" => "Wird eingerichtet …",
        "removing" => "Wird entfernt …",
        "reconfiguring" => "Einrichtung wird nachgeholt …",
        "restoring" => "Wird wiederhergestellt …",
        _ => "Wird vorbereitet …",
    }
}

/// One sentence for a failure code from the service or the client.
pub(crate) fn error_message(code: &str) -> &'static str {
    match code {
        "network" => "Keine Verbindung zu den Paketquellen. Bitte die Netzwerkverbindung prüfen.",
        "timeout" => "Die Paketquellen antworten zu langsam. Der Vorgang wurde abgebrochen.",
        "signature" => "Ein Paket hat keine gültige Signatur. Es wurde nicht installiert.",
        "untrusted-key" => {
            "Eine Paketquelle nutzt einen Schlüssel, der noch nicht bestätigt ist. \
             Ein Administrator muss ihn einmal im Terminal bestätigen."
        }
        "locked" => {
            "Die Paketverwaltung wird gerade von einem anderen Programm benutzt. \
             Bitte später erneut versuchen."
        }
        "busy" => "Es läuft bereits ein anderer Vorgang der Paketverwaltung.",
        "disk-full" => "Nicht genug freier Speicher für die Aktualisierung.",
        "low-space" => {
            "Zu wenig freier Speicher für Snapshot und Aktualisierung (mindestens 1 GB). \
             Es wurde nichts verändert."
        }
        "boot-full" => {
            "Auf der Startpartition /boot ist zu wenig Platz für den neuen Kernel. \
             Es wurde nichts verändert."
        }
        "kernel-not-ready" => {
            "Der neue Kernel ist noch nicht startbereit. Bitte jetzt nicht neu \
             starten. Details im Protokoll."
        }
        "not-installed" => "Aktualisiert werden nur Programme, die installiert sind.",
        "snapshot-failed" => {
            "Der Snapshot konnte nicht angelegt werden. Ohne Snapshot wird nicht \
             aktualisiert; es wurde nichts verändert."
        }
        "configure-failed" => {
            "Die Pakete sind installiert, aber nicht alle ließen sich einrichten. \
             Details im Protokoll."
        }
        "not-found" => "Ein Paket wurde in den Paketquellen nicht gefunden.",
        "unresolved" => {
            "Abhängigkeiten lassen sich gerade nicht auflösen. Meist hilft es, \
             später erneut zu prüfen."
        }
        "conflict" => "Pakete stehen miteinander im Konflikt.",
        "protected" => {
            "Das würde einen Teil des Grundsystems entfernen. Es wurde nichts verändert."
        }
        "restart-first" => {
            "Das System wurde auf einen Snapshot zurückgesetzt. Bitte zuerst neu starten."
        }
        "no-snapshot" => "Diesen Snapshot gibt es nicht mehr. Es wurde nichts verändert.",
        "rollback-failed" => "Der Snapshot ließ sich nicht wiederherstellen.",
        "xbps-outdated" => "Die Paketverwaltung muss zuerst selbst aktualisiert werden.",
        "transaction-failed" => "Die Aktualisierung ist fehlgeschlagen. Details im Protokoll.",
        "cancelled" => "Abgebrochen. Die Pakete wurden nicht aktualisiert.",
        "not-authorized" => "Nicht bestätigt. Es wurde nichts verändert.",
        "no-service" => "Der Paketdienst ist nicht installiert.",
        "service-lost" => "Der Paketdienst hat sich unerwartet beendet. Bitte erneut prüfen.",
        "no-bus" => "Der Systembus ist nicht erreichbar.",
        _ => "Unerwarteter Fehler im Paketdienst.",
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
                format!("{},{} {unit}", tenths / 10, tenths % 10)
            };
        }
    }
    format!("{bytes} B")
}

pub(crate) fn count(n: usize) -> String {
    match n {
        0 => "Alle Pakete sind aktuell".into(),
        1 => "1 Aktualisierung".into(),
        n => format!("{n} Aktualisierungen"),
    }
}

/// Subtitle of a package row: "1.18.4_1 → 1.18.6_1 · 664 kB".
pub(crate) fn versions(current: &str, new: &str, download: u64) -> String {
    let mut out = if current.is_empty() {
        format!("neu: {new}")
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
        "restart" => Some("Neustart nötig"),
        "relogin" => Some("Abmelden nötig"),
        _ => None,
    }
}

/// The result line after an update.
pub(crate) fn finished_title(success: bool, code: &str, changed: usize) -> String {
    if !success {
        return "Aktualisierung nicht abgeschlossen".into();
    }
    match (code, changed) {
        ("up-to-date", _) | (_, 0) => "Alles ist aktuell".into(),
        (_, 1) => "1 Paket aktualisiert".into(),
        (_, n) => format!("{n} Pakete aktualisiert"),
    }
}

pub(crate) fn snapshot_line(snapshot: &str, support: Option<&(bool, String)>) -> String {
    if !snapshot.is_empty() {
        return format!("Snapshot: {snapshot}");
    }
    match support {
        Some((false, fs)) => format!("Kein Snapshot möglich: / liegt auf {fs}, nicht auf Btrfs."),
        _ => "Kein Snapshot angelegt.".into(),
    }
}

/// The notice above the list, before an update.
pub(crate) fn snapshot_notice(support: Option<&(bool, String)>) -> String {
    match support {
        Some((true, _)) => {
            "Vor dem Update legt NIWOE einen schreibgeschützten Snapshot des Systems an.".into()
        }
        Some((false, fs)) => format!(
            "Kein Snapshot möglich: / liegt auf {fs}, nicht auf Btrfs. Das Update geht trotzdem."
        ),
        None => "Paketdienst wird gefragt …".into(),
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
