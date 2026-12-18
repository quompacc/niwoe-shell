# Aktueller Stand

Stand: 18.12.2026. Diese Datei hält fest, wo die Arbeit steht und was als
Nächstes kommt. Nach jedem größeren Schritt aktualisieren.

## Erledigt

**Phase 0: Neues Repo**, abgeschlossen am 18.12.2026.

- Die 9 Crates sind aus `niwoe-desktop` `9e5b035` übernommen (siehe
  `HERKUNFT.md`). Der Workspace baut ohne Compositor und ohne Smithay.
- CI auf GitHub Actions im Void-glibc-Container ist grün (Commit `cd42485`):
  fmt, check, clippy `-D warnings`, Tests mit allen Guards, Smithay-Prüfung.
- Lokal unter WSL Ubuntu grün: 760 Tests bestanden, 0 fehlgeschlagen.
- Ausgangswerte stehen in `messwerte.md`.
- Unter niri wurde die Shell **noch nicht** gestartet.

## Entscheidungen des Nutzers aus Phase 0

- Herkunft ist `9e5b035`, nicht `9e3431c`, weil nur `9e5b035` die
  vereinheitlichte Einstellungs-App enthält.
- `themes/light` ist vorübergehend übernommen und wird in einem eigenen Commit
  vollständig ausgebaut.
- Remote nur GitHub, kein Codeberg.
- Der Entwicklungsrechner wechselt von Windows auf Fedora als Host.

## Testumgebung auf Fedora (18.12.2026)

Host: Fedora 45, Intel mit VT-x, 32 Threads, 62 GB RAM, NVIDIA RTX 4070 SUPER
mit proprietärem Treiber (RPM Fusion), KDE Plasma unter Wayland.

Erledigt:

1. Build-Pakete aus `fedora`/`updates`: `clang-devel`, `pam-devel`,
   `wayland-devel`, `libxkbcommon-devel`, `freetype-devel`, `fontconfig-devel`,
   dazu `gh`. Fedora liefert `libclang.so` unversioniert, der CI-Symlink ist
   hier nicht nötig. Rust per Fedora-Paket `rustup` (`rustup-init`), Toolchain
   1.100.1.
2. Lokal grün: `cargo fmt --check`, `clippy -D warnings`, `cargo test`
   mit 760 bestanden, 0 fehlgeschlagen, 1 ignoriert; alle fünf Guards laufen.
3. Virtualisierung: `@virtualization`, `virt-manager`, `edk2-ovmf`,
   `libvirtd` aktiv, Nutzer in Gruppe `libvirt` (gilt nach Neuanmeldung).
   KVM ist verfügbar (`kvm_intel` geladen).

Hinweis: virgl auf einem NVIDIA-Host mit proprietärem Treiber ist weniger
erprobt als auf AMD/Intel. Grafikfehler in der VM erst gegen den Host prüfen,
bevor sie NIWOE zugeschrieben werden.

## Phase 1: Läuft in der VM (18.12.2026)

**In der VM gesehen:** Leiste und Hub erscheinen unter niri 26.04. Die Shell
ist unverändert (Commit `1ee5fc5`). Auf echter Hardware noch nicht geprüft.

### Testumgebung

- VM `niwoe-void` in **`qemu:///session`** (libvirt als Benutzer), nicht in
  `qemu:///system`. Grund: Unter `qemu:///system` scheitert virgl auf dem
  NVIDIA-Host mit `eglInitialize failed`, weil QEMU dort abgeschottet läuft
  (eigenes `/dev`, SELinux) und `/dev/nvidia*` nicht erreicht. Als Benutzer
  funktioniert es ohne Änderungen an der Systemkonfiguration.
- 8 vCPU, 8 GB RAM, Platte `~/VMs/niwoe-void.qcow2` (40 GB), UEFI ohne Secure
  Boot, virtio-gpu mit 3D. In der VM meldet `eglinfo`:
  `virgl (NVIDIA GeForce RTX 4070 SUPER)`.
- Netz über passt, Host-Port 2222 auf SSH in der VM. Zugang: `ssh niwoe-vm`
  (Eintrag in `~/.ssh/config`, eigener Schlüssel `~/.ssh/niwoe-vm`).
  `eduard` hat in der VM sudo ohne Passwort (`/etc/sudoers.d/zz-niwoe-vm`).
- Konsole: `virt-manager --connect qemu:///session --show-domain-console niwoe-void`
- Void aus `void-live-x86_64-20250202-base.iso`, Quelle Netz, glibc 2.41,
  Kernel 6.18.
