# Login und Boot (Phase 4, in der Test-VM eingerichtet)

Stand 19.12.2026. Gilt für Void (runit, elogind). Ausgeliefert wird das
später von `niwoe-os`; hier steht, was in der VM läuft und warum.

## Pakete

`greetd` 0.10.3, `tuigreet` 0.11.2, `plymouth` 22.02 (zieht `gtk+3` mit,
für die Paketgröße in Phase 5 wichtig). Alle aus den offiziellen Void-Repos.

## Sitzung starten: `/usr/local/bin/niwoe-session`

```sh
#!/bin/sh
# NIWOE session for greetd: niri with its own session bus (runit, no systemd).
exec dbus-run-session niri --session >"$HOME/niri.log" 2>&1
```

## greetd: `/etc/greetd/config.toml`

```toml
[terminal]
vt = 1

[default_session]
command = "tuigreet --time --remember --remember-user-session --cmd niwoe-session"
user = "_greeter"
```

Entscheidung des Nutzers aus dem Audit (19.12.2026): tuigreet merkt sich
Benutzer und Sitzung (`--remember`, `--remember-user-session`), das Passwort
bleibt ganz verdeckt (kein `--asterisks`, das die Länge zeigt), und der Cache
`/var/cache/tuigreet` gehört `_greeter` mit Modus 0700, damit andere Benutzer
den letzten Namen nicht lesen. Dort steht nur Name und Sitzung, kein Passwort.

Kein `[initial_session]` (keine automatische Anmeldung). `agetty-tty1` ist
aus, weil greetd VT 1 nutzt; `seatd` bleibt aus, elogind verwaltet den Seat.

## runit-Dienst: `/etc/sv/niwoe-greetd/run`

Eigener Dienst statt `/etc/sv/greetd`, damit ein Paket-Update ihn nicht
überschreibt.

```sh
#!/bin/sh
sv check dbus >/dev/null || exit 1
sv check elogind >/dev/null || exit 1
dbus-send --system --print-reply --dest=org.freedesktop.DBus /org/freedesktop/DBus \
    org.freedesktop.DBus.NameHasOwner string:org.freedesktop.login1 2>/dev/null \
    | grep -q "boolean true" || exit 1
mountpoint -q /run/user || exit 1
exec 2>&1
if command -v plymouth >/dev/null && plymouth --ping; then
    plymouth quit --retain-splash
fi
exec greetd
```

Warum so streng: `sv check elogind` sagt nur, dass der Prozess läuft. Beim
ersten Versuch startete greetd, bevor elogind am Systembus war. PAM startete
elogind dann ein zweites Mal über D-Bus („elogind is already running“), die
Sitzung bekam kein `/run/user/1000`, und niri brach mit `PermissionDenied`
ab. Solange eine Bedingung fehlt, endet das Skript, und runsv versucht es
nach einer Sekunde wieder.

## Plymouth

- `/etc/plymouth/plymouthd.conf`: `Theme=spinner`, `ShowDelay=0`. Vorläufig;
  ein eigenes NIWOE-Thema braucht einen abgenommenen Entwurf.
- dracut bringt das Modul `45plymouth` mit; nach Änderungen `dracut --force`.
- Kernel-Befehlszeile (`/etc/default/grub`, danach `update-grub`):
  `loglevel=3 quiet splash rd.udev.log_level=3 udev.log_level=3 vt.global_cursor_default=0`.
- Zusammenspiel mit runit: plymouthd startet in der Initramfs, folgt per
  `--newroot` ins echte System, läuft durch runit-Stufe 1 und wird im
  greetd-Dienst direkt vor greetd mit `--retain-splash` beendet. Im
  Debug-Log der VM: Splash ab 0,66 s, Ende bei 3,1 s. Vom Nutzer in der VM
  gesehen (weißer Kreis), danach kommt tuigreet.
- Nicht eingerichtet: Splash beim Herunterfahren (runit-Stufe 3) und die
  Passwortabfrage für verschlüsselte Platten.

## Sicherungen in der VM

`/etc/greetd/config.toml.orig`, `/etc/default/grub.vor-greetd`,
`/etc/sv/agetty-tty1/conf.mit-autologin` (der alte Autologin). Zurück zum
alten Stand: Link `niwoe-greetd` aus `/var/service` entfernen, Link auf
`agetty-tty1` setzen, Autologin-`conf` zurückkopieren.

## Folgen für die Testwerkzeuge

Nach einem Neustart der VM steht tuigreet da. Der Name ist vorbelegt
(`--remember`), es reicht das Passwort. `tools/vm/zyklen.sh` setzt eine
laufende Sitzung voraus.
