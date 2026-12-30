# Login und Boot

Stand 30.12.2026, für Arch (systemd, GRUB, dracut). Die Dateien liegen unter
`system/`, die Pakete `niwoe-shell`, `niwoe-greeter`, `niwoe-boot` und
`niwoe-pkgd` bringen sie an ihren Platz ([pakete.md](pakete.md)). Hier steht,
was wohin gehört und warum.

In VMs geprüft (30.12.2026): Start mit GRUB und UEFI, unverschlüsselt und
verschlüsselt, Kernel-Update, Rückkehr zu einem Snapshot über das Startmenü,
Hinweis nach gescheitertem Start ohne root-Shell. Auf echter Hardware nicht.
Beobachtungen und Messungen mit älterem Datum stammen von vor dem Umzug auf
Arch und sind dort nicht wiederholt.

## Pakete

`greetd`, `greetd-tuigreet`, `plymouth`, `grub`, `dracut`, `inter-font`, alle
aus core und extra. Für die Helligkeits- und Medientasten der niri-Vorlage
zusätzlich `brightnessctl` und `playerctl`, als Terminal `kitty` mit
`ttf-nerd-fonts-symbols` (siehe `system/niri/README.md`).

## Was in `system/` liegt und wohin es gehört

| Datei im Repo | Ziel | Zweck |
|---|---|---|
| `system/niri/config.kdl` | `/etc/niwoe/niri/config.kdl` | Vorlage der Sitzung, siehe `system/niri/README.md` |
| `system/niri/greeter.kdl` | `/etc/niwoe/niri/greeter.kdl` | niri für den Login |
| – (vom Installer) | `/etc/niwoe/niri/keyboard.kdl` | Tastaturbelegung des Systems für den Login |
| – (optional) | `/etc/niwoe/niri/outputs.kdl` | Bildschirmmodus des Logins, nur wo der bevorzugte nicht passt (Test-VM) |
| – (Paket) | `/var/lib/niwoe/appearance/` 1777 root:root | Modus, Form der Ecken und unscharfes Bild je Benutzer für den Login |
| – (Paket) | `/var/cache/niwoe-greeter/` 0700 `greeter` | letzter Benutzer, Kennung des letzten Starts, `look.kdl` (Grundfarbe des Login-niri) |
| `system/session/niwoe-session` | `/usr/bin/niwoe-session` | Sitzungsstart, kopiert beim ersten Start die Vorlage |
| `system/session/niwoe-greeter-session` | `/usr/bin/niwoe-greeter-session` | startet niri für den Login nur mit gültiger Konfiguration; sonst, und nach drei Starts in einer Minute, die Textanmeldung (tuigreet) |
| `system/plymouth/niwoe/` | `/usr/share/plymouth/themes/niwoe/` | Plymouth-Thema (Skript und PNGs) |
| `system/plymouth/plymouthd.conf` | `/etc/plymouth/plymouthd.conf` | Thema `niwoe`, `ShowDelay=0` |
| `niwoe_scene::boot_images` | – | zeichnet die PNGs aus den Tokens (`cargo run -p niwoe-scene --example plymouth-images`, mit `inter-font`) |
| `system/grub/niwoe.cfg` | Zeilen in `/etc/default/grub` | stiller Start, Kernel-Befehlszeile |
| `system/grub/05_niwoe` | `/etc/grub.d/05_niwoe` | Menü verdeckt, nach fehlgeschlagenem Start sichtbar |
| `system/grub/09_niwoe_linux` | `/etc/grub.d/09_niwoe_linux` | Standard-Eintrag „NIWOE“ ohne GRUB-Texte |
| `system/grub/01_niwoe_lock` | `/etc/grub.d/01_niwoe_lock` | Einträge ändern und GRUB-Konsole gesperrt |
| `system/grub/42_niwoe_snapshots` | `/etc/grub.d/42_niwoe_snapshots` | Snapshots im Startmenü ([update-dienst.md](update-dienst.md)) |
| `system/greetd/config.toml` | `/etc/niwoe/greetd/config.toml` | greetd startet den Login auf VT 1 |
| `system/greetd/niwoe-greetd` | `/etc/pam.d/niwoe-greetd` | PAM wie greetd, dazu öffnet das Passwort den Schlüsselbund |
| `system/systemd/niwoe-greetd.service` | `/usr/lib/systemd/system/` | Dienst des Logins |
| `system/systemd/niwoe-boot-success.service`, `niwoe-boot-success` | `/usr/lib/systemd/system/`, `/usr/libexec/` | merkt für GRUB, dass der Start den Login erreicht hat |
| `system/systemd/niwoe-greeter.conf` | `/usr/lib/tmpfiles.d/` | legt die beiden Verzeichnisse des Logins an |
| `system/systemd/niwoe-session.target` | `/usr/lib/systemd/user/` | der laufende Desktop als Ziel der Benutzerdienste |
| `system/systemd/80-niwoe.preset` | `/usr/lib/systemd/system-preset/` | welche Dienste laufen ([pakete.md](pakete.md), „Dienste“) |
| `system/systemd/10-niwoe-resolved.conf` | `/usr/lib/systemd/resolved.conf.d/` | systemd-resolved lauscht nicht auf mDNS und LLMNR, das macht avahi |
| `system/kernel/niwoe-kernel` und zwei Hooks | `/usr/bin/`, `/usr/share/libalpm/hooks/` | Kernel und Initramfs nach `/boot` |
| `system/dracut/90niwoe-boot/` | `/usr/lib/dracut/modules.d/` | keine Shell im Initramfs |