- Pakete: `dbus elogind polkit mesa-dri niri xwayland-satellite foot pipewire
  wireplumber NetworkManager xdg-desktop-portal-gnome xdg-desktop-portal-gtk
  swayidle dejavu-fonts-ttf noto-fonts-ttf mesa-demos`.
- runit-Dienste: `dbus`, `elogind`, `NetworkManager`, `sshd`, `udevd`;
  `dhcpcd` und `dhcpcd-eth0` entfernt.
- niri startet beim Anmelden auf tty1 aus `~/.bash_profile` mit
  `dbus-run-session niri --session`, Log in `~/niri.log`. Konfiguration:
  Beispielkonfiguration von niri mit `layout "de"`, `prefer-no-csd`, `foot`
  und `spawn-at-startup "pipewire"` (WirePlumber und Pulse über
  `/etc/pipewire/pipewire.conf.d/`).
- Gebaut wird auf dem Host im Podman-Container `niwoe-void-build` (Basis
  `ghcr.io/void-linux/void-glibc-full`, Pakete wie in der CI), Ziel
  `target/void/`. Programme nach `/usr/local/bin`, Themes nach
  `/usr/local/share/niwoe/themes`. Die Shell wurde für den Test per SSH in
  die laufende niri-Sitzung gestartet, noch nicht über `spawn-at-startup`.

### Probleme und Beobachtungen

1. **Polling:** `niwoe IPC event source unavailable at shell startup; falling
   back to tick polling`. Ohne den alten Compositor-Socket läuft die Shell im
   Takt. Im Leerlauf 0,8 % CPU statt praktisch 0 %. Verstößt gegen Regel 5,
   wird in Phase 2 mit dem niri-Ereignisstrom ersetzt.
2. **Räume und Loge** sind noch sichtbar (Leiste „Raum 1 … +6“, Hub „Loge · 9
   Räume“, „Räume verwalten“). Die Leiste zeigt nicht die niri-Arbeitsbereiche.
   Erwartet, Phase 2.
3. **Hintergrund:** Die Hintergrundfläche wird ohne Bild committet, zu sehen
   ist das Grau von niri. Erwartet, laut Übergabe zeichnet künftig die Shell.
4. **Schrift:** Das Log meldet `UI font set from family "Inter"`, Inter ist in
   der VM aber nicht installiert; fontconfig liefert DejaVu Sans. Die Meldung
   ist irreführend. Klären, welche Schrift verbindlich ist und woher sie kommt.
5. **RSS** 94 MB nach dem Start, 96 MB nach einer Minute Leerlauf (Ausgangswert
   unter sway 82 MB, Ziel unter 60 MB).
6. Der Build erzeugt `niwoe-openbsd-auth` und es gibt `openbsd_sandbox.rs` in
   `niwoe-lock` und `niwoe-polkit`. BSD-Code ist laut `CLAUDE.md`
   ausgeschlossen, in Phase 2 entfernen.
7. VM-Einrichtung: niri findet kein Cursor-Theme (`xcursor default@24`), und
   `org.freedesktop.locale1` fehlt (harmlos). elogind darf nicht im laufenden
   Betrieb nachgestartet werden, sonst bekommt niri das DRM-Gerät nicht
   (`Failed to add session … File exists`); ein Neustart behebt es.
8. `niwoe-lock` und `niwoe-polkit-agent` sind installiert, aber noch nicht
   ausprobiert.

9. **Herunterfahren hängt mit laufender niri-Sitzung:** Weder ACPI noch
   `poweroff` kamen in über drei Minuten zum Ende, die VM musste hart
   ausgeschaltet werden. Ohne niri-Sitzung ist sie nach 6 s aus. Ursache noch
   offen (Kandidaten: `dbus-run-session`, PipeWire, xwayland-satellite oder
   niri selbst beim Beenden durch runit). Vor Phase 5 klären.

### Snapshot

`phase1-niri-laeuft` (offline, VM sauber heruntergefahren, ohne angemeldete
Sitzung). Zurück mit
`virsh -c qemu:///session snapshot-revert niwoe-void phase1-niri-laeuft`.

## Phase 2: Räume raus, niri rein (läuft seit 18.12.2026)

Freigaben des Nutzers: Phase 2 begonnen; neue Abhängigkeit `niri-ipc =26.4.0`
erlaubt (bringt nur `serde`/`serde_json` mit, beide schon im Projekt).
Aufräumen und Refactoring laufen in eigenen kleinen Commits mit.

Erledigt: `pam-sys` ersetzt (`00b1689`), CI ohne clang (`04748d6`), BSD-Code
entfernt (`d228cb2`, `2e86b84`, `5bb1517`, dabei auch der
ConsoleKit-Rückfall im Polkit-Agenten).

