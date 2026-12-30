# Login und Boot (Phase 4, in der Test-VM eingerichtet)

Stand 20.12.2026. Gilt für Void (runit, elogind). Ausgeliefert wird das
später von `niwoe-os`; die Dateien liegen bis dahin unter `system/` in
diesem Repo. Hier steht, was wohin gehört, was in der VM läuft und warum.

## Pakete

`greetd` 0.10.3, `tuigreet` 0.11.2, `plymouth` 22.02 (zieht `gtk+3` mit,
für die Paketgröße in Phase 5 wichtig), `grub` 2.12, `dracut` 112,
`font-inter` 4.1. Alle aus den offiziellen Void-Repos. Für die
Helligkeits- und Medientasten der niri-Vorlage zusätzlich `brightnessctl`
0.5.1 und `playerctl` 2.4.1 (Laufzeitabhängigkeiten der Sitzung, vom Nutzer
erlaubt; in der VM seit 20.12.2026 installiert, siehe
`system/niri/README.md`). Als Terminal `kitty` 0.48.2 und
`nerd-fonts-symbols-ttf` 3.5.1 (in der VM seit 20.12.2026).

## Was in `system/` liegt und wohin es gehört

| Datei im Repo | Ziel | Zweck |
|---|---|---|
| `system/niri/config.kdl` | `/etc/niwoe/niri/config.kdl` | Vorlage der Sitzung, siehe `system/niri/README.md` |
| `system/niri/greeter.kdl` | `/etc/niwoe/niri/greeter.kdl` | niri für den Login |
| – (vom Installer) | `/etc/niwoe/niri/keyboard.kdl` | Tastaturbelegung des Systems für den Login |
| – (optional) | `/etc/niwoe/niri/outputs.kdl` | Bildschirmmodus des Logins, nur wo der bevorzugte nicht passt (Test-VM) |
| – (Paket) | `/var/lib/niwoe/appearance/` 1777 root:root | Modus, Form der Ecken und unscharfes Bild je Benutzer für den Login |
| – (Paket) | `/var/cache/niwoe-greeter/` 0700 `_greeter` | letzter Benutzer, Kennung des letzten Starts, `look.kdl` (Grundfarbe des Login-niri) |
| `system/session/niwoe-session` | `/usr/bin/niwoe-session` | Sitzungsstart, kopiert beim ersten Start die Vorlage |
| `system/session/niwoe-greeter-session` | `/usr/bin/niwoe-greeter-session` | startet niri für den Login nur mit gültiger Konfiguration; sonst, und nach drei Starts in einer Minute, die Textanmeldung (tuigreet) |
| `system/plymouth/niwoe/` | `/usr/share/plymouth/themes/niwoe/` | Plymouth-Thema (Skript und PNGs) |
| `system/plymouth/plymouthd.conf` | `/etc/plymouth/plymouthd.conf` | Thema `niwoe`, `ShowDelay=0` |
| `niwoe_scene::boot_images` | – | zeichnet die PNGs aus den Tokens (`cargo run -p niwoe-scene --example plymouth-images`, in Void mit `font-inter`) |
| `system/grub/niwoe.cfg` | Zeilen in `/etc/default/grub` | stiller Start, Kernel-Befehlszeile |
| `system/grub/05_niwoe` | `/etc/grub.d/05_niwoe` | Menü verdeckt, nach fehlgeschlagenem Start sichtbar |
| `system/grub/09_niwoe_linux` | `/etc/grub.d/09_niwoe_linux` | Standard-Eintrag „NIWOE“ ohne GRUB-Texte |
| `system/runit/niwoe-greetd/run` | `/etc/sv/niwoe-greetd/run` | greetd-Dienst mit Übergabe von Plymouth |
| `system/runit/shutdown.d/05-niwoe-splash.sh` | `/etc/runit/shutdown.d/` | Splash beim Ausschalten und Neustart |
| `system/grub/01_niwoe_lock` | `/etc/grub.d/01_niwoe_lock` | Einträge ändern und GRUB-Konsole gesperrt |
| `system/runit/core-services/00-niwoe-emergency.sh`, `system/runit/niwoe-emergency` | `/etc/runit/core-services/`, `/usr/libexec/` | Menü nach fehlgeschlagenem Start statt root-Shell |
| `system/dracut/90niwoe-boot/` | `/usr/lib/dracut/modules.d/` | keine Shell im Initramfs |

Keine Datei überschreibt eine Datei eines fremden Pakets. Ausnahmen, die
`niwoe-os` als Konfiguration setzen muss: `/etc/default/grub`,
`/etc/rc.conf` und `/etc/plymouth/plymouthd.conf` sind Konfigurationsdateien
von `grub`, `runit-void` und `plymouth` (xbps behält Änderungen daran).

## Reihenfolge beim Einrichten

1. Pakete, `font-inter`.
2. niri-Dateien, Sitzungsskripte, `keyboard.kdl`.
3. Plymouth-Thema und `plymouthd.conf`, dann `dracut --force` (das
   Thema muss in die Initramfs; `lsinitrd | grep themes/niwoe`).
4. `/etc/grub.d/05_niwoe`, `09_niwoe_linux`, Zeilen aus `niwoe.cfg` in
   `/etc/default/grub`, dann `update-grub` und `grub-script-check
   /boot/grub/grub.cfg`. `grub-editenv /boot/grub/grubenv set
   boot_success=1`, sonst kommt beim ersten Start das Menü.
5. `shutdown.d`-Datei, greetd-Dienst.

## Sitzung starten: `niwoe-session`

