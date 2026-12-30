# Pakete und signiertes Repo (Phase 5)

Stand 20.12.2026. Alles von NIWOE wird als XBPS-Paket gebaut und aus einem
eigenen, signierten Repo installiert (UEBERGABE, „Paketierung“,
„Paketquellen“). ISO und Installer gehören nach `niwoe-os`; hier steht, was
die Pakete enthalten, wie sie gebaut und signiert werden und was der
Installer später übernehmen muss.

## Zuschnitt

Eine Quelle, eine Version (die des Workspace, `Cargo.toml`), vierzehn Pakete.
Wenige Pakete, getrennt nur, wo es einen Grund gibt:

| Paket | Inhalt | Abhängigkeiten (außer Bibliotheken) |
|---|---|---|
| `niwoe-shell` | `niwoe-shell`, `niwoe-ctl`, `niwoe-lock`, `niwoe-polkit-agent`, `niwoe-screenshot`, `niwoe-session`; Themes `/usr/share/niwoe/themes/{dark,light}` mit je einem Hintergrundbild; Vorlagen `/etc/niwoe/niri/config.kdl`, `/etc/niwoe/kitty/kitty.conf`; `/etc/xdg-desktop-portal/niri-portals.conf`; `/usr/lib/NetworkManager/dispatcher.d/50-niwoe-resolv` (leere `resolv.conf`); Standardprogramme der Sitzung `/etc/xdg/niwoe-mimeapps.list`; `/etc/pam.d/niwoe-lock`; `/etc/pipewire/pipewire.conf.d/{10-wireplumber,20-pipewire-pulse}.conf` (Links auf Voids Beispiele); `/usr/libexec/niwoe-set-full-name` (755 root, nicht im `PATH`) mit `/usr/share/polkit-1/actions/org.niwoe.account.policy`; `/usr/libexec/niwoe-set-clock` (ebenso) mit `org.niwoe.clock.policy` | `niri dbus elogind polkit pipewire wireplumber shadow tzdata` |
| `niwoe-greeter` | `niwoe-greeter`, `niwoe-greeter-session`, `/etc/niwoe/niri/greeter.kdl`, `/etc/niwoe/greetd/config.toml`, Dienst `/etc/sv/niwoe-greetd` (mit Log-Dienst über `vlogger`); legt `/var/cache/niwoe-greeter` (0700 `_greeter`) und `/var/lib/niwoe/appearance` (1777 root) an | `niwoe-shell` (gleiche Version), `greetd niri font-inter` |
| `niwoe-boot` | Plymouth-Thema `/usr/share/plymouth/themes/niwoe/`, `/etc/grub.d/01_niwoe_lock`, `/etc/grub.d/05_niwoe`, `/etc/grub.d/09_niwoe_linux`, `/etc/runit/shutdown.d/05-niwoe-splash.sh`; als Beispiele in `/usr/share/examples/niwoe-boot/`: `plymouthd.conf`, `grub-default.cfg` | `niwoe-greeter` (gleiche Version), `plymouth` |
| `niwoe-pkgd` | Paketdienst `/usr/libexec/niwoe-pkgd` (755 root, nicht im `PATH`); `/usr/bin/niwoe-rollback`, `/etc/grub.d/42_niwoe_snapshots`, `/etc/kernel.d/post-{install,remove}/60-niwoe-rollback`; `/usr/share/dbus-1/system-services/org.niwoe.Packages1.service`, `/usr/share/dbus-1/system.d/org.niwoe.Packages1.conf`, `/usr/share/polkit-1/actions/org.niwoe.packages.policy` (644) | `dbus polkit xbps` |
| `niwoe-preview` | Vorschau für Bilder, PDF, Word, Excel, 3D, Text und Markdown `/usr/bin/niwoe-preview`, `/usr/share/applications/org.niwoe.{Preview,Viewer}.desktop` ([vorschau.md](vorschau.md), [bildvorschau.md](bildvorschau.md)); löst `niwoe-viewer` ab (`replaces`) | `7zip bubblewrap dejavu-fonts-ttf desktop-file-utils ffmpeg6 libheif-tools poppler-utils xdg-utils` |
| `niwoe-player` | Medienspieler `/usr/bin/niwoe-player`, `/usr/share/niwoe/player/niwoe.lua`, `/usr/share/applications/org.niwoe.Player.desktop` ([medienspieler.md](medienspieler.md)) | `desktop-file-utils mpv mpv-mpris` |
| `niwoe-music` | Musiksammlung `/usr/bin/niwoe-music`, `/usr/share/applications/org.niwoe.Music.desktop` ([musik.md](musik.md)) | `desktop-file-utils mpv mpv-mpris yt-dlp quickjs-ng curl` |
| `niwoe-files` | Dateimanager `/usr/bin/niwoe-files`, `/usr/share/applications/org.niwoe.Files.desktop`, `/usr/share/dbus-1/services/org.niwoe.Files.FileManager1.service` ([dateimanager.md](dateimanager.md)) | `desktop-file-utils shared-mime-info xdg-utils 7zip avahi gnome-keyring gvfs gvfs-afc gvfs-gphoto2 gvfs-mtp gvfs-smb niwoe-preview udisks2 usbmuxd` |
| `niwoe-passwords` | Passwortmanager `/usr/bin/niwoe-passwords`, `/usr/share/applications/org.niwoe.Passwords.desktop`, Dateityp `/usr/share/mime/packages/niwoe-passwords.xml` ([passwoerter.md](passwoerter.md)) | `desktop-file-utils shared-mime-info xdg-desktop-portal xdg-utils` |
| `niwoe-mail` | Mailprogramm `/usr/bin/niwoe-mail`, `/usr/bin/niwoe-mail-page` (zeichnet gestaltete Mails in der Sandbox), `/usr/share/applications/org.niwoe.Mail.desktop` ([mail.md](mail.md)). Noch nicht im Metapaket: es kann noch nicht schreiben | `bubblewrap ca-certificates curl desktop-file-utils font-inter gnome-keyring libsecret libwebkit2gtk41 mesa-dri sqlcipher xdg-utils` |
| `niwoe-portal` | Portal-Backend `/usr/libexec/xdg-desktop-portal-niwoe` (nicht im `PATH`, läuft als Benutzer); `/usr/share/dbus-1/services/org.freedesktop.impl.portal.desktop.niwoe.service`, `/usr/share/xdg-desktop-portal/portals/niwoe.portal` | `dbus xdg-desktop-portal xdg-desktop-portal-gtk shared-mime-info` |
| `niwoe-catalog` | Daten des Stores `/usr/share/niwoe/catalog/`: `details.tsv`, `icons/<paket>.svg\|png`, `QUELLEN.md` (erzeugt, siehe „Katalog“), `noarch` | keine |
| `niwoe-cursors` | Mauszeiger KDE Breeze, dunkel und hell: `/usr/share/icons/NIWOE_Breeze{,_Light}`, unverändert aus KDEs Freigabe (`packaging/cursors/fetch.sh`, SHA-256 festgelegt), GPL-2.0-or-later, `noarch`, 1,7 MB | keine |
| `niwoe-compositor` | Der eigene Kompositor neben niri: `/usr/bin/niwoe-compositor`, `/usr/libexec/niwoe-compositor-start`, `/etc/xdg-desktop-portal/niwoe-portals.conf`, `/etc/xdg/xdg-desktop-portal-wlr/NIWOE`. Quelle in einem eigenen Repo; gebaut wird es nur mit `NIWOE_COMPOSITOR=../niwoe-compositor`, sonst fehlt es einfach. Nicht im Metapaket: Neue Installationen bekommen es über die Paketliste der ISO (`niwoe-os`), bestehende behalten niri | `niwoe-shell` (gleiche Version), `xwayland-satellite xdg-desktop-portal xdg-desktop-portal-gtk xdg-desktop-portal-wlr` |
| `usbmuxd` | Voids usbmuxd 1.1.1, nur das Programm neu gebaut mit einer Korrektur aus dem Quelltext nach 1.1.1 (hing nach dem Abstecken eines iPhones), `packaging/usbmuxd/`. Fällt weg, sobald Void eine neuere Version hat | keine |
| `niwoe-repo` | Adresse und öffentlicher Schlüssel des NIWOE-Repos | keine |
| `niwoe-desktop` | Metapaket, keine Dateien | die Pakete darüber in gleicher Version (ohne `niwoe-compositor` und `usbmuxd`) und alles unten unter „Metapaket“ |

