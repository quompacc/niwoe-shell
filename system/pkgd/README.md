# Paketdienst `niwoe-pkgd` – Systemdateien

| Datei | Ziel | Zweck |
|---|---|---|
| `org.niwoe.Packages1.service` | `/usr/share/dbus-1/system-services/` | D-Bus-Aktivierung: startet `/usr/libexec/niwoe-pkgd` als root beim ersten Aufruf |
| `org.niwoe.Packages1.conf` | `/usr/share/dbus-1/system.d/` | nur root darf den Namen besitzen; alle dürfen die Schnittstelle aufrufen (polkit entscheidet) |
| `org.niwoe.packages.policy` | `/usr/share/polkit-1/actions/` | Aktionen `refresh`, `update`, `install`, `remove` |

Die Binärdatei gehört nach `/usr/libexec/niwoe-pkgd` (root:root, 0755);
das Paket `niwoe-pkgd` legt alles dorthin. Zur Laufzeit legt der Dienst
selbst `/var/log/niwoe-pkgd/` (0700 root, Ausgabe des letzten
xbps-Laufs), `/run/niwoe/` (Neustart-Marker) und `/.snapshots/` (0700,
nur auf Btrfs) an.
Kein runit-Dienst: Der Dienst läuft nur, solange er gebraucht wird, und
beendet sich nach einer Minute ohne Arbeit selbst.

Nach dem Einspielen der `.conf` muss der Systembus sie neu lesen
(`dbus-send --system --type=method_call --dest=org.freedesktop.DBus
/org/freedesktop/DBus org.freedesktop.DBus.ReloadConfig`, oder Neustart).
polkit liest neue Aktionen von selbst.

Schnittstelle, Rechte, Bedrohungsmodell und Snapshots: `docs/update-dienst.md`.
