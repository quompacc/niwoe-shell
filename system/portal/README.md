# Portal-Backend `xdg-desktop-portal-niwoe`

Dateidialoge (`org.freedesktop.impl.portal.FileChooser`) und „Öffnen mit“
(`org.freedesktop.impl.portal.AppChooser`) der NIWOE-Sitzung, Crate
`crates/niwoe-portal`, Paket `niwoe-portal`.

| Datei | Ziel |
|---|---|
| `niwoe.portal` | `/usr/share/xdg-desktop-portal/portals/` |
| `org.freedesktop.impl.portal.desktop.niwoe.service` | `/usr/share/dbus-1/services/` |
| Programm | `/usr/libexec/xdg-desktop-portal-niwoe` |

Welche Schnittstelle zu welchem Backend geht, steht in
`system/xdg-desktop-portal/niri-portals.conf` (`niwoe;gtk;`). Ist das Paket
nicht installiert, fehlt `niwoe.portal`, und das Frontend nimmt gtk. Stürzt
der Dienst während eines Dialogs ab, bekommt das Programm einen Fehler und
läuft weiter; das Frontend wechselt dann nicht von selbst zu gtk.

Protokoll: `~/.local/state/niwoe/portal.log`.