Warum so:

- **Sitzung in einem Paket.** Shell, Sperre, polkit-Agent, Werkzeug und
  `niwoe-ctl` laufen alle als der angemeldete Benutzer, kommen aus einem
  Commit und sind nur zusammen getestet. Getrennte Pakete brächten
  Versionsmischungen ohne Nutzen. Ein Absturz trennt schon heute die
  Prozesse, nicht die Pakete.
- **Login getrennt.** Läuft als `_greeter` unter greetd, bringt einen
  Systemdienst und Systemverzeichnisse mit; wer nur die Sitzung will (z. B.
  mit tuigreet), braucht ihn nicht. Er hängt an `niwoe-shell`, denn nach
  der Anmeldung startet er `niwoe-session` und liest die Themes.
- **Boot getrennt.** Greift in den Start ein (GRUB-Skripte,
  runit-Stufe 3) und zieht Plymouth mit `gtk+3` nach. Hängt an
  `niwoe-greeter`, weil `05_niwoe` das GRUB-Menü nur versteckt, wenn der
  Dienst `niwoe-greetd` den Start als gelungen meldet.
- **Paketdienst getrennt:** der einzige Dienst, der als root hinter polkit
  läuft (`docs/update-dienst.md`). Eigenes Paket heißt eigenes Prüfen und
  eigenes Aktualisieren. Eigene Vorlage (`build_style=cargo`,
  `-p niwoe-pkgd`), gleiche Quelle und Version; der Bus startet ihn, kein
  runit-Dienst.
- **Portal getrennt:** Dateidialoge und „Öffnen mit“ für
  xdg-desktop-portal (`system/portal/README.md`). Die Sitzung nennt das
  Backend in `niri-portals.conf` vor gtk (die Sitzung heißt `NIWOE:niri`;
  ohne `niwoe-portals.conf` gilt diese Datei); fehlt das Paket, nimmt das
  Frontend gtk. So lässt sich der eigene Dialog abwählen, ohne die Sitzung
  anzufassen. Der Sitzungsbus startet es, kein runit-Dienst.
- **Katalog getrennt:** keine Programme, nur erzeugte Daten aus fremden
  Paketen mit deren Lizenzen; wird neu gebaut, wenn sich Beschreibungen
  oder Symbole ändern, ohne dass sich an der Shell etwas ändert. Fehlt er,
  zeigt der Store nur die Kurztexte aus `katalog.tsv`.
- **Kein eigenes Datenpaket für Themes.** Themes und Bilder (rund 22 MB) brauchen
  Shell, Sperre und Login gleichermaßen; sie liegen in `niwoe-shell`, an dem
  der Login ohnehin hängt.