Keine Datei überschreibt eine Datei eines fremden Pakets. `/etc/default/grub`
(`grub`) und `/etc/plymouth/plymouthd.conf` (`plymouth`) setzt der Installer;
Vorlagen dafür liegen in `/usr/share/niwoe/boot/`.

## Reihenfolge beim Einrichten

So macht es der Installer; von Hand nur nötig, wenn man NIWOE auf ein
vorhandenes Arch setzt.

1. Pakete installieren, `/etc/niwoe/niri/keyboard.kdl` schreiben.
2. `/usr/share/niwoe/boot/plymouthd.conf` nach `/etc/plymouth/`, die Zeilen
   aus `/usr/share/niwoe/boot/grub-default.cfg` in `/etc/default/grub`.
3. `systemctl preset-all`: schaltet die Dienste nach `80-niwoe.preset`.
4. `niwoe-kernel --alle` (Kernel und Initramfs nach `/boot`; das Thema muss
   darin sein: `lsinitrd | grep themes/niwoe`), dann `grub-mkconfig -o
   /boot/grub/grub.cfg`.
5. `grub-editenv /boot/grub/grubenv set boot_success=1`, sonst kommt beim
   ersten Start das Menü.

## Sitzung starten: `niwoe-session`

Ohne Argument startet es niri, mit `niwoe` den eigenen Kompositor (Paket `niwoe-compositor`). Ist das Paket da, zeigt
der Login unten neben der Tastatur, was startet; Klick oder `←`/`→` wechselt. Voreingestellt ist der eigene Kompositor, die Wahl jedes
Benutzers steht in `/var/cache/niwoe-greeter/session-<name>`. Protokolle: `niri.log` und `compositor.log`.
Startet der eigene Kompositor nicht (Code 3, oder ein Fehler in den ersten zehn Sekunden), macht `niwoe-session` mit niri
weiter und setzt `NIWOE_FALLBACK=1`; die Shell meldet es. War der Bildschirm in dieser Sitzung schon einmal gesperrt,
kommt immer der Login: niri würde ohne Sperre starten. Tests: `packaging/test-session.sh`.

`niwoe-session` kopiert `/etc/niwoe/niri/config.kdl` nach
`~/.config/niri/config.kdl`, wenn dort weder Datei noch Link liegt. Eine
Kopie, die der Benutzer nicht geändert hat, folgt einer neuen Vorlage
(`config.sums`); eine geänderte bleibt. Dasselbe gilt für kitty. Neben den
Protokollen oben liegen in `~/.local/state/niwoe/` auch `shell.log` und
`polkit.log`.

**Unter systemd** hat jeder Benutzer schon einen Sitzungsbus, den nimmt
`niwoe-session` (sonst `dbus-run-session`). Die Shell startet beim Hochkommen
`niwoe-session.target`; es hängt an `graphical-session.target`, auf das
Portale und andere Benutzerdienste warten. Endet die Sitzung, stoppt
`niwoe-session` dieses Ziel, räumt `WAYLAND_DISPLAY` und Verwandte aus der
Umgebung von systemd und beendet die Programme aus den Autostart-Ordnern
(erkannt an `NIWOE_AUTOSTART`). Was der Benutzer selbst gestartet hat, bleibt.

