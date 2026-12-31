# Portal-Backend `xdg-desktop-portal-niwoe`

„Öffnen mit“ (`org.freedesktop.impl.portal.AppChooser`) der NIWOE-Sitzung,
Crate `crates/niwoe-portal`, Paket `niwoe-portal`. Die Dateidialoge
(`FileChooser`) zeigt GNOMEs Dateimanager: `nautilus` beantwortet die
Schnittstelle selbst, `niwoe-nautilus.portal` sagt es dem Frontend. GNOMEs
eigenes Portal ist dafür nicht nötig.

| Datei | Ziel |
|---|---|
| `niwoe.portal`, `niwoe-nautilus.portal` | `/usr/share/xdg-desktop-portal/portals/` |
| `org.freedesktop.impl.portal.desktop.niwoe.service` | `/usr/share/dbus-1/services/` |
| `niwoe-portal.hook` | `/usr/share/libalpm/hooks/`: startet das Portal nach einem Update neu |
| Programm | `/usr/libexec/xdg-desktop-portal-niwoe` |

Welche Schnittstelle zu welchem Backend geht, steht in
`system/xdg-desktop-portal/niri-portals.conf` (`niwoe;gtk;`). Fehlt das Paket, nimmt das Frontend gtk. Stürzt
der Dienst während eines Dialogs ab, bekommt das Programm einen Fehler und
läuft weiter; das Frontend wechselt dann nicht von selbst zu gtk.

Protokoll: `~/.local/state/niwoe/portal.log`.