Die Vorlagen liegen in `packaging/srcpkgs/` im Format von void-packages:
`niwoe-shell/template` ist die Quelle, `niwoe-greeter` und `niwoe-boot`
sind Unterpakete (Funktionen `…_package` und Links auf das Verzeichnis),
`niwoe-desktop/template` ist eigenständig (`build_style=meta`),
`niwoe-catalog/template` auch (ohne `build_style`, nur `do_install`,
`archs=noarch`). Hinweise
nach der Installation stehen in `niwoe-greeter.INSTALL.msg` und
`niwoe-boot.INSTALL.msg`; xbps zeigt sie an.

### Fremde Dateien

Kein Paket ersetzt eine Datei eines anderen Pakets (im Container geprüft:
jede NIWOE-Datei hat genau einen Besitzer). Wo eine Einstellung in einer
Konfigurationsdatei eines fremden Pakets steht, liefert NIWOE sie nur als
Beispiel, und der Installer bzw. der Verwalter setzt sie:

| Einstellung | Fremde Datei (Paket) | Lösung |
|---|---|---|
| greetd startet den NIWOE-Login | `/etc/greetd/config.toml` (greetd) | eigene Datei `/etc/niwoe/greetd/config.toml`; `niwoe-greetd` startet `greetd --config` damit (ohne die Datei wie bisher) |
| Plymouth-Thema `niwoe`, `ShowDelay=0` | `/etc/plymouth/plymouthd.conf` (plymouth) | Beispiel `plymouthd.conf`, dann `dracut --force` |
| Stiller Start, Kernel-Befehlszeile | `/etc/default/grub` (grub) | Beispiel `grub-default.cfg`, dann `update-grub` |
| Fehlgeschlagener Start ohne root-Shell | `emergency_shell` (runit-void), `rd.shell` (dracut) | eigene Dateien in `/etc/runit/core-services/` und `/usr/lib/dracut/modules.d/` |
| Dienst an, Getty auf tty1 aus | `/var/service/` | `INSTALL.msg` von `niwoe-greeter`; Pakete schalten unter Void nie Dienste ein |

Eigene Dateien in fremden Verzeichnissen (`/etc/grub.d/`,
`/etc/runit/shutdown.d/`, `/etc/xdg-desktop-portal/`,
`/etc/pipewire/pipewire.conf.d/`, `/etc/pam.d/`) sind Absicht: Dort lesen die
Programme Ergänzungen. `05_niwoe` wirkt ab dem nächsten `update-grub` (das
auch jedes Kernel-Update ausführt); ohne eingeschalteten `niwoe-greetd`
käme dann bei jedem Start 10 s das Menü. Das steht in der Meldung von
`niwoe-boot`.

`conf_files` (xbps behält Änderungen des Verwalters und legt die neue
Fassung als `.new-<version>` daneben): die niri-Vorlagen, die
kitty-Vorlage, die Portal-Datei, der PAM-Dienst, die greetd-Datei und die
GRUB- und runit-Skripte (wie `grub` es mit seinen eigenen Skripten in
`/etc/grub.d/` hält).

## Abhängigkeiten

Jeder Name ist am 20.12.2026 gegen das offizielle Void-Repo
(`repo-default.voidlinux.org/current`) geprüft (`xbps-query -R`); Version
zur Zeit der Prüfung. Bibliotheken (glibc, libgcc, fontconfig, freetype,
libxkbcommon, pam-libs) kommen von selbst dazu: der Bau trägt für jede
gebrauchte `.so` das besitzende Paket ein, wie xbps-src es tut.

In den Paketen selbst (ohne sie gehen die Dateien des Pakets nicht):

| Paket | Version | Wofür |
|---|---|---|
| `niri` | 26.04 | Compositor der Sitzung und des Logins |
| `dbus` | 1.16.6 | `dbus-run-session` in `niwoe-session` |
| `elogind` | 252.39 | Sitz und Sitzungen (kein seatd) |
| `polkit` | 127 | polkit-Agent, `pkexec` |
| `pipewire`, `wireplumber` | 1.6.12, 0.5.19 | niri startet `pipewire`, das über `pipewire.conf.d` WirePlumber und den Pulse-Server startet |
| `greetd` | 0.10.3 | Login (legt `_greeter` an) |
| `font-inter` | 4.1 | Wortmarke des Logins |
| `plymouth` | 22.02.122 | Boot-Splash |

Im Metapaket `niwoe-desktop` (was die Funktionen des Desktops brauchen;
Freigaben des Nutzers in STAND.md):

| Paket | Version | Wofür |
|---|---|---|
| `tuigreet` | 0.11.2 | Notlösung des Logins (UEBERGABE: bleibt installiert) |
| `xwayland-satellite` | 0.8.3 | X11-Programme |
| `xdg-desktop-portal`, `-gtk`, `-gnome` | 1.22.2, 1.15.3, 48.0 | Portale laut `niri-portals.conf` (Dateidialog, Bildschirmfreigabe, Einstellungen) |
| `NetworkManager` | 1.58.1 | Netzwerk-Seite und -Menü (`nmcli`) |
| `swayidle` | 1.9.1 | Leerlauf, Sperre im Leerlauf |
| `brightnessctl`, `playerctl` | 0.5.1, 2.4.1 | Helligkeits- und Medientasten |
| `wl-mirror` | 0.18.4 | Zweiter Bildschirm zeigt das Bild des Hauptbildschirms |
| `wf-recorder`, `ffmpeg6` | 0.6.0, 6.1.6 | Bildschirmvideo im Werkzeug |
| `kitty`, `dejavu-fonts-ttf`, `nerd-fonts-symbols-ttf` | 0.48.2, 2.37, 3.5.1 | Standard-Terminal mit Schrift und Symbolen |
| `font-inter`, `papirus-icon-theme` | 4.1, 20260801 | Schrift und Symbole der Shell |
| `qt5ct`, `qt6ct` | 1.9, 0.11 | Qt-Programme im NIWOE-Design |
| `xdg-utils` | 1.2.1 | `xdg-open` für Programme |
| `wl-clipboard` | 2.3.0 | Zwischenablage für Terminalprogramme (`wl-copy`, `wl-paste`) |