Ohne Argument startet es niri, mit `niwoe` den eigenen Kompositor (Paket `niwoe-compositor`). Ist das Paket da, zeigt
der Login unten neben der Tastatur, was startet; Klick oder `←`/`→` wechselt. Voreingestellt ist der eigene Kompositor, die Wahl jedes
Benutzers steht in `/var/cache/niwoe-greeter/session-<name>`. Protokolle: `niri.log` und `compositor.log`.
Startet der eigene Kompositor nicht (Code 3, oder ein Fehler in den ersten zehn Sekunden), macht `niwoe-session` mit niri
weiter und setzt `NIWOE_FALLBACK=1`; die Shell meldet es. War der Bildschirm in dieser Sitzung schon einmal gesperrt,
kommt immer der Login: niri würde ohne Sperre starten. Tests: `packaging/test-session.sh`.

`system/session/niwoe-session`, in der VM als `/usr/local/bin/niwoe-session`.
Kopiert `/etc/niwoe/niri/config.kdl` nach `~/.config/niri/config.kdl`, aber
nur, wenn dort weder Datei noch Link liegt, und startet
`dbus-run-session niri --session`. Das Log von niri steht in
`~/.local/state/niwoe/niri.log`, daneben `shell.log` und `polkit.log`.

In der VM gesehen: Erster Start ohne `config.kdl` legt die Vorlage an,
Sitzung in 1920×1080 (über `~/.config/niri/local.kdl`), Shell, Glas des
Hubs, polkit-Agent registriert. Kürzel geprüft: Super+Leertaste (Hub auf
und zu), Super+Eingabe (Terminal), Super+Q (schließen), Super+1/2 und
Super+Strg+3 (Arbeitsbereiche), Super+L (Sperre, Entsperren mit Passwort).
Fenster haben runde Ecken (12) und den Fokusrahmen im Akzent.

## greetd: `/etc/greetd/config.toml`

Seit 20.12.2026 in der VM `niwoe-greeter` (siehe „Der eigene Login“).
Vorher tuigreet, die Datei liegt als `/etc/greetd/config.toml.tuigreet`:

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
Die Gettys auf tty2 bis tty6 laufen; sie sind nur nach Strg+Alt+F2…F6
sichtbar.

## Login unter niri (`greeter.kdl`), mit Platzhalter geprüft

Für den eigenen Login: `command = "niwoe-greeter-session"` (prüft
`greeter.kdl` mit `niri validate` und startet dann `niri -c
/etc/niwoe/niri/greeter.kdl`; `niri -c …` direkt geht auch, ohne die
Prüfung), Benutzer `_greeter`. `greeter.kdl`: keine Kürzel, keine
Kürzel-Übersicht, kein X11, keine heiße Ecke, kein Rahmen, keine
Animationen, Hintergrund `#0b0f17`, Zeiger Breeze (`breeze_cursors`) 24, Belegung aus
`keyboard.kdl`, Ein/Aus-Taste bleibt bei elogind, `niwoe-greeter` per
`spawn-sh-at-startup "niwoe-greeter; exec niri msg action quit
--skip-confirmation"` (endet der Greeter, auch durch einen Absturz, endet
niri). niri hat keine Leerlauf- oder DPMS-Abschaltung von sich aus.

Test am 20.12.2026 in der VM mit einem Platzhalter (`niwoe-greeter` als
Skript: tuigreet in foot mit `--app-id niwoe-greeter`), danach wieder
tuigreet; der Platzhalter liegt als
`/usr/local/bin/niwoe-greeter-platzhalter`.

- greetd → niri als `_greeter` → Greeter → Anmeldung → Greeter endet →
  niri endet → Benutzersitzung startet: geht. Vom Ende des Greeters bis
  zum ersten Bild der Sitzung rund 0,5 s, dazwischen zwei schwarze Bilder
  (Moduswechsel 1280×800 → 1920×1080, nur VM) und ein graues Bild von niri
  vor dem Hintergrundbild (deshalb setzt die Vorlage jetzt
  `background-color "#0b0f17"`).
- Rechte: `_greeter` (uid 995, Gruppe `video`) bekommt das DRM-Gerät über
  elogind ohne weitere Rechte. elogind führt die Sitzung als
  `Class=greeter`, `Type=tty` (greetd setzt für den Greeter kein
  `XDG_SESSION_TYPE`), `Seat=seat0`, `VTNr=1`, `Remote=no`, `Active=yes`,
  `State=active`. Sie ist also eine aktive lokale Sitzung (Grundlage für
  `allow_active` von polkit bei Neustart und Ausschalten); einen
  polkit-Aufruf aus dem Login heraus habe ich nicht ausgeführt.
- `XDG_RUNTIME_DIR` (`/run/user/995`) legt elogind an. Das Log von niri
  schreibt `niwoe-greeter-session` dorthin (`niri-greeter.log`), nie auf
  die Konsole.
- greetd 0.10.3 wartet nach `start_session`, bis der Greeter-Befehl (niri)
  endet, und startet erst dann die Sitzung. Beendet sich niri nicht
  (Test ohne `quit`), beendet greetd es nach rund 5 s selbst; die Sitzung
  kommt dann entsprechend später. Der Greeter muss niri also selbst
  beenden. Seit 0.28.4 mit SIGKILL statt `quit`: niri stellt sonst zuletzt
  die Bildschirme wieder her, mit NVIDIA 3 s Schwarz (`end_compositor`).
- `GREETD_SOCK` kommt von greetd in die Umgebung von niri und von dort an
  alle Kinder; `NIRI_SOCKET` setzt niri für seine Kinder.
- Sicherheit: Super+T, Super+D, Super+Eingabe, Super+Alt+L,
  Super+Umschalt+/ und Strg+Alt+Entf starten im Login nichts (gezählt:
  danach dieselben Prozesse von `_greeter`). Stolperstein: Lässt sich die
  Konfiguration nicht lesen, läuft niri trotzdem weiter, mit seiner
  eingebauten Vorgabe samt Kürzeln für Programme (in der VM nachgestellt:
  „error loading config“, niri läuft). Deshalb prüft
  `niwoe-greeter-session` vorher mit `niri validate`.