## greetd: `/etc/niwoe/greetd/config.toml`

```toml
[general]
service = "niwoe-greetd"

[terminal]
vt = 1

[default_session]
command = "niwoe-greeter-session"
user = "greeter"
```

Eine eigene Datei, damit die von greetd unberührt bleibt; der Dienst
`niwoe-greetd` startet greetd damit. Kein `[initial_session]` (keine
automatische Anmeldung). `getty@tty1` ist aus, weil greetd VT 1 nutzt; auf den
anderen Konsolen (Strg+Alt+F2 …) gibt es weiter eine Textanmeldung.
systemd-logind verwaltet den Seat.

Zurück zu tuigreet (bleibt als Notlösung installiert): die Zeile `command`
ersetzen durch

```toml
command = "tuigreet --time --remember --remember-user-session --cmd niwoe-session"
```

und `systemctl restart niwoe-greetd`. Das beendet eine laufende Sitzung. Das
Passwort bleibt ganz verdeckt (kein `--asterisks`, das die Länge zeigt).

## Login unter niri (`greeter.kdl`)

`niwoe-greeter-session` prüft `greeter.kdl` mit `niri validate` und startet
dann `niri -c /etc/niwoe/niri/greeter.kdl` als Benutzer `greeter`. `greeter.kdl`: keine Kürzel, keine
Kürzel-Übersicht, kein X11, keine heiße Ecke, kein Rahmen, keine
Animationen, Hintergrund `#0b0f17`, Zeiger Breeze (`breeze_cursors`) 24, Belegung aus
`keyboard.kdl`, Ein/Aus-Taste bleibt bei systemd-logind, `niwoe-greeter` per
`spawn-sh-at-startup "niwoe-greeter; exec niri msg action quit
--skip-confirmation"` (endet der Greeter, auch durch einen Absturz, endet
niri). niri hat keine Leerlauf- oder DPMS-Abschaltung von sich aus.

- greetd → niri als `greeter` → Greeter → Anmeldung → Greeter endet →
  niri endet → Benutzersitzung startet. Vor dem Hintergrundbild zeigt niri
  seine Grundfarbe; deshalb setzt die Vorlage `background-color "#0b0f17"`.
- Rechte: `greeter` bekommt das DRM-Gerät über logind ohne weitere Rechte.
  Die Sitzung hat `Class=greeter` und ist eine aktive lokale Sitzung
  (Grundlage für `allow_active` von polkit bei Neustart und Ausschalten).
- `XDG_RUNTIME_DIR` (`/run/user/UID`) legt logind an. Das Log von niri
  schreibt `niwoe-greeter-session` dorthin (`niri-greeter.log`), nie auf
  die Konsole.
- greetd wartet nach `start_session`, bis der Greeter-Befehl (niri) endet,
  und startet erst dann die Sitzung. Beendet sich niri nicht, beendet greetd
  es nach rund 5 s selbst; der Greeter muss niri also selbst beenden. Er tut
  es mit SIGKILL statt `quit`: niri stellt sonst zuletzt die Bildschirme
  wieder her, mit NVIDIA 3 s Schwarz (`end_compositor`).
- `GREETD_SOCK` kommt von greetd in die Umgebung von niri und von dort an
  alle Kinder; `NIRI_SOCKET` setzt niri für seine Kinder.
- Sicherheit: Super+T, Super+D, Super+Eingabe, Super+Alt+L,
  Super+Umschalt+/ und Strg+Alt+Entf starten im Login nichts (20.12.2026
  gezählt: danach dieselben Prozesse von `greeter`). Stolperstein: Lässt sich die
  Konfiguration nicht lesen, läuft niri trotzdem weiter, mit seiner
  eingebauten Vorgabe samt Kürzeln für Programme. Deshalb prüft
  `niwoe-greeter-session` vorher mit `niri validate`.
- Strg+Alt+F1…F12 bleibt (eingebaut in niri).

## Der eigene Login `niwoe-greeter`

### Einrichten

Das Paket `niwoe-greeter` bringt alles mit. `/var/cache/niwoe-greeter` (0700
`greeter`: letzter Benutzer `last-user`, Kennung des Starts `boot-id`) und
`/var/lib/niwoe/appearance` (1777 root: Modus und Bild je Benutzer, siehe
unten) legt systemd-tmpfiles an.