Bewusst nicht im Metapaket, sondern Paketauswahl von `niwoe-os`
(„Einsatzfertiges System“ und „Für niwoe-os aufgefallen“ in STAND.md):
Programme (Browser, Dateiverwaltung, Betrachter), Codecs und GStreamer,
Grafiktreiber (`mesa-dri`, NVIDIA), Firmware, CUPS, SANE, bluez, udisks2/gvfs,
gnome-keyring, `qt6-wayland`/`qt5-wayland`, `mpv-mpris`,
`xdg-user-dirs`, `rtkit`, Sprachpakete. Ebenfalls offen: `zenity` (Knopf
„Bild wählen“ der Hintergrund-Seite, fehlt er, ist der Knopf weg; zieht GTK
4 mit, wird ohnehin vom eigenen Dateidialog abgelöst) und
`power-profiles-daemon` (Energieprofile, sonst ausgeblendet).

Ein Container mit `void-glibc-full` zieht für `niwoe-desktop` 330 Pakete
nach (Trockenlauf); auf einem installierten Void-Basissystem sind es
weniger.

## Bauen

```sh
packaging/build.sh            # aus HEAD; bricht bei uncommitteten Änderungen ab
NIWOE_ALLOW_DIRTY=1 packaging/build.sh   # nur zum Ausprobieren, nie veröffentlichen
```

Vor dem Paketbau erzeugt `build.sh` mit dem Generator des Commits die
Daten von `niwoe-catalog` (Abschnitt „Katalog“); mit
`NIWOE_CATALOG_DIR=<verzeichnis>` nimmt es stattdessen ein vorher mit
`packaging/catalog/generate.sh` erzeugtes `catalog/`.

Ergebnis: `target/xbps/repo/` mit den `.xbps` und dem noch unsignierten
Index `x86_64-repodata` (außerhalb von Git; `.gitignore` und ein Test halten
Pakete aus dem Baum).

Weg und Begründung:

- **Voids eigenes Rust.** Void liefert Rust 1.99, `rust-toolchain.toml`
  sagt `stable` (heute 1.100). Der Workspace baut mit 1.99 ohne Änderung
  (geprüft am 20.12.2026). Gebaut wird deshalb wie in xbps-src mit Voids
  `rust`, `cargo` und `cargo-auditable` (die Abhängigkeitsliste steckt in
  den Programmen, wichtig für den CVE-Abgleich in Phase 6), nicht mit
  rustup. Bricht ein neues Sprachmittel den Bau mit Voids Rust, fällt das
  hier auf. Vorschlag: `rust-version = "1.99"` im Workspace festhalten
  (nicht gesetzt; `Cargo.toml` gehört gerade dem Update-Dienst-Zweig).
- **Frischer Container, Quelle aus `git archive`.** Abbild
  `ghcr.io/void-linux/void-glibc-full`, festgelegt per Digest in
  `packaging/images.lock` (`build.sh`, `sign.sh` und `verify.sh` lesen es
  über `packaging/image.sh` und brechen bei einem Abbild ohne
  `@sha256:` ab, auch über `NIWOE_BUILD_IMAGE`). Neues Abbild: Digest
  bewusst eintragen (`podman pull …:latest`, `podman image inspect
  --format '{{.Digest}}'`), dann bauen und `verify.sh`. Darin nur
  offizielle Pakete. Jedes Paket gehört zu genau einem Commit
  (`source-revisions` im Paket, bei `NIWOE_ALLOW_DIRTY` mit `-dirty`).
  Kompilierte Crates und heruntergeladene Pakete bleiben in
  `target/xbps/cache/`. Weil `git archive` allen Dateien die Zeit des
  Commits gibt und cargo nach Zeitstempeln entscheidet, setzt `build.sh`
  alle Quelldateien nach dem Auspacken auf „jetzt“: die eigenen Crates
  werden immer neu übersetzt, nie aus dem Bau eines anderen Stands (etwa
  `NIWOE_ALLOW_DIRTY`) übernommen; fremde Crates bleiben im Cache.
- **Nicht xbps-src selbst, aber dieselben Vorlagen.** `build-in-void.sh`
  liest `packaging/srcpkgs/*/template`, ruft `do_install` und die
  `pkg_install` der Unterpakete mit denselben `v*`-Helfern auf, trägt
  Bibliotheken als Abhängigkeiten ein, schreibt das `INSTALL`-Skript für
  `make_dirs` wie xbps-src (Trigger `mkdirs` aus `xbps-triggers`) und ruft
  `xbps-create`. Das braucht keinen void-packages-Baum (rund 1 GB) und
  keinen Chroot, und eine Vorlage ist die einzige Beschreibung jedes
  Pakets. Unterschiede zu xbps-src: keine `-dbg`-Pakete, Abhängigkeiten
  auf Bibliotheken mit der installierten statt der kleinsten Version.