- Strg+Alt+F1…F12 bleibt (eingebaut in niri).

## Der eigene Login `niwoe-greeter` (20.12.2026, in der VM aktiv)

### Einrichten

1. `font-inter` (Uhr und Texte; die Wortmarke ist seit 21.12.2026 keine
   Schrift mehr, sie wird aus `niwoe_tokens::Brand` gezeichnet).
2. `niwoe-greeter` nach `/usr/bin` (VM: `/usr/local/bin`), dazu
   `niwoe-greeter-session` und `greeter.kdl` wie oben.
3. `install -d -o _greeter -g _greeter -m 0700 /var/cache/niwoe-greeter`
   (letzter Benutzer `last-user`, Kennung des Starts `boot-id`).
4. `install -d -m 1777 -o root -g root /var/lib/niwoe/appearance`
   (Modus und Bild je Benutzer, siehe unten).
5. Themes und Standardbilder müssen für `_greeter` lesbar sein
   (`/usr/(local/)share/niwoe/themes`, `/usr/share/wallpapers/niwoe`).
6. Optional `/etc/niwoe/config.toml` mit `[general] theme` und
   `[wallpaper] path`/`mode`: der Modus des Systems für Benutzer ohne
   eigene Angabe (Vorgabe dunkel mit dem Bild des Themes).
7. greetd:

```toml
[terminal]
vt = 1

[default_session]
command = "niwoe-greeter-session"
user = "_greeter"
```

`GREETD_SOCK` setzt greetd, `NIRI_SOCKET` niri. Die Sitzung nach der
Anmeldung ist `niwoe-session` (`--session` oder `NIWOE_GREETER_SESSION`
ändert das).

Rückweg zu tuigreet (per ssh): `cp /etc/greetd/config.toml.tuigreet
/etc/greetd/config.toml; sv restart niwoe-greetd`. Zurück zum Login:
`cp /etc/greetd/config.toml.niwoe-greeter /etc/greetd/config.toml; sv
restart niwoe-greetd`. Ein Neustart des Dienstes beendet eine laufende
Sitzung.

### Der Login folgt dem Benutzer

Der Modus (dunkel/hell) folgt immer dem Benutzer auf der Karte, das eigene
Hintergrundbild nur, wenn der Benutzer es erlaubt (Seite „Hintergrund“,
„Auch auf dem Anmeldebildschirm zeigen“, `[general] wallpaper_on_login`,
Vorgabe aus). Sonst zeigt der Login das Standardbild des Modus.

- Die Shell schreibt nach `/var/lib/niwoe/appearance/<uid>/` (Verzeichnis
  vom Benutzer angelegt, 0755): `mode` (`dark` oder `light`), `corners`
  (`round` oder `square`, nach dem Aufbau) und, mit dem
  Schalter, `wallpaper.png`. Das Bild ist nur die weichgezeichnete Fassung
  in einem Viertel der Bildschirmgröße (480×270 bei 1920×1080), so wie der
  Login sie ohnehin zeigt; eine scharfe Kopie gibt es nicht. Entscheidung
  des Nutzers. Datenschutz: die Datei ist 0644, also für alle lokalen
  Benutzer lesbar, aber nur unscharf.
- Geschrieben vom Hintergrund-Arbeitsfaden der Shell, direkt aus dem für
  den Desktop schon zusammengesetzten Bild (kein zweites Dekodieren). Beim
  Start, bei einem Wechsel von Modus, Aufbau, Bild, Füllmodus oder Schalter. Ein
  Stempel in `~/.local/state/niwoe/login-wallpaper.stamp` (0600: Pfad,
  Größe, Änderungszeit, Füllmodus, Bildschirmgröße, Modus) verhindert
  das Neuschreiben bei jedem Start. Mit dem Bild eines Themes oder
  ausgeschaltetem Schalter wird die Kopie gelöscht. Fehlt das Verzeichnis
  `/var/lib/niwoe/appearance`, schreibt die Shell nichts (ein Logeintrag).
- Der Login liest als fremde Eingabe: Verzeichnis und Datei müssen der UID
  des gewählten Benutzers gehören, keine Links (`O_NOFOLLOW`, auch das
  Verzeichnis), reguläre Datei (ein FIFO blockiert nicht, `O_NONBLOCK`),
  `mode` höchstens 16 Byte und genau `dark`/`light`, Bild höchstens 4 MiB
  und 2048 px je Seite, nur PNG. Alles andere wird mit Logeintrag
  übergangen; dann gilt der Modus des Systems bzw. das Standardbild.
- Ein Arbeitsfaden macht Stil, Wortmarken und Hintergründe; die
  Ereignisschleife bleibt frei (Tasten, Zeiger). Beim Wechsel des Benutzers
  bleibt das alte Bild, bis das neue fertig ist, dann wechselt alles auf
  einmal (in der VM rund 0,2 s).
- Nach dem Start des Rechners: Boot-Bild (immer dunkel, wie Plymouth),
  dann der Übergang in den Modus des zuletzt angemeldeten Benutzers. Nach
  Abmelden oder Absturz des Logins kein Boot-Bild und kein Übergang
  (`/var/cache/niwoe-greeter/boot-id` merkt sich den Start).