Optional `/etc/niwoe/config.toml` mit `[general] theme` und
`[wallpaper] path`/`mode`: der Modus des Systems für Benutzer ohne eigene
Angabe (Vorgabe dunkel mit dem Bild des Themes).

`GREETD_SOCK` setzt greetd, `NIRI_SOCKET` niri. Die Sitzung nach der
Anmeldung ist `niwoe-session` (`--session` oder `NIWOE_GREETER_SESSION`
ändert das).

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
  einmal.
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
  (`include optional=true`, späteres gewinnt). Nach einem Start (neue `boot-id`) ist das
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

Übergabe: `niwoe-greetd` wartet auf `plymouth-quit-wait.service`. Plymouths
eigene Unit `plymouth-quit.service` beendet das Startbild; das Thema blendet
beim Beenden alles bis auf Grundfarbe und Wortmarke aus, das erste Bild des
Logins sieht genauso aus. Wie lange dazwischen die leere Konsole (in der
Grundfarbe) oder Schwarz zu sehen ist, ist auf Arch nicht gemessen.

### Verhalten, in der VM gesehen (20.12.2026)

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

## Dienst `niwoe-greetd`

`system/systemd/niwoe-greetd.service`. Eigene Unit statt `greetd.service`,
damit die von greetd bleibt, wie ihr Paket sie bringt. Sie startet nach
`systemd-logind`, `systemd-user-sessions` und Plymouth, verdrängt
`getty@tty1` und heißt auch `display-manager.service`; darüber zieht
`graphical.target` sie herein. Endet greetd, startet systemd es nach einer
Sekunde neu. Dass ein Login, der nicht hochkommt, nicht endlos den Schirm
nimmt, verhindert `niwoe-greeter-session` (nach drei Starts in einer Minute
die Textanmeldung).

`niwoe-boot-success.service` läuft einmal, sobald `niwoe-greetd` läuft, und
setzt `boot_success=1` in `/boot/grub/grubenv`. Liegt `/boot` auf Btrfs, kann
GRUB dort nicht schreiben; dann steht das Kennzeichen zusätzlich in
`EFI/NIWOE/grubenv` auf der EFI-Partition.

## Plymouth-Thema `niwoe`

Skript-Thema für Plymouth. Die Bilder zeichnet
`niwoe_scene::boot_images` aus den Tokens (`Boot`, `Palette::DARK`,
`LockScreen`, `Typography`, `Brand`) mit den Zeichenwegen des Logins: die
Wortmarke mit `wordmark::render` wie im Boot-Bild des Logins, die Pille wie
die der Sperre, die Zeilen in der UI-Schrift. Neu zeichnen:

```sh
# Formen und Wortmarke, ohne Schrift, auf jeder Maschine gleich
cargo run --release -p niwoe-scene --example plymouth-images -- --shapes
# alles; braucht das Paket inter-font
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
- Übergabe an den Login: `quit` (oder der Status `niwoe-login`) blendet
  Balken, Text und Pille aus; übrig bleiben Grundfarbe und Wortmarke, das
  erste Bild des Logins.
- Kein Flackern zwischen Zuständen: alle Bilder werden einmal geladen,
  Zustände schalten nur die Deckung.
- Skalierung: Ab 1800 px Bildhöhe nimmt das Thema die `@2x`-Bilder und
  verdoppelt die Abstände. Ob Plymouth im Skript-Plugin selbst
  skaliert, ist nicht geprüft.
- Mehrere Bildschirme: Plymouth legt alle Bildschirme mittig übereinander;
  die Mitte des kleinsten ist die Mitte aller. Wortmarke und Balken sind
  so auf jedem Bildschirm mittig; die `@2x`-Wahl richtet sich nach dem
  kleinsten. Nur auf echter Hardware prüfbar.
- Initramfs: dracut nimmt das Thema mit (`lsinitrd`). Die festen Zeilen
  sind Bilder und brauchen kein Text-Plugin von Plymouth, freie Meldungen
  (`Image.Text`) schon.

Beim Ausschalten und Neustarten starten Plymouths eigene Units
(`plymouth-poweroff`, `plymouth-reboot`) das Startbild; NIWOE bringt dafür
nichts mit.

## Stiller Start wie Fedora

GRUB (`system/grub/`):

- Kein Menü: Nach einem guten Start wartet GRUB 1 s verdeckt
  (`timeout_style=hidden`, wie Fedora). Esc oder F4 in dieser Sekunde
  öffnet das Menü und hält es offen; in der VM beide geprüft. Umschalt
  halten (`keystatus --shift`) hatte in der VM keine Wirkung (über QMP
  gedrückt); auf echter Hardware prüfen.
- Menü von selbst nach einem fehlgeschlagenen Start: `05_niwoe` setzt bei
  jedem Start `boot_success=0` in grubenv und zeigt das Menü (10 s), wenn
  der letzte Start es nicht auf 1 gebracht hat. `niwoe-boot-success` setzt es
  auf 1, sobald der Login erreicht ist. Das ist Fedoras Verfahren ohne
  Fedoras GRUB-Patches (die stecken dort in `00_header`/`10_linux`); es
  braucht nur `save_env`, also grubenv auf ext4 oder vfat, nicht auf
  btrfs, LVM, RAID oder verschlüsseltem `/boot`. Liegt `/boot` auf Btrfs
  (unverschlüsselte Installation), steht das Kennzeichen deshalb in
  `EFI/NIWOE/grubenv` auf der EFI-Partition. Mit BIOS statt UEFI bleibt das
  Menü dort verborgen: Esc beim Einschalten. Kriterium ist
  „Login erreicht“, nicht wie bei Fedora „zwei Minuten angemeldet“.
- Keine Texte: GRUB schreibt immer „Loading Linux …“ und „Loading
  initial ramdisk …“. `09_niwoe_linux` übernimmt den ersten Eintrag von
  `10_linux` ohne diese Zeilen als ersten Eintrag „NIWOE“; die Einträge von
  `10_linux` bleiben im Menü. Schwarz-auf-schwarz (`color_normal`) wirkt am
  EFI-Textterminal nicht, verworfen. „Booting `NIWOE'“ erscheint nur, wenn
  der Eintrag aus dem Menü gewählt wird.
- Kein Wiederherstellungsmodus und keine Einträge für Netzstart oder
  EFI-Shell (`GRUB_DISABLE_RECOVERY`, `GRUB_DISABLE_BOOTNEXT`).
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
  Textkonsole (auch tuigreet) die
  Grundfarbe, und ein kurzer Blick auf die Konsole fällt nicht auf.
  `plymouth.ignore-serial-consoles` ist nicht nötig (keine `console=` in
  der Befehlszeile).

## Kernel in /boot

Archs Pakete kennen je Kernel nur einen Namen (`vmlinuz-linux`) und legen die
Datei nicht selbst nach `/boot`. Bei NIWOE macht das `niwoe-kernel` (Paket
`niwoe-boot`): jeder Kernel unter seiner Fassung, `vmlinuz-FASSUNG` und
`initramfs-FASSUNG.img` von dracut. So unterscheiden GRUB, `niwoe-rollback`
und die Snapshots die Kernel, und ein neuer überschreibt nie den laufenden.

- pacman ruft es über zwei Hooks: `90-niwoe-kernel`, wenn ein Kernel kommt
  oder geht; `91-niwoe-initramfs` mit `--alle`, wenn sich etwas ändert, woraus
  das Initramfs besteht (dracut, systemd, cryptsetup, Microcode, Firmware,
  Plymouth, `niwoe-boot` …). Danach schreibt es `grub.cfg` neu.
- Die Hooks des Pakets `dracut` sind mit Links auf `/dev/null` in
  `/etc/pacman.d/hooks/` abgeschaltet; sie schrieben `vmlinuz-linux`.
- Kernel und Initramfs ersetzen die alten Dateien erst, wenn beide ganz da
  sind. Misslingt das, bleiben auch die alten Kernel, und der Paketdienst
  meldet `kernel-not-ready`.
- Ein Kernel, dessen Paket weg ist, verlässt `/boot`, nie aber der letzte.
  Gehört `/boot` zum System (Btrfs), hat jeder Snapshot seine eigene Kopie.
  Verschlüsselte Systeme haben ein eigenes `/boot`: Dort wandert der alte
  Kernel nach `/boot/niwoe-alt/FASSUNG` und bleibt, solange ein Snapshot
  seine Module hat. Aufgeräumt wird mit `niwoe-rollback --startmenue`.
- Die Module des laufenden Kernels bleiben bis zum Neustart
  (`kernel-modules-hook`, aufgeräumt von `linux-modules-cleanup.service`).