- **In void-packages einhängen** (nicht ausprobiert): die Verzeichnisse
  aus `packaging/srcpkgs/` nach `void-packages/srcpkgs/` kopieren, nach
  dem Tag `v<version>` `xgensum -i niwoe-shell` (setzt `checksum`), dann
  `./xbps-src pkg niwoe-desktop`. `xlint` meldet für alle Vorlagen nichts.

Versionen: Alle Vorlagen tragen die Workspace-Version (Test
`packaging_guard`, und `build.sh` bricht sonst ab). Jede veröffentlichte
Änderung braucht eine höhere Version oder `revision`, sonst aktualisieren
installierte Systeme nicht.

## Katalog (`niwoe-catalog`)

Void liefert keine AppStream-Sammlung (STAND.md, „Store“). Viele Pakete
bringen aber selbst ihre Metainfo (`/usr/share/metainfo/*.xml`, älter
`/usr/share/appdata/`) und Symbole (`/usr/share/icons/hicolor/`,
`/usr/share/pixmaps/`) mit. Daraus baut `packaging/catalog/generate.sh` die
Daten des Stores, wie Fedora und Debian mit appstream-generator: **auf dem
Build-Rechner, nicht beim Nutzer.**

```sh
packaging/catalog/generate.sh                    # alle Pakete aus katalog.tsv → target/catalog/catalog/
packaging/catalog/generate.sh "" /tmp/x gimp vlc # nur diese, nach /tmp/x/catalog/
python3 -I packaging/catalog/test_appstream.py   # Tests des Lesers (Standardbibliothek)
```

Ablauf (`generate.py`, Python 3.14 nur mit Standardbibliothek, im per
Digest festgelegten Void-Abbild mit `python3`, `ImageMagick`,
`librsvg-utils` und `openssl` aus den offiziellen Repos):

1. `xbps-install -S` gleicht den Index ab (Schlüssel aus dem Abbild).
2. Je Paket aus `katalog.tsv`: Version, Architektur, Quelle und SHA256 aus
   dem Index (`xbps-query -R -S`); nur `repo-default.voidlinux.org`.
3. `.xbps` und `.sig2` mit `xbps-fetch` nach `target/catalog-cache/`
   (bleibt, ein zweiter Lauf lädt nichts). **Vor dem Lesen** muss die
   SHA256 der im Index entsprechen und die `.sig2` eine gültige
   RSA-Signatur eines Schlüssels aus `/var/db/xbps/keys` sein (`openssl
   dgst -sha256 -verify`, dieselbe Prüfung, die xbps vor dem Entpacken
   macht). Nicht `xbps-install -D`: das lädt alle Abhängigkeiten mit
   (Gigabytes an Bibliotheken, die niemand liest).
4. Das zstd-tar wird im Speicher gelesen (`tarfile`), nur Metainfo,
   Desktop-Einträge und Symbole, Verweise innerhalb des Pakets aufgelöst.
   Nichts wird installiert, unter einem Namen aus dem Archiv geschrieben
   oder ausgeführt.
5. XML: Dokumente mit DOCTYPE, Entitäten, `xml-stylesheet` oder in
   UTF-16 werden abgelehnt, bevor expat sie sieht (ElementTree lädt ohnehin
   keine externen Entitäten; defusedxml gibt es in Void nicht).
6. Beschreibung: Deutsch, wenn jeder Absatz und mindestens die Hälfte der
   Aufzählungspunkte übersetzt sind (unübersetzte Punkte fallen weg), sonst
   Englisch; nie gemischt. Höchstens 1200 Zeichen, an Absatz- bzw.
   Satzgrenze gekürzt. Webseite aus der Metainfo (ohne `utm_`/`mtm_`),
   sonst aus der Void-Vorlage, nur http(s).
7. Symbol: Name aus dem Desktop-Eintrag der Metainfo (sonst dem sichtbaren
   des Pakets); zuerst das SVG aus `hicolor/scalable`, sonst das größte PNG
   ab 64 px (größer als 256 px: mit ImageMagick verkleinert), sonst
   `pixmaps`. Ein SVG mit `<script>`, `foreignObject`, Ereignis-Attributen,
   `href`/`url()` auf etwas anderes als `#…` oder ein eingebettetes PNG/JPEG,
   `@import` oder über 1 MiB wird abgelehnt, dann gilt das nächste.
   Programme aus `nonfree` oder mit unfreier Lizenz bekommen kein Symbol.
8. Pakete, deren Daten in einem anderen Paket liegen, stehen in
   `DATA_PACKAGES` (`libreoffice` → `libreoffice-common` mit dem Symbol
   der Startmitte, ohne Metainfo, die es nur je Modul gibt; `audacious`,
   `wireshark-qt`, `transmission-gtk`, `deluge-gtk`). Nicht gelesen:
   `0ad-data`, `xonotic-data` (1,6 und 1,1 GB).

Ausgabe `catalog/` (Vertrag mit dem Lader der Shell):

- `details.tsv`: UTF-8, je Paket mit Beschreibung eine Zeile, Tabulatoren:
  `paket`, `homepage`, `metadata_license`, `beschreibung`, `sprache`
  (`de`/`en`). Absätze durch die zwei Zeichen `\n`, Aufzählungspunkte als
  Absätze mit „• “. Ohne Kopfzeile; Pakete ohne Beschreibung fehlen.
- `icons/<paket>.svg` oder `.png`, höchstens eine Datei je Paket.
- `QUELLEN.md`: je Paket Version, Lizenz des Programms (gilt für das
  Symbol), Metadaten-Lizenz (gilt für die Beschreibung), Herkunftsdateien,
  Hinweise.

Eine Probe von fünf Paketen liegt in `packaging/catalog/beispiel/`; sonst
kommen die erzeugten Daten nicht ins Repo.