- Grundfarbe des Login-niri: niri zeigt seine `background-color`, bis der
  Login sein erstes Bild hat (nach dem Abmelden rund 0,5 s, solange der
  Hintergrund gerechnet wird). `niwoe-greeter-session` ruft vor niri
  `niwoe-greeter --niri-look` auf; das schreibt
  `/var/cache/niwoe-greeter/look.kdl` (`layout { background-color … }`,
  `overview { backdrop-color … }`), das `greeter.kdl` am Ende einbindet
  (`include optional=true`, späteres gewinnt, in der VM mit einem
  geschachtelten niri geprüft). Nach einem Start (neue `boot-id`) ist das
  die Grundfarbe des Boots, sonst die Grundfarbe des Modus des Benutzers
  auf der Karte (letzter Benutzer, sonst der erste). Ein helles Login
  beginnt nach dem Abmelden so ohne dunkles Bild. Ist die Datei kaputt
  (`niri validate` scheitert), löscht das Skript sie und prüft noch einmal;
  der Login startet dann mit dem Dunkel aus `greeter.kdl`.
- Für die Auslieferung: Das Standardbild gehört dem System
  (`/usr/share/…`); im Auslieferungszustand zeigen Boot, Login, Desktop
  und Sperre dasselbe Standardbild. Das eigene Bild für den Login ist der
  getrennt bestätigte Sonderfall; alles andere (Desktop und Sperre) wechselt
  gemeinsam.

### Bildschirmmodus und Übergabe von Plymouth

In der VM bevorzugt virtio-gpu 1280×800, die Sitzung läuft in 1920×1080
(`local.kdl`). Damit Plymouth, Login und Sitzung denselben Modus haben
(jeder Moduswechsel ist ein schwarzes Bild): Kernel-Befehlszeile
`video=Virtual-1:1920x1080@60` (Plymouth und die Konsole nehmen diesen
Modus; nur in der VM, in `/etc/default/grub`) und
`/etc/niwoe/niri/outputs.kdl` mit demselben Modus für das niri des Logins
(niri liest `video=` nicht). Auf echter Hardware ist der bevorzugte Modus
der native, beides entfällt. Der Wechsel von 1280×800 (Firmware) auf
1920×1080 liegt jetzt beim Laden des Grafiktreibers vor dem Splash.

Übergabe: Der Dienst beendet Plymouth nicht mehr sofort, sondern schaltet
es mit `plymouth deactivate` ab (es zeichnet nicht mehr und gibt den
Bildschirm frei, sein letztes Bild bleibt stehen) und beendet es 5 s später
losgelöst von greetd (`setsid -f`). Vorher gab es nach dem letzten
Plymouth-Bild 200 ms Schwarz. Wie GDM.

### In der VM gesehen (20.12.2026)

- Neustart: Splash → Wortmarke allein → ein Bild niri-Grundfarbe ohne
  Wortmarke mit Zeiger in der Mitte (unter 100 ms, das niri des Logins
  zeichnet, bevor der Login sein erstes Bild hat) → Boot-Bild des Logins
  → Übergang 0,7 s → Login. Deckung der Wortmarke: senkrecht 0 px, W/O/E
  0 px, N und I je 1 px nach rechts (Rundung der Buchstabenpositionen im
  Python-Generator der Plymouth-Bilder gegenüber dem Rust-Renderer).
- Übergang dunkel → hell: der Hintergrund blendet über die Grundfarbe ein,
  die Wortmarke wechselt die Farbe im Verlauf; kein Aufblitzen. In der Mitte
  des Übergangs ist die Wortmarke auf dem mittleren Grau kurz kontrastarm.
- Zeiger: ausgeblendet, bis die Maus bewegt wird (er lag mitten auf der
  Wortmarke). Tippen ohne Klick geht. Belegung „Deutsch“: Anmeldung als
  `test2` mit einem Passwort aus z, y, ä und # über die deutschen Tasten.
  Feststelltaste-Zeile erscheint.
- Falsches Passwort: Fehlerzeile, Feld leer, neuer Versuch geht. Richtiges
  Passwort: Login und sein niri enden, `niwoe-session` startet; vom Enter
  bis zum Desktop rund 0,85 s (kurz schwarz, dann Grundfarbe).
- Abmelden: Login sofort im Modus des Benutzers, ohne Übergang; davor kurz
  schwarz und Grundfarbe des niri.
- Zweiter Benutzer `test2` (uid 1001, dunkel, eigenes Bild an): Pfeiltasten
  und Wechselknopf schalten Karte, Modus und Bild um; erste Sitzung legt
  die niri-Konfiguration an; der letzte Benutzer wird gemerkt.
- Neustart über die Pille (zweimal, „Bestätigen“) startet neu. Ausschalten
  nur bis „Bestätigen“; `pkcheck` für den Login-Prozess: `power-off`,
  `reboot` und `power-off-multiple-sessions` erlaubt (Klasse greeter,
  aktiv, lokal).
- `kill -SEGV` auf den Login: der Guard startet ihn neu, 0,25 s
  Grundfarbe, kein Übergang. Kürzel (Super+T, Super+Eingabe, Super+D,
  Strg+Alt+Entf, Super+Umschalt+/) starten nichts und schreiben nichts
  mehr ins Feld (vorher tippten sie Buchstaben und schickten das Passwort
  ab, behoben). Strg+Alt+F2 zeigt die Konsole, Strg+Alt+F1 den Login.
- Nicht in der VM geprüft: `/etc/niwoe/config.toml` als Modus des Systems
  (alle Benutzer haben inzwischen eine `mode`-Datei; nur Unit-Tests).

Sicherungen in der VM: `/usr/local/bin/*.vor-greeter` (Shell, Sperre,
polkit-Agent, niwoe-ctl), `/etc/niwoe/niri/greeter.kdl.vor-greeter`,
`/etc/sv/niwoe-greetd/run.vor-greeter`, `/etc/default/grub.vor-greeter`,
`/boot/grub/grub.cfg.vor-greeter`, `/etc/greetd/config.toml.tuigreet`.
Neu: `/etc/niwoe/niri/outputs.kdl`, `/etc/greetd/config.toml.niwoe-greeter`,
`/var/cache/niwoe-greeter`, `/var/lib/niwoe/appearance`, Benutzer `test2`.

## runit-Dienst: `/etc/sv/niwoe-greetd/run`