Plan (Teil B, Räume raus): 1 zufällige „room“-Namen umbenennen; 2 Rahmen der
Einstellungen aus dem Raum-Code lösen; 3 Einstellungsseite „Leiste“ lösen
(danach VM-Prüfung); 4 `MAX_ROOMS` → `MAX_WORKSPACES`; 5 neutrales Modell
der Arbeitsbereiche; 6 Hub auf Arbeitsbereiche/Fenster (nur Aufbau);
7 Einführungs-Assistent raus; 8 Layout-Wiederherstellung raus;
9 Raumverwaltung und -Editor raus; 10 IPC-/Config-Typen raus;
11 Schlusssuche `room|raum|räum|loge|lodge` leer.

Plan (Teil C, niri rein): 12 Crate `niwoe-niri` mit Ereignisstrom;
13 niri-Aktionen; 14 `shell.sock` und `niwoe-ctl`; 15 Programmstart in der
Shell mit Abräumen beendeter Prozesse; 16 Polling raus (genaue Zeitgeber,
Kanäle, kein 500-ms-Aufwachen); 17 Void-Anpassungen (`systemctl --user`,
`xbps` statt `apt`); 18 Abnahme in der VM inklusive Neustart der Shell ohne
Fensterverlust.

Teil B ist abgeschlossen (alle Schritte 1–11, in der VM geprüft):

- Schritte 1–4 (`f8f6c93`, `c59b454`, `4e14797`, `08a6bf5`): Die Leiste ist
  eine eigene Seite des Einstellungsrahmens. Dabei zwei ältere Fehler behoben:
  Absturz beim zweiten Toast unter niri (`3b68f2d`, Layer-Fläche nach dem
  Ausblenden neu anmelden) und die Fensterliste, die nach „Zurück zum Hub“
  aufging (`6c38b31`).
- Schritt 12 vorgezogen (`34d2887`): Crate `niwoe-niri` mit Ereignisstrom und
  Aktionen, gegen das echte niri in der VM geprüft.
- Schritt 5 (`afdc3e1`, `f7061d0`): Die Shell folgt niri. Arbeitsbereiche,
  Fenster und Fokus kommen aus dem Ereignisstrom; Wechseln, Fokussieren,
  Verschieben und Abmelden laufen über niri. Eine einzige Liste
  `WorkspaceEntry` speist Leiste, Popup, Fensterliste und Hub.
- Schritt 6 (`9fd477c`): Der Hub zeigt die Arbeitsbereiche von niri. Statt
  „Räume verwalten“ gibt es „Einstellungen“.
- Schritt 7 (`ae97067`): Einführungs-Assistent entfernt.
- Schritte 8 und 9 (`9182d96`, zusammengelegt, weil die Wiederherstellung in
  der Raumkonfiguration steckte): Raumverwaltung, Raum-Editor (F2 und
  Rechtsklick im Popup), gespeicherte Layouts und die Seite „Räume“ entfernt.
  Die Schnelleinstellungen zeigen den Arbeitsbereich.
- Schritt 10 (`e0b9c5a`): Raum-, Layout- und Einführungstypen aus `niwoe-ipc`
  und `niwoe-config` entfernt, ebenso `MoveWindowToRoom` und
  `LaunchApp.room_id`.
- Schritt 11 (`1ba30b8`): Die Suche nach `room|raum|räum|loge|lodge` im Code
  ist leer.

Zusammen etwa 11.000 Zeilen weniger. Letzter Lauf: fmt, clippy grün,
699 Tests bestanden (weniger als vorher, weil die Tests der gelöschten Module
wegfallen).

Teil C ist abgeschlossen (Schritte 12–18, in der VM geprüft, CI grün bis
`2730578`). **Phase 2 ist damit fertig und wartet auf Freigabe.**

- Schritt 13: niri-Aktionen schon mit Schritt 5; Bildschirmfoto über niri
  (`1dcd4d6`).
- Schritt 14 (`80745e6`): Steuer-Socket `$XDG_RUNTIME_DIR/niwoe/shell.sock`
  (Verzeichnis 0700, Socket 0600) und Crate `niwoe-ctl` (nur std). Befehle:
  `hub toggle`, `quick-settings toggle`, `settings open`, `volume +N|-N|mute`,
  `lock`, `launch terminal|browser|files`.
- Schritt 15 (`41544df`): Die Shell startet Programme mit Doppel-Fork; sie
  hängen an PID 1, es bleiben keine Zombies.