**Lauf vom 21.12.2026** (115 Pakete): Beschreibung deutsch 59, englisch
38, ohne 18 (keine Metainfo in Voids Paket, u. a. Firefox, Thunderbird,
Chromium, Signal; LibreOffice nur je Modul); Symbol 113, ohne 2
(`hedgewars` nur XPM, `pcmanfm` nutzt ein Theme-Symbol). Erster Lauf: 2,36
GB geladen (120 Pakete), 127 s; ein Lauf mit vollem Cache 25 s. Ergebnis
2,9 MB, als Paket 1,5 MB. Metadaten-Lizenzen: 85 × CC0-1.0, sonst
CC-BY(-SA), GFDL, GPL-or-GFDL; alle Programme frei.

In void-packages wäre `catalog/` ein eigenes Distfile (als Tarball neben
dem Release), weil xbps-src während des Baus kein Netz hat.

## Signieren

```sh
packaging/sign.sh             # signiert target/xbps/repo
```

`xbps-rindex --sign` (Index) und `--sign-pkg` (je Paket eine `.sig2`) laufen
in einem Wegwerf-Container des per Digest festgelegten Abbilds: ohne Netz,
ohne Capabilities, `no-new-privileges`, Wurzel nur lesbar; der private
Schlüssel ist dort nur als einzelne Datei schreibgeschützt eingehängt und
wird nie kopiert. `sign.sh` bricht ab, wenn der Schlüssel fehlt, nicht
Modus 600 hat oder nicht zum öffentlichen Schlüssel im Repo passt.

Danach prüft `sign.sh` auf dem Rechner selbst, ohne dem Container zu
trauen: keine Datei verschwunden, nur einfache Dateien mit einfachen
Namen, keine neue Datei außer je Paket einer `.sig2`, die genau 512 Byte
hat und mit dem vertrauten öffentlichen Schlüssel prüft (`openssl dgst
-sha256 -verify`), jedes Paket byteweise unverändert, im Index dieselben
Teile wie vorher, `index.plist` und `stage.plist` unverändert und
`index-meta.plist` byteweise genau so, wie `xbps-rindex` sie für diesen
Schlüssel und Unterzeichner schreibt. Sonst werden die neuen Dateien
entfernt, der alte Index zurückgelegt, und nichts darf veröffentlicht
werden. So kann auch ein manipuliertes Abbild weder den Schlüssel im Repo
ablegen noch etwas anderes signieren lassen, ohne dass es auffällt.

`packaging/test-sign.sh` prüft das mit einem Wegwerf-Schlüssel in einem
temporären Verzeichnis (nie mit dem echten): eine saubere Signatur geht
durch, ein Abbild ohne Digest wird abgelehnt, und fünf manipulierte
Signier-Abbilder (Schlüssel als neue Datei, Schlüssel an eine Signatur
gehängt, Paket verändert, Link hinterlassen, Schlüssel in
`index-meta.plist` versteckt) fallen alle auf (20.12.2026, alle bestanden).
Für `verify.sh` mit einem Test-Schlüssel: `NIWOE_REPO_TRUSTED=<plist>`.

## Schlüsselverwaltung

- **Privater Schlüssel:** `~/.config/niwoe/niwoe-repo-signing.pem` auf dem
  Rechner des Nutzers (RSA 4096, PEM; Verzeichnis 700, Datei 600), erzeugt
  am 20.12.2026 mit `packaging/keygen.sh`. Nie in Git, in Commits, Berichten,
  Ausgaben, Container-Abbildern oder der VM. `.gitignore` schließt `*.pem`,
  `*.key` usw. aus, der Test `packaging_guard` schlägt bei privaten
  Schlüsseln (auch base64 in einer plist) und Schlüssel- oder Paketdateien
  irgendwo im Arbeitsbaum fehl.
- **Öffentlicher Schlüssel:** `packaging/keys/niwoe-repo.plist`, genau die
  Datei, die xbps beim Vertrauen anlegt. Auf einem Rechner liegt sie als
  `/var/db/xbps/keys/<Fingerabdruck>.plist`.
- **Fingerabdruck:** `bc:e2:90:b2:66:f9:4d:8f:35:02:81:1c:4c:55:c3:c5`
  (so zeigt ihn `xbps-install` beim ersten Abgleich; nachrechnen mit
  `packaging/fingerprint.sh packaging/keys/niwoe-repo.plist`).
- **Sicherung:** Der Nutzer legt die Datei in KeePass ab (als Anhang; dazu
  den Fingerabdruck). Wiederherstellen: Datei an den alten Ort, `chmod 700
  ~/.config/niwoe`, `chmod 600` auf die Datei; `sign.sh` prüft, ob sie
  passt. Der Schlüssel hat keine Passphrase (die Datei ist die Sicherung);
  eine Passphrase ginge mit `openssl genrsa -aes256` und `XBPS_PASSPHRASE`
  beim Signieren.
- **Verlust:** Neue Pakete lassen sich nicht mehr mit dem vertrauten
  Schlüssel signieren. Neuen Schlüssel mit `keygen.sh` erzeugen (anderer
  Pfad), `niwoe-repo.plist` ersetzen. Bestehende Rechner fragen beim
  nächsten Abgleich, ob sie dem neuen Schlüssel trauen; der Fingerabdruck
  muss auf einem zweiten Weg (nicht über das Repo) bekannt sein, und die
  alte Datei unter `/var/db/xbps/keys/` wird gelöscht.