`system/runit/niwoe-greetd/run`. Eigener Dienst statt `/etc/sv/greetd`,
damit ein Paket-Update ihn nicht überschreibt. Wartet, bis elogind am
Systembus ist (siehe unten), setzt dann `boot_success=1` in
`/boot/grub/grubenv` (dieser Start hat den Login erreicht), schickt
`plymouth update --status=niwoe-login`, wartet 0,1 s, schaltet Plymouth
mit `plymouth deactivate` ab (beendet wird es 5 s später, siehe „Der
eigene Login“), dann `exec greetd`.

Warum so streng: `sv check elogind` sagt nur, dass der Prozess läuft. Beim
ersten Versuch startete greetd, bevor elogind am Systembus war. PAM startete
elogind dann ein zweites Mal über D-Bus („elogind is already running“), die
Sitzung bekam kein `/run/user/1000`, und niri brach mit `PermissionDenied`
ab. Solange eine Bedingung fehlt, endet das Skript, und runsv versucht es
nach einer Sekunde wieder.

`plymouth --ping` und `plymouth quit` gehen nur als root (als Benutzer:
„unexpectedly disconnected“). Die Übergabe bleibt deshalb im Dienst; der
Greeter kann Plymouth nicht selbst beenden.

## Plymouth-Thema `niwoe`

Skript-Thema für Plymouth 22.02. Die Bilder zeichnet
`niwoe_scene::boot_images` aus den Tokens (`Boot`, `Palette::DARK`,
`LockScreen`, `Typography`, `Brand`) mit den Zeichenwegen des Logins: die
Wortmarke mit `wordmark::render` wie im Boot-Bild des Logins, die Pille wie
die der Sperre, die Zeilen in der UI-Schrift. Neu zeichnen:

```sh
# Formen und Wortmarke, ohne Schrift, auf jeder Maschine gleich
cargo run --release -p niwoe-scene --example plymouth-images -- --shapes
# alles, im Void-Bau-Container mit font-inter (Inter und FreeType von Void)
xbps-install -Sy font-inter
cargo run --release -p niwoe-scene --example plymouth-images
```

Ohne `--shapes` verweigert das Beispiel die Arbeit, wenn fontconfig nicht
Inter Regular findet. Zweimal gezeichnet sind die Bilder Byte für Byte
gleich. Der Test `boot_images` vergleicht die Formen (Bahn, Stück, Punkt,
Pille, Wortmarke) Byte für Byte mit den eingecheckten Bildern; die Bilder
mit Text hängen von Schriftdatei und FreeType der Maschine ab, für sie
prüft er die Kennwerte (Farbe aus dem Token, `@2x` doppelt so groß, Höhe
der Zeile). Die Abstände stehen weiter als Zahlen in `niwoe.script`
(`bar_gap` 28 und die Lage der Punkte), mit Verweis auf das Token.


- Grundfarbe `#0b0f17`, Wortmarke NIWOE (seit 21.12.2026 die Marke des
  Nutzers aus `Brand::WORDMARK`, Tinte 40 px hoch, 183 × 40 bzw. 365 × 80
  bei `@2x`, Farben für dunklen Grund). Das Bild ist auf die Tinte
  zugeschnitten und liegt in der Bildmitte; Plymouth rundet die Lage mit
  `Math.Int` ab, der Login (`wordmark::place`) ebenso, damit die Übergabe
  auch bei ungerader Breite pixelgleich ist (offscreen gerechnet, in der VM
  noch nicht nachgemessen; mit der alten Schrift-Wortmarke: Mitte der
  Tinte bei 639/400 auf 1280×800).
- Laufbalken 28 px unter der Tinte (`bar_gap`): Bahn 160×4, Textfarbe mit
  Deckung 31/255 (`bar_track_alpha`), Stück 48×4 im Akzent, läuft mit
  halber Kosinuskurve (ease-in-out) in 1,4 s (`bar_period_ms`) je Richtung
  hin und her.
- Verschlüsselter Datenträger: Passwort-Pille wie die der Sperre
  (`LockScreen`): 420×48 (`card_width` × `field_height`, Textfarbe mit
  `fill_alpha` 15/255), Fokusring 2 px mit 2 px Abstand im Akzent, Schloss
  20 px (`Symbol::Lock`, `text_dim`) 16 px vom Rand, Punkte 8 px mit 6 px
  Abstand ab 52 px, höchstens 24; 16 px unter dem Ring
  „Der Datenträger ist verschlüsselt“ (13 px, `line_size`, `text_dim`). Meldungen
  (`display-message`) und Fehler stehen in derselben Zeile; beim Start
  ohne Passwort unter dem Balken.
- Ausschalten und Neustart: Wortmarke, Balken, 24 px darunter „Wird
  ausgeschaltet“ bzw. „Wird neu gestartet“ (14 px, `body_size`,
  `text_dim`). Der Modus
  wird bei jedem Bild geprüft, `change-mode` wirkt sofort.
- Übergabe an den Login: Status `niwoe-login` (oder `quit`) blendet Balken,
  Text und Pille aus; übrig bleiben Grundfarbe und Wortmarke, das erste
  Bild des Logins. Nach `quit` zeichnet Plymouth nichts mehr, deshalb der
  Status mit 0,1 s Vorlauf im greetd-Dienst. In der VM gesehen: letztes
  Plymouth-Bild nur mit Wortmarke, danach tuigreet.
- Kein Flackern zwischen Zuständen: alle Bilder werden einmal geladen,
  Zustände schalten nur die Deckung.
- Skalierung: Ab 1800 px Bildhöhe nimmt das Thema die `@2x`-Bilder und
  verdoppelt die Abstände. Ob Plymouth 22.02 im Skript-Plugin selbst
  skaliert, ist nicht geprüft (die VM hat 1280×800).