- Schritt 16: Polling raus. Workers wecken die Schleife per Ping
  (`246c21c`), ein einziger Termin-Zeitgeber statt Tick (`7e879d1`),
  `nmcli monitor` statt Netz-Abfrage (`5f5d35a`), Zeichenpuffer werden
  wiederverwendet (`837835b`). Die Schleife läuft mit `dispatch(None)`.
- Schritt 17: kein `systemctl --user` mehr (`6f8fd08`), Updates über
  `xbps-install -Mun` (`2730578`).
- Altes IPC entfernt: Leiste speichert direkt nach `panel.toml` (`28de3c2`),
  kein `ReloadConfig` (`3c9fa99`), IPC-Client (`a25abb9`) und Crate
  `niwoe-ipc` (`6180ee4`) entfernt. Die Übergabe sah vor, nur nötige
  Datentypen zu behalten; es gab keine Nutzer mehr, die zwei
  Ausgabe-Typen liegen jetzt in der Shell.
- Fensterbilder entfernt: Hub ohne Vorschaubilder (`27895ff`),
  Vorschau-Popup der Leiste weg (`a6a5d3a`).
- Fehler behoben: Der Hub war nach dem ersten Schließen unsichtbar, weil
  niri ausgeblendete Layer-Flächen auf Background setzt (`24768cd`).

Abnahme in der VM (Schritt 18, 18.12.2026):

- Arbeitsbereiche wechseln per Klick in der Leiste (niri meldet 1 → 2 → 1).
- Fensterliste im Hub fokussiert das gewählte Fenster (niri meldet den
  Fokus).
- Tastenkürzel über `niwoe-ctl` in der niri-Konfiguration der VM:
  `Mod+Space` öffnet und schließt den Hub, die Lautstärketasten zeigen das
  OSD. Die bisherige Konfiguration liegt als
  `~/.config/niri/config.kdl.vor-niwoe-ctl` in der VM.
- Shell mit `kill -9` beendet: beide Fenster bleiben offen. Neustart
  übernimmt den verwaisten Socket, `niwoe-ctl` antwortet sofort wieder.
- Leerlauf: 0 CPU-Ticks in 60 s, 2 Aufwachvorgänge in 60 s. RSS 104 MB
  (siehe `messwerte.md`).
- Nicht geprüft: Sperre (`niwoe-ctl lock`), weil das VM-Passwort für das
  Entsperren fehlt. Auf echter Hardware nichts geprüft.

Offene Befunde aus Phase 2:

- Mauszeiger, Leerlauf und Monitore werden in den Einstellungen nur
  gespeichert und nicht angewendet. Gehört in die niri-Konfiguration bzw.
  swayidle, die NIWOE ausliefert.
- Das Hintergrundbild zeichnet die Shell noch nicht (die Desktop-Fläche wird
  nicht angezeigt). Damit ist auch das Desktop-Kontextmenü nicht erreichbar.
- Bei mehreren Bildschirmen werden die Arbeitsbereiche der Ausgaben noch
  vermischt.
- Der Akku wird höchstens einmal pro Minute gelesen (mit der Uhr).
- Nach dem Aufwachen aus dem Ruhezustand kann die Uhr bis zu einer Minute
  nachgehen, weil die Zeitgeber monoton laufen.
- RSS 104 MB statt unter 60 MB.
- Die Leiste baut ihren Widget-Baum bei jedem Zeichnen neu (Boxen, Texte).
  Das geschieht nur bei Änderungen, nie im Leerlauf, ist aber nicht
  allokationsfrei.
- Im Laufzeitverzeichnis sammeln sich `first-login-hub-shown-*`-Dateien.
- Die Übergabe nennt `Mod+Ctrl+L` als Beispiel; mit `niwoe-ctl lock` geht
  das jetzt über die Shell.

## Technik-Test Glas (18.12.2026, in der VM gesehen)

Wegwerf-Programm außerhalb des Repos (smithay-client-toolkit 0.19,
wayland-protocols 0.32.12 mit `staging`, tiny-skia, also nur vorhandene
Abhängigkeiten), unter niri 26.04 in der VM mit virgl.

- **`ext-background-effect-v1` wird von niri angeboten**, Fähigkeit `blur`.
  Die Shell kann die Unschärfe also selbst und genau für ihre Flächen
  anfordern; eine niri-Regel für die Unschärfe ist nicht nötig.
- **Runde Ecken:** Die Blur-Fläche ist eine `wl_region` aus Rechtecken. Mit
  eckiger Region ragt die Unschärfe sichtbar über die Rundung hinaus. Mit
  einem Rechteck-Kern plus einer 1-px-Zeile je Pixelreihe in den Ecken
  (Radius 22/24 → rund 45 Rechtecke je Fläche) sind die Ecken auch bei
  6-facher Vergrößerung sauber.