## Kein root ohne Passwort beim Start

- **Initramfs:** Lässt sich die Systemplatte nicht öffnen, startete dracut
  sonst eine root-Shell. Das dracut-Modul `90niwoe-boot` setzt `rd.shell=0`
  und zeigt eine Meldung mit „neu starten“ und „ausschalten“, deutsch oder
  englisch nach `/etc/locale.conf`. Repariert wird dann vom Stick.
- **GRUB:** Mit `e` oder `c` käme man über `init=/bin/sh` zu root, ganz ohne
  Fehler. `01_niwoe_lock` sperrt beides; alle Einträge starten weiter ohne
  Passwort. Eigene Einträge (`40_custom`) brauchen `--unrestricted`.
- **Laufendes System:** root hat kein Passwort (der Installer sperrt das
  Konto), Verwaltung geht über `sudo`. systemds Notfall-Shell verlangt das
  Passwort von root und öffnet sich deshalb nicht.

Grenze: Wer von einem anderen Datenträger startet oder die Platte ausbaut,
liest eine unverschlüsselte Platte trotzdem. Dagegen hilft nur die
Verschlüsselung (im Installer wählbar).

Messwerte von vor dem Umzug: `docs/messwerte.md`, Abschnitt „Boot und
Ausschalten“.

## Was nur echte Hardware zeigt

- Übergang von der Firmware: Logo des Herstellers (BGRT) und ob der Kernel
  den Modus der Firmware ohne Flackern übernimmt.
- Ob der Modus der Sitzung dem der Konsole gleicht (dann entfallen die
  schwarzen Bilder bei Ausschalten und Übergabe).
- Mehrere Bildschirme und Hi-DPI (`@2x`).
- Umschalt halten im GRUB, Esc im Splash beim echten Start.

## Herunterfahren hängt nach Suspend (nur VM, 19.12.2026)

- Nach einem s2idle-Suspend mit einem Client, der beim Aufwachen zeichnet,
  hängt die VM jedes Mal (6 von 6): ein `commit_work` von DRM wartet in
  `dma_fence_wait` auf einen Zaun von virtio-gpu (virgl), der nie kommt.
  Das Bild steht still, das Herunterfahren hängt, danach hilft nur ein Reset.
- Auslöser ist jedes Zeichnen über den Suspend hinweg, nicht NIWOE: foot
  mit einer Schleife, die alle 50 ms schreibt, hängt die VM genauso ohne
  Shell und ohne Sperre. Shell und Sperre lösen es nur aus, weil ihre Uhr
  beim Aufwachen neu zeichnet (der Minuten-Timer mit
  `TFD_TIMER_CANCEL_ON_SET` meldet den Zeitsprung, wie gewollt). Ohne
  zeichnenden Client (nur niri, swaylock mit fester Farbe) kein Hänger.

Abhilfe in der VM: Suspend abschalten,
`/etc/systemd/sleep.conf.d/niwoe-vm.conf`:

```ini
[Sleep]
AllowSuspend=no
AllowHibernation=no
AllowSuspendThenHibernate=no
AllowHybridSleep=no
```

Gilt ab dem nächsten Start. Die Sperre vor dem Suspend lässt sich in der VM
dann nicht prüfen; das gehört auf echte Hardware, und dort ist Suspend
gewollt.

## Folgen für die Testwerkzeuge

Nach einem Neustart der VM steht `niwoe-greeter` da. Der zuletzt
angemeldete Benutzer ist vorbelegt, es reicht das Passwort (Tastatur
sofort im Feld, `vmtest4/typepass.sh`-Weg über QMP geht). `tools/vm/zyklen.sh` setzt eine
laufende Sitzung voraus und liest `~/shell.log`, einen Link auf
`~/.local/state/niwoe/shell.log`.

## Offene Punkte

- `boot_success` wird gesetzt, sobald der Dienst des Logins läuft, nicht erst
  mit seinem ersten Bild oder nach einer Anmeldung.
- Zwischen dem letzten Plymouth-Bild und dem ersten Bild des Logins kann
  das niri des Logins ein Bild Grundfarbe ohne Wortmarke zeigen. niri
  zeichnet, sobald es den Bildschirm hat, und kann nicht auf das erste Bild
  eines Clients warten. Mit Bordmitteln nicht vermeidbar; bleibt so.
