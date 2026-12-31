# Portal-Backend `xdg-desktop-portal-niwoe`

„Öffnen mit“ (`org.freedesktop.impl.portal.AppChooser`) der NIWOE-Sitzung,
Crate `crates/niwoe-portal`, Paket `niwoe-portal`. Die Dateidialoge
(`FileChooser`) zeigt GNOMEs Dateimanager; das Backend reicht die Aufrufe an
`nautilus` weiter (`src/files.rs`). GNOMEs eigenes Portal ist dafür nicht
nötig. Nautilus darf nicht selbst als Portal eingetragen sein: Beide warteten
dann beim Start 25 Sekunden aufeinander (in der VM gesehen, 31.12.2026).

| Datei | Ziel |
|---|---|
| `niwoe.portal` | `/usr/share/xdg-desktop-portal/portals/` |
| `org.freedesktop.impl.portal.desktop.niwoe.service` | `/usr/share/dbus-1/services/` |
| Programm | `/usr/libexec/xdg-desktop-portal-niwoe` |

Welche Schnittstelle zu welchem Backend geht, steht in
`system/xdg-desktop-portal/niri-portals.conf` (`niwoe;gtk;`). Fehlt das Paket, nimmt das Frontend gtk. Stürzt
der Dienst während eines Dialogs ab, bekommt das Programm einen Fehler und
läuft weiter; das Frontend wechselt dann nicht von selbst zu gtk.

Protokoll: `~/.local/state/niwoe/portal.log`.