- Mehrere Bildschirme: Plymouth legt alle Bildschirme mittig übereinander;
  die Mitte des kleinsten ist die Mitte aller. Wortmarke und Balken sind
  so auf jedem Bildschirm mittig; die `@2x`-Wahl richtet sich nach dem
  kleinsten. Nur auf echter Hardware prüfbar.
- Initramfs: dracut nimmt das Thema mit (`lsinitrd`), aber nicht das
  Text-Plugin `label.so`. Freie Meldungen (`Image.Text`) erscheinen deshalb
  erst nach dem Wechsel ins echte System; die festen Zeilen sind Bilder
  und gehen immer.

In der VM gesehen (Plymouth aus einer Root-Shell und beim echten Start):
Start, Meldungszeile, Passwortabfrage (`plymouth ask-for-password`, sieben
Zeichen ergeben sieben Punkte, das Passwort kam richtig an), Wechsel auf
Ausschalten und Neustart, Übergabe, echtes Ausschalten und echter
Neustart. Esc: Mit laufendem Plymouth aus einer Root-Shell schaltet Esc
auf die Textansicht (Konsole in der Grundfarbe) und wieder zurück. Beim
echten Start hatte ein Esc während des Splash keine sichtbare Wirkung;
Ursache nicht geklärt (zu früh, in der Initramfs, oder die Tastatur war
noch nicht da).

## Stiller Start wie Fedora

GRUB (`system/grub/`):

- Kein Menü: Nach einem guten Start wartet GRUB 1 s verdeckt
  (`timeout_style=hidden`, wie Fedora). Esc oder F4 in dieser Sekunde
  öffnet das Menü und hält es offen; in der VM beide geprüft. Umschalt
  halten (`keystatus --shift`) hatte in der VM keine Wirkung (über QMP
  gedrückt); auf echter Hardware prüfen.
- Menü von selbst nach einem fehlgeschlagenen Start: `05_niwoe` setzt bei
  jedem Start `boot_success=0` in grubenv und zeigt das Menü (10 s), wenn
  der letzte Start es nicht auf 1 gebracht hat. Der greetd-Dienst setzt es
  auf 1, sobald der Login erreicht ist. Das ist Fedoras Verfahren ohne
  Fedoras GRUB-Patches (die stecken dort in `00_header`/`10_linux`); es
  braucht nur `save_env`, also grubenv auf ext4 oder vfat, nicht auf
  btrfs, LVM, RAID oder verschlüsseltem `/boot`. Liegt `/boot` auf Btrfs
  (unverschlüsselte Installation), führt der greetd-Dienst das Kennzeichen
  deshalb in `EFI/NIWOE/grubenv` auf der EFI-Partition; bis 0.5.4 blieb das
  Menü dort nach einem gescheiterten Start verborgen. Mit BIOS statt UEFI
  gilt das weiter: Esc beim Einschalten. In der VM gesehen: ohne
  Kennzeichen Menü mit Countdown, mit Kennzeichen kein Menü. Kriterium ist
  „Login erreicht“, nicht wie bei Fedora „zwei Minuten angemeldet“.
- Keine Texte: Void-GRUB schreibt immer „Loading Linux …“ und „Loading
  initial ramdisk …“. `09_niwoe_linux` übernimmt den ersten Eintrag von
  `10_linux` ohne diese Zeilen als ersten Eintrag „NIWOE“; die Einträge von
  Void bleiben im Menü. Schwarz-auf-schwarz (`color_normal`) wirkt am
  EFI-Textterminal nicht, verworfen. „Booting `NIWOE'“ erscheint nur, wenn
  der Eintrag aus dem Menü gewählt wird.
- Kein Moduswechsel: `GRUB_TERMINAL_OUTPUT=console` (GRUB setzt keinen
  eigenen Grafikmodus), `GRUB_GFXPAYLOAD_LINUX=keep`.
  Der Modus der Firmware kann grob sein (24.12.2026, Rechner des Nutzers mit
  NVIDIA: Startbild und Passwortfrage grob, weil der Treiber erst danach
  lädt). `gfxpayload` ändert daran unter UEFI mit GRUB 2.12 nichts (in der VM
  geprüft: 640×480 blieb). Es hilft `video=efifb:BREITExHÖHE`: der Kernel
  stellt den Modus selbst ein, bevor das erste Bild kommt; unbekannte Modi
  lassen alles, wie es ist. niwoe-os trägt die Auflösung bei der Installation
  und beim Klonen ein. Auf der echten Hardware gesehen: 3840×2160.
- Kernel-Befehlszeile mit Begründung je Option in `niwoe.cfg`: `quiet
  loglevel=3 splash rd.udev.log_level=3 udev.log_level=3
  vt.global_cursor_default=0` und `vt.default_red/grn/blu`, das die
  Konsolenfarbe 0 (Hintergrund) auf `#0b0f17` setzt. Damit hat jede
  Textkonsole (auch tuigreet und die Textansicht von Plymouth) die
  Grundfarbe, und ein kurzer Blick auf die Konsole fällt nicht auf.
  `plymouth.ignore-serial-consoles` ist nicht nötig (keine `console=` in
  der Befehlszeile).

runit:

- Stufe 1 und 2: Plymouth läuft aus der Initramfs, die Konsole ist im
  Grafikmodus; „Welcome to Void!“ und die Meldungen der core-services
  sind in den Bildfolgen nicht zu sehen.