- **Geplanter Tausch oder Verdacht auf Diebstahl:** wie Verlust, aber
  vorher mit dem alten Schlüssel ein Paket ausliefern, das den neuen
  öffentlichen Schlüssel nach `/var/db/xbps/keys/` legt (so macht es Void
  mit dem Paket `xbps`). Bei Diebstahl zusätzlich den alten Schlüssel auf
  allen Rechnern entfernen; Pakete, die damit signiert sind, gelten nicht
  mehr.

## Repo auf einem Rechner einbinden

```sh
# Vertrauen ohne Rückfrage, wie der Installer es macht:
cp niwoe-repo.plist /var/db/xbps/keys/bc:e2:90:b2:66:f9:4d:8f:35:02:81:1c:4c:55:c3:c5.plist
echo 'repository=https://github.com/quompacc/niwoe-shell/releases/download/current' > /etc/xbps.d/20-niwoe.conf
xbps-install -S niwoe-desktop
```

Ohne vorab hinterlegten Schlüssel fragt `xbps-install -S` einmal, ob es dem
Schlüssel „NIWOE“ mit obigem Fingerabdruck trauen soll. xbps prüft
Signaturen nur bei Repos über HTTP(S); ein lokales Verzeichnis als
`repository=` wird nicht geprüft (darum dient die Prüfung unten einen
HTTP-Server).

Danach (bis der Installer es tut): `niwoe-greetd` einschalten und
`agetty-tty1` aus (Meldung von `niwoe-greeter`), die Schritte aus der Meldung
von `niwoe-boot`, Tastaturbelegung in `/etc/niwoe/niri/keyboard.kdl`.

**Umstieg der Test-VM** (dort liegt alles von Hand unter `/usr/local`):
vor dem Installieren `/usr/local/bin/niwoe-*` und
`/usr/local/share/niwoe/themes` entfernen, sonst gewinnen die alten
Programme über `PATH` und `XDG_DATA_DIRS`. Nicht gemacht; die VM gehört dem
Zweig des Update-Dienstes.

## Wo das Repo liegt

Öffentlich auf GitHub (Entscheidung des Nutzers, 22.12.2026): die Dateien
**eines** Releases mit dem festen Tag `current` in `quompacc/niwoe-shell`,
Adresse `https://github.com/quompacc/niwoe-shell/releases/download/current`.
xbps folgt der Weiterleitung von GitHub und übernimmt die Zeit der Datei
(im Container geprüft). Nicht Pages: dort lägen alle Paketstände für immer
in der Git-Historie.

- `niwoe-repo` (Teil von `niwoe-desktop`) bringt die Adresse
  (`/usr/share/xbps.d/20-niwoe.conf`) und den öffentlichen Schlüssel mit.
  `20-` steht hinter Voids Quellen: gleichnamige Pakete kommen immer von
  Void. Abschalten: leere Datei `/etc/xbps.d/20-niwoe.conf`.
- Neue Fassung veröffentlichen: Version in `Cargo.toml` und allen Vorlagen
  erhöhen, committen, pushen, CI abwarten, dann

  ```sh
  packaging/build.sh && packaging/sign.sh && packaging/verify.sh
  packaging/publish.sh --check    # prüft alles, lädt nichts hoch
  packaging/publish.sh
  ```

  `publish.sh` lehnt ab: uncommittete Dateien, einen Stand, der nicht main
  auf GitHub ist, Pakete aus einem anderen Commit, fehlende oder falsche
  Signaturen und eine schon veröffentlichte Version mit anderem Inhalt. Der
  Index kommt zuletzt. Ältere Pakete bleiben liegen (Rückweg).
- Lizenztexte der eingebauten Crates und der Schrift liegen in
  `/usr/share/licenses/<paket>/THIRD-PARTY.txt` (`packaging/licenses.sh`).

## Geprüft (nur im Container)

`packaging/verify.sh` installiert das signierte Repo in einem frischen
`void-glibc-full`-Container über einen HTTP-Server darin, mit dem
öffentlichen Schlüssel vorab in `/var/db/xbps/keys/`. Ergebnis am
20.12.2026: alle Prüfungen bestanden.

- Abgleich ohne Rückfrage (Schlüssel vertraut), Trockenlauf löst
  `niwoe-desktop` mit allen Abhängigkeiten auf.
- `xbps-install -y niwoe-desktop`: jedes NIWOE-Paket „verifying RSA
  signature“, installiert; `xbps-pkgdb -a` sauber; alle Bibliotheken der
  Programme gefunden (`ldd`).
- Paketdienst: `/usr/libexec/niwoe-pkgd` 755 root und nicht im `PATH`,
  D-Bus- und polkit-Dateien 644 root. Mit einem Systembus im Container:
  `GetState` als gewöhnlicher Benutzer startet den Dienst über die
  Aktivierung, er läuft als root; `CheckUpdates` und `Remove` ohne aktive
  Sitzung lehnt polkit ab (`AccessDenied`), `-y` als Paketname lehnt der
  Dienst vor polkit ab (`InvalidArgs`), ein Benutzer kann den Busnamen
  nicht besitzen, und nichts wurde installiert.
- Rechte und Besitzer: Programme 755 root, `/var/cache/niwoe-greeter` 700
  `_greeter`, `/var/lib/niwoe/appearance` 1777 root, Dienstskript 755,
  PAM-Datei 644; PipeWire-Links lösen auf; jede NIWOE-Datei hat genau einen
  Besitzer; greetds eigene Datei unverändert.
- `niri validate` nimmt `config.kdl` und `greeter.kdl` an, alle Skripte
  lassen sich lesen (`sh -n`), `greetd --config` gibt es, die Meldung des
  Logins erscheint, der Dienst ist nicht eingeschaltet.