- **Mehrere Inseln auf einer Fläche gehen:** Eine Layer-Fläche über die volle
  Breite mit drei Inseln; nur die Inseln werden weichgezeichnet, die Lücken
  bleiben scharf. Eingaben über `set_input_region` nur auf den Inseln. Für
  Phase 2 heißt das: Die Leiste bleibt eine Fläche.
- **Xray:** Standardmäßig zeigt niri hinter der Unschärfe nur das Wallpaper,
  Fenster dahinter werden ausgeblendet. Mit
  `layer-rule { match namespace="…"; background-effect { xray false } }`
  wird der echte Inhalt dahinter weichgezeichnet. Für die Leiste reicht Xray,
  für Hub, Verlauf und Toasts sollte `xray false` gelten. Das muss in die
  niri-Konfiguration, die NIWOE ausliefert.
- **Last (niri, CPU in der VM, je 10 s):** Leerlauf mit und ohne Unschärfe
  praktisch 0. Bei Fensterwechsel alle 0,1 s hinter dem Hub (ohne Xray):
  0,82 s ohne, 0,92 s mit Unschärfe, also rund 12 % mehr. GPU-Last auf dem
  Host nicht gemessen (`nvidia-smi` fehlt).
- **VM-Anzeige umgestellt:** SPICE mit 3D hat die VM einmal komplett hängen
  lassen (`No virgl contexts available on host`, im QEMU-Log `spice: no
  gl-draw-done within one second`). Jetzt `egl-headless` plus SPICE ohne 3D;
  seitdem stabil. Wahrscheinlich war das auch die Ursache für das Hängen beim
  Herunterfahren (Punkt 9 oben), noch nicht erneut geprüft.
- Zum Testen läuft `swaybg` mit dem dunklen Wallpaper (Paket `swaybg`).

## Designrichtung (abgenommen, steht in `DESIGN.md`)

Entscheidungen des Nutzers vom 18.12.2026, Vergleichsseite „NIWOE Farbvergleich:
Leiste und Hub“ (privates Artifact):

- Farbrichtung: kaltes Blau, fast schwarz, mit abgedämpftem Weiß als Schrift,
  dazu ein helles Gegenstück. Grün gilt nicht als neutral. Regel 2 in
  `CLAUDE.md`, `DESIGN.md` und Regel 2 in `UEBERGABE.md` sind angepasst.
- Glas mit Unschärfe über niri. Im hellen Stil kräftiger (weniger Deckung,
  mehr Sättigung, Lichtkante); die Deckung muss vom Modus und von der
  Helligkeit des Hintergrunds abhängen, damit der Kontrast hält.
- Leiste soll nicht wie GNOME aussehen, gern verspielter (Entwurf: schwebende
  Inseln).
- Ruhig halten: keine Live-Anzeigen von CPU, RAM o. Ä. Leiste und Hub zeigen
  nur, was sich durch Ereignisse ändert (Netz, Ton). Hardware steht statisch
  im Hub. Wer Live-Werte will, installiert btop. Regel 5 bleibt ohne Ausnahme.
- Wallpaper des Nutzers (Quompass TwistGreen) als Richtung. Zwei helle
  Fassungen liegen zum Vergleich in `~/Bilder/wallpaper/`: die des Nutzers
  (`Quompass_TwistGreen_hell_16x10.png`) und eine mit umgekehrter Helligkeit
  (`Quompass_TwistGreen_Wallpaper_4K_hell_invertiert.png`). Welche besser
  wirkt, ist offen.
- Benachrichtigungen (Glocke, Toast, Verlauf, Nicht stören) sind als Runde 3
  abgenommen und stehen in `DESIGN.md`. Helles Wallpaper: das des Nutzers
  (`Quompass_TwistGreen_hell_16x10.png`), es wirkt ruhiger.

## Offen für später

- `actions/checkout` und `actions/cache` auf eine Version mit Node.js 24
  anheben (bisher nur eine Warnung).
- Void liefert Rust 1.99, gebaut wird mit 1.100. Wichtig für die XBPS-Pakete
  in Phase 5.
- `xkbcommon` ist doppelt eingebunden (0.7 und 0.8).

## Sicherung

Vor dem Wechsel auf Fedora wurde eine Sicherung angelegt (Git-Bundles beider
Repos, die nie eingecheckte Übergabe aus `niwoe-desktop`, das Claude-Gedächtnis).
Wo sie liegt, weiß der Nutzer.