- Stufe 3: `shutdown.d/05-niwoe-splash.sh` löscht VT 1, stoppt
  `niwoe-greetd` (und damit die Sitzung), löscht VT 1 noch einmal (der
  sterbende Greeter schreibt sonst „error: i/o error“ hin, in der VM
  gesehen) und startet Plymouth im Modus `shutdown` oder `reboot`
  (Neustart, wenn der Besitzer `/etc/runit/reboot` ausführen darf;
  gelesen werden die Rechte mit `stat`, nicht mit `[ -x ]`: `/run` ist
  `noexec`, `access(2)` sagt dort immer nein, und bis zum 21.12.2026
  zeigte deshalb jeder Neustart „Wird ausgeschaltet“). Die Meldungen von
  `10-sv-stop.sh` und den folgenden Skripten liegen hinter dem Splash.
- Fehlgeschlagener Start: siehe „Kein root ohne Passwort beim Start“.

## Kein root ohne Passwort beim Start

Drei Stellen gaben jedem an der Tastatur eine root-Shell. Alle drei schließt
das Paket `niwoe-boot`, auch auf schon installierten Systemen (sein
INSTALL-Skript erneuert einmal Initramfs und `grub.cfg`):

- **Stufe 1 von runit:** Scheitert ein core-service (fsck, mount), öffnet
  runit-void `/bin/sh`. `core-services/00-niwoe-emergency.sh` ersetzt die
  Funktion durch `/usr/libexec/niwoe-emergency`: anmelden (`login`, danach
  `sudo`), neu starten, ausschalten, weiter starten. Sie gilt auch vor einem
  alten Eintrag in `/etc/rc.conf`. `sulogin` hilft nicht, root ist gesperrt.
- **Initramfs:** Lässt sich die Systemplatte nicht öffnen, startet dracut eine
  Shell. Das dracut-Modul `90niwoe-boot` setzt `rd.shell=0` und zeigt eine
  Meldung mit „neu starten“ und „ausschalten“. Repariert wird dann vom Stick.
- **GRUB:** Mit `e` oder `c` kam man über `init=/bin/sh` zu root, ganz ohne
  Fehler. `01_niwoe_lock` sperrt beides; alle Einträge starten weiter ohne
  Passwort. Eigene Einträge (`40_custom`) brauchen `--unrestricted`.

Grenze: Wer von einem anderen Datenträger startet oder die Platte ausbaut,
liest eine unverschlüsselte Platte trotzdem. Dagegen hilft nur die
Verschlüsselung (im Installer wählbar). Ein wiederhergestellter
Snapshot von vor 0.5.9 bringt Stufe 1 im alten Zustand zurück.

Tests: `packaging/test-emergency.sh` (Menü mit Ersatzprogrammen).

## Bildfolgen (VM, 20.12.2026)

Über einen zusätzlichen VNC-Ausgang der VM (127.0.0.1:5977) alle 100 ms
ein Bild; `screendump` von QEMU liefert mit virtio-gpu-gl nach dem Start
des Kernels nur „no surface“. Jedes Bild mit Text, Cursor, Moduswechsel
oder fremdem Bild:

