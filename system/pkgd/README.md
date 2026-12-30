# Paketdienst `niwoe-pkgd` – Systemdateien

| Datei | Ziel | Zweck |
|---|---|---|
| `org.niwoe.Packages1.service` | `/usr/share/dbus-1/system-services/` | D-Bus-Aktivierung: der erste Aufruf startet die Unit `niwoe-pkgd.service` |
| `../systemd/niwoe-pkgd.service` | `/usr/lib/systemd/system/` | startet `/usr/libexec/niwoe-pkgd` als root; beendet nur den Dienst, nie ein laufendes pacman |
| `org.niwoe.Packages1.conf` | `/usr/share/dbus-1/system.d/` | nur root darf den Namen besitzen; alle dürfen die Schnittstelle aufrufen (polkit entscheidet) |
| `org.niwoe.packages.policy` | `/usr/share/polkit-1/actions/` | Aktionen `refresh`, `update`, `install`, `remove`, `cancel`, `rollback` |
| `niwoe-rollback` | `/usr/bin/` | zurück zu einem Snapshot, Einträge im Startmenü |
| `95-niwoe-snapshots.hook` | `/usr/share/libalpm/hooks/` | pacman-Hook: erneuert die Einträge der Snapshots, wenn Kernel kommen oder gehen |

Die Binärdatei gehört nach `/usr/libexec/niwoe-pkgd` (root:root, 0755);
das Paket `niwoe-pkgd` legt alles dorthin. Zur Laufzeit legt der Dienst
selbst `/var/lib/niwoe-pkgd/` (eigene Kopie der Paketlisten),
`/var/log/niwoe-pkgd/` (0700 root, Ausgabe des letzten pacman-Laufs),
`/run/niwoe/` (Neustart-Marker) und `/.snapshots/` (0700, nur auf Btrfs) an.
Die Unit wird nicht eingeschaltet: Der Dienst läuft nur, solange er gebraucht
wird, und beendet sich nach einer Minute ohne Arbeit selbst.

Nach dem Einspielen der `.conf` muss der Systembus sie neu lesen
(`dbus-send --system --type=method_call --dest=org.freedesktop.DBus
/org/freedesktop/DBus org.freedesktop.DBus.ReloadConfig`, oder Neustart).
polkit liest neue Aktionen von selbst.

Schnittstelle, Rechte, Bedrohungsmodell und Snapshots: `docs/update-dienst.md`.