- Eine geänderte `/etc/niwoe/niri/config.kdl` übersteht ein
  Neuinstallieren.
- `xbps-remove -R niwoe-desktop`: danach kein Pfad mit „niwoe“ mehr (außer
  Repo-Eintrag und Schlüssel des Tests), `xbps-pkgdb -a` sauber. Vom
  Benutzer geänderte Konfigurationsdateien behält xbps beim Entfernen (so
  gewollt); der Benutzer `_greeter` bleibt (gehört greetd).
- Abgelehnt (insgesamt 53 Prüfungen, alle bestanden; zuletzt 20.12.2026
  mit Paketdienst, signiert mit einem Wegwerf-Schlüssel): ein um ein Byte
  verändertes Paket („the RSA signature is not valid“), Pakete mit Signaturen eines
  anderen Schlüssels (ebenso), ein unsignierter Index mit verändertem Paket
  (xbps übergeht das Repo ganz, „not found in repository pool“), ein Index
  eines fremden Schlüssels (xbps fragt, Antwort „n“, nichts installiert).

Nicht geprüft: ein laufendes System. Kein Start, kein Login über den
Paket-Dienst, keine Plymouth- oder GRUB-Wirkung, kein `update-grub`, kein
Update von einer älteren Paketversion, kein Bau mit xbps-src selbst, keine
Installation in der VM oder auf echter Hardware.

## Was der Installer (`niwoe-os`) übernimmt

- Öffentlichen Schlüssel und Repo-Eintrag setzen (oder das Paket
  `niwoe-repo`, sobald es eine URL gibt), `niwoe-desktop` installieren.
- Dienste: `dbus`, `elogind`, `NetworkManager`, `niwoe-greetd` an,
  `agetty-tty1` aus, kein `seatd`.
- Boot: `plymouthd.conf`, Zeilen in `/etc/default/grub`,
  `dracut --force`, `update-grub`, `boot_success=1` (Meldung von
  `niwoe-boot`).
- `/etc/niwoe/niri/keyboard.kdl` (Tastatur des Systems), optional
  `/etc/niwoe/config.toml` (Modus des Systems).
- `kernel.sysrq=0` (sonst erreicht Alt+Druck niri nicht).
- Paketauswahl „Einsatzfertiges System“ (oben unter „Abhängigkeiten“).
- Zeiger Breeze: eigenes Paket `niwoe-cursors-breeze` (Lizenzprüfung offen,
  STAND.md); bis dahin fehlt es in den Paketen.

## Abgleich: in der VM von Hand eingespielt (STAND.md)

| Von Hand in der VM | Jetzt |
|---|---|
| Programme in `/usr/local/bin` (Shell, Sperre, polkit-Agent, `niwoe-ctl`, Login, Werkzeug, `niwoe-session`, `niwoe-greeter-session`) | Paket (`/usr/bin`) |
| Themes in `/usr/local/share/niwoe/themes` | Paket (`/usr/share/niwoe/themes`) |
| `/etc/niwoe/niri/config.kdl`, `greeter.kdl`, `/etc/niwoe/kitty/kitty.conf` | Paket (`conf_files`) |
| `/etc/xdg-desktop-portal/niri-portals.conf` | Paket |
| `~/.config/mimeapps.list` (Abnahme „Leere Zuordnungen ergänzen“) | Vorgaben im Paket: `/etc/xdg/niwoe-mimeapps.list` |
| `/etc/pam.d/niwoe-lock` | Paket |
| `/etc/pipewire/pipewire.conf.d/` (WirePlumber, Pulse) | Paket (`niwoe-shell`) |
| `/etc/sv/niwoe-greetd/run` | Paket, dazu Log-Dienst |
| `/etc/greetd/config.toml` mit `niwoe-greeter` | ersetzt durch `/etc/niwoe/greetd/config.toml` im Paket; greetds Datei bleibt unberührt |
| `/var/cache/niwoe-greeter`, `/var/lib/niwoe/appearance` | Paket (`make_dirs`) |
| Plymouth-Thema, GRUB-Skripte, `shutdown.d` | Paket (`niwoe-boot`) |
| `/usr/share/wallpapers/niwoe/` | nicht mehr: nur die zwei Bilder der Themes (Nutzer, 21.12.2026) |
| `plymouthd.conf`, Zeilen in `/etc/default/grub`, `rc.conf`, `dracut`, `update-grub`, `boot_success` | nicht: nur Beispiele, Installer |
| Dienst `niwoe-greetd` an, `agetty-tty1` aus | nicht: Installer (Meldung im Paket) |
| `/etc/niwoe/niri/keyboard.kdl` | nicht: Installer |
| `/etc/niwoe/niri/outputs.kdl`, `local.kdl`, Autologin, `sudoers.d`, `elogind/sleep.conf.d`, VNC-Ausgang, Sicherungen `*.vor-*` | nicht: nur VM |
| Breeze-Zeiger in `/usr/share/icons` | nicht: `niwoe-cursors-breeze` offen |
| `kernel.sysrq=0` (nur bis Neustart) | nicht: Installer |
| Laufzeitpakete (kitty, Schriften, qt5ct/qt6ct, papirus, brightnessctl, playerctl, swayidle, wf-recorder, ffmpeg6, greetd, tuigreet, plymouth, Portale, NetworkManager, PipeWire) | Metapaket `niwoe-desktop` bzw. Abhängigkeiten |
| Programme der Abnahme (firefox, Thunar, loupe, papers, mpv, …), `libnotify` | nicht: Paketauswahl `niwoe-os` |