Vorher, Kaltstart: QEMU-Hinweis „Display output is not active“, OVMF-Zeilen
„BdsDxe: loading/starting Boot0005“, GRUB-Menü 5 s, „Booting `Void'“,
„Loading Linux …“, „Loading initial ramdisk …“, TianoCore-Logo, Kreis von
`spinner`, ein schwarzes Bild, tuigreet auf schwarz. Vorher, Neustart vom
Login aus: runit-Meldungen über tuigreet, keine Splash.

Nachher, Kaltstart bis Login (6,8 s): QEMU-Hinweis, schwarz,
TianoCore-Logo mit den zwei OVMF-Zeilen (Firmware, 2 s inkl. GRUB-Sekunde),
Logo allein (Kernel), Splash, Wortmarke allein (Übergabe), tuigreet in der
Grundfarbe. Kein GRUB-Text, kein Kernel- oder runit-Text, kein Cursor.

Nachher, Neustart aus der Sitzung: ein schwarzes Bild (Moduswechsel
1920×1080 → 1280×800, weil die VM in Sitzung und Konsole verschiedene Modi
hat), ein leeres Bild in der Grundfarbe (0,1 bis 0,5 s), Splash „Wird neu
gestartet“, leeres Bild in der Grundfarbe, Reset der VM; dann wie
Kaltstart. In zwei von vier Starts lag zwischen Wortmarke und tuigreet
ein schwarzes Bild (100 ms), in zweien nicht.

Nachher, Ausschalten aus der Sitzung: schwarzes Bild (Moduswechsel), leere
Grundfarbe, Splash „Wird ausgeschaltet“, leere Grundfarbe, aus.

Messwerte: `docs/messwerte.md`, Abschnitt „Boot und Ausschalten“.

## Was nur echte Hardware zeigt

- Übergang von der Firmware: Logo des Herstellers (BGRT) und ob der Kernel
  den Modus der Firmware ohne Flackern übernimmt (in der VM: 1280×800 von
  OVMF, Wechsel von efifb auf virtio-gpu ohne sichtbares Flackern).
- Ob der Modus der Sitzung dem der Konsole gleicht (dann entfallen die
  schwarzen Bilder bei Ausschalten und Übergabe).
- Mehrere Bildschirme und Hi-DPI (`@2x`).
- Umschalt halten im GRUB, Esc im Splash beim echten Start.
- Passwortabfrage einer verschlüsselten Platte im echten Ablauf (dracut
  `crypt`).

## Rückweg in der VM

Sicherung der ganzen VM vor allen Änderungen an GRUB und Initramfs (VM
ausgeschaltet, kopiert): `~/VMs/sicherung/niwoe-void.vor-boot.qcow2`,
`niwoe-void_VARS.vor-boot.qcow2` (NVRAM), `niwoe-void.vor-boot.xml`
(Domäne ohne VNC). Einzelne Dateien in der VM: `/etc/default/grub.vor-boot`,
`/boot/grub/grub.cfg.vor-boot`, `/boot/grub/grubenv.vor-boot`,
`/boot/initramfs-6.18.68_1.img.vor-boot`,
`/etc/plymouth/plymouthd.conf.vor-boot`, `/etc/sv/niwoe-greetd/run.vor-boot`,
`/etc/rc.conf.vor-boot`, `/usr/local/bin/niwoe-session.vor-auslieferung`,
`~/.config/niri/config.kdl.vor-auslieferung`,
`/etc/greetd/config.toml.vor-niri-greeter`. Neu: `/etc/grub.d/05_niwoe`,
`/etc/grub.d/09_niwoe_linux`, `/etc/runit/shutdown.d/05-niwoe-splash.sh`,
`/etc/niwoe/`, `/usr/share/plymouth/themes/niwoe/`.

Startet die VM nicht: Esc beim Start, im Menü „Void GNU/Linux“ wählen
(geprüft: bootet mit Texten). Sonst die Sicherung zurückkopieren.

## Herunterfahren hängt nach Suspend (nur VM, 19.12.2026)

Gemessen mit einer Spur von runit-Stufe 3 auf der seriellen Konsole
(`ttyS0`, Skripte in `shutdown.d` mit `set -x`, `ps` und `dmesg -W`, nur
für den Test, wieder entfernt):

- Ohne Suspend: vier Neustarts aus laufender (auch gesperrter) Sitzung, je
  rund 3 s für Stufe 3, kein Hänger. Punkt 9 in `STAND.md` war so nicht
  nachzustellen.
- Nach einem s2idle-Suspend mit einem Client, der beim Aufwachen zeichnet,
  hängt die VM jedes Mal (6 von 6): ein `commit_work` von DRM wartet in
  `dma_fence_wait` auf einen Zaun von virtio-gpu (virgl), der nie kommt.
  Das Bild steht still, niri hängt in `drm_mode_rmfb`, und beim
  Herunterfahren hängen `elogind`, `agetty` und runit selbst (PID 1) an
  `console_lock`/`tty_open`. Danach hilft nur ein Reset.
- Auslöser ist jedes Zeichnen über den Suspend hinweg, nicht NIWOE: foot
  mit einer Schleife, die alle 50 ms schreibt, hängt die VM genauso ohne
  Shell und ohne Sperre. Shell und Sperre lösen es nur aus, weil ihre Uhr
  beim Aufwachen neu zeichnet (der Minuten-Timer mit
  `TFD_TIMER_CANCEL_ON_SET` meldet den Zeitsprung, wie gewollt). Ohne
  zeichnenden Client (nur niri, swaylock mit fester Farbe) kein Hänger.

Abhilfe in der VM: Suspend abschalten,
`/etc/elogind/sleep.conf.d/niwoe-vm.conf`:

```ini
[Sleep]
AllowSuspend=no
AllowHibernation=no
AllowSuspendThenHibernate=no
AllowHybridSleep=no
```

Gilt ab dem nächsten Start (elogind nicht im laufenden Betrieb neu starten,
siehe `STAND.md`, Punkt 7). Sperre vor dem Suspend lässt sich in der VM
dann nicht mehr prüfen; das gehört auf echte Hardware. Für einen einzelnen
Suspend-Test die Datei umbenennen und nach dem Test neu starten, wobei der
Neustart danach den Reset braucht. Nicht für `niwoe-os` übernehmen: auf
echter Hardware ist Suspend gewollt.

## Ältere Sicherungen in der VM

`/etc/greetd/config.toml.orig`, `/etc/default/grub.vor-greetd`,
`/etc/sv/agetty-tty1/conf.mit-autologin` (der alte Autologin). Zurück zum
Stand vor greetd: Link `niwoe-greetd` aus `/var/service` entfernen, Link auf
`agetty-tty1` setzen, Autologin-`conf` zurückkopieren.

## Folgen für die Testwerkzeuge

Nach einem Neustart der VM steht `niwoe-greeter` da. Der zuletzt
angemeldete Benutzer ist vorbelegt, es reicht das Passwort (Tastatur
sofort im Feld, `vmtest4/typepass.sh`-Weg über QMP geht). `tools/vm/zyklen.sh` setzt eine
laufende Sitzung voraus und liest `~/shell.log`; das ist in der VM jetzt
ein Link auf `~/.local/state/niwoe/shell.log`.

## Offene Punkte

- Plymouth bekommt in der Initramfs kein `label.so` (freie Meldungen erst
  nach dem Wechsel ins System).
- `boot_success` wird beim Erreichen des Logins gesetzt, nicht nach einer
  Anmeldung.
- Zwischen dem letzten Plymouth-Bild und dem ersten Bild des Logins kann
  das niri des Logins ein Bild Grundfarbe ohne Wortmarke zeigen (früher
  gemessen unter 100 ms, in der Folge vom 20.12.2026 nicht erfasst). Das
  liegt an niri: Es zeichnet, sobald es den Bildschirm hat, und kann nicht
  auf das erste Bild eines Clients warten; der Login ist ein Client dieses
  niri und kann nicht früher zeichnen. Plymouth länger zu halten geht
  nicht, denn niri braucht den Bildschirm (DRM-Master), den Plymouth erst
  mit `plymouth deactivate` freigibt. Mit Bordmitteln nicht vermeidbar;
  bleibt so.
- Nach dem Abmelden beginnt der Login jetzt in der Grundfarbe seines
  Modus (`look.kdl`, siehe oben). In der VM nicht gesehen: Beide Benutzer
  haben den dunklen Modus, und die Sitzung des Nutzers durfte nicht
  beendet werden; geprüft sind die Datei nach einem Start (Grundfarbe des
  Boots) und die Unit-Tests für den hellen Fall.

Erledigt am 20.12.2026: Fokusrahmen folgt dem Modus
(`generated/appearance.kdl`), Sperre tippt keine Kürzel mehr, Sperre und
Login in Inter (Uhr Inter Light), Boot-Zeilen aus dem Token.
