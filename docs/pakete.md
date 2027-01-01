# Pakete und signiertes Repo

Stand 30.12.2026. Alles von NIWOE wird als Arch-Paket (`pacman`) gebaut und
kommt aus einem eigenen, signierten Repo. Alles andere kommt aus core und
extra von Arch, nichts aus dem AUR; Flathub nur auf Wunsch
([flatpak.md](flatpak.md)). ISO und Installer gehören nach `niwoe-os`; hier
steht, was die Pakete enthalten, wie sie gebaut und signiert werden und was
der Installer übernimmt.

## Zuschnitt

Eine Version für alle (die des Workspace, `Cargo.toml`). Wenige Pakete,
getrennt nur, wo es einen Grund gibt:

| Paket | Inhalt | Abhängigkeiten (außer Bibliotheken und Shell-Werkzeugen) |
|---|---|---|
| `niwoe-shell` | `niwoe-shell`, `niwoe-ctl`, `niwoe-lock`, `niwoe-polkit-agent`, `niwoe-screenshot`, `niwoe-session`; `niwoe-session.target` für die Dienste des Benutzers; Themes `/usr/share/niwoe/themes/{dark,light}` mit je einem Hintergrundbild; Vorlagen `/etc/niwoe/niri/config.kdl`, `/etc/niwoe/kitty/kitty.conf` und ihre Prüfsummen in `/usr/share/niwoe/`; `/etc/xdg-desktop-portal/niri-portals.conf`; Standardprogramme der Sitzung `/etc/xdg/niwoe-mimeapps.list`; `/etc/pam.d/niwoe-lock` und `niwoe-yubikey`; WirePlumber-Regel `50-niwoe-outputs.conf`; Adresse und Schlüssel von Flathub für den Store; Startmenüeinträge für Einstellungen und Store; `/usr/libexec/niwoe-set-full-name` und `niwoe-set-clock` (root über polkit, nicht im `PATH`) und `/usr/bin/niwoe-yubikey` mit ihren polkit-Aktionen | `niri dbus polkit systemd pipewire pipewire-pulse wireplumber shadow tzdata xdg-user-dirs` |
| `niwoe-greeter` | `niwoe-greeter`, `niwoe-greeter-session`, `/etc/niwoe/niri/greeter.kdl`, `/etc/niwoe/greetd/config.toml`, `/etc/pam.d/niwoe-greetd`, `niwoe-greetd.service`; `niwoe-greeter.conf` für systemd-tmpfiles legt `/var/cache/niwoe-greeter` (0700 `greeter`) und `/var/lib/niwoe/appearance` (1777 root) an | `niwoe-shell` (gleiche Version), `greetd greetd-tuigreet niri inter-font systemd`; wahlweise `gnome-keyring` |
| `niwoe-boot` | Plymouth-Thema `/usr/share/plymouth/themes/niwoe/`; `/etc/grub.d/{01_niwoe_lock,05_niwoe,09_niwoe_linux}`; dracut-Modul `90niwoe-boot`; `niwoe-kernel` mit den Hooks `90-niwoe-kernel` und `91-niwoe-initramfs`, Links auf `/dev/null` in `/etc/pacman.d/hooks/` statt der Hooks von dracut; `niwoe-boot-success` mit Unit; Beispiele in `/usr/share/niwoe/boot/`: `plymouthd.conf`, `grub-default.cfg` ([login-und-boot.md](login-und-boot.md)) | `niwoe-greeter` (gleiche Version), `dracut grub plymouth pacman systemd` |
| `niwoe-pkgd` | Paketdienst `/usr/libexec/niwoe-pkgd` (nicht im `PATH`) mit Unit, D-Bus- und polkit-Dateien; `/usr/bin/niwoe-rollback`, `/etc/grub.d/42_niwoe_snapshots`, Hook `95-niwoe-snapshots` ([update-dienst.md](update-dienst.md)) | `btrfs-progs cpio dbus kernel-modules-hook pacman pacman-contrib polkit systemd`; wahlweise `grub` |
| `niwoe-preview` | Vorschau für Bilder, PDF, Word, Excel, 3D, Text und Markdown `/usr/bin/niwoe-preview`, `/usr/share/applications/org.niwoe.{Preview,Viewer}.desktop`, kleine Bilder für den Dateimanager `/usr/share/thumbnailers/niwoe-preview.thumbnailer` ([vorschau.md](vorschau.md), [bildvorschau.md](bildvorschau.md)) | `7zip bubblewrap ttf-dejavu desktop-file-utils ffmpeg libheif poppler xdg-utils` |
| `niwoe-player` | Medienspieler `/usr/bin/niwoe-player`, `/usr/share/niwoe/player/niwoe.lua`, `/usr/share/applications/org.niwoe.Player.desktop` ([medienspieler.md](medienspieler.md)) | `bubblewrap desktop-file-utils mpv mpv-mpris` |
| `niwoe-music` | Musiksammlung `/usr/bin/niwoe-music`, `/usr/share/applications/org.niwoe.Music.desktop` ([musik.md](musik.md)) | `desktop-file-utils mpv mpv-mpris yt-dlp quickjs-ng curl` |
| `niwoe-passwords` | Passwortmanager `/usr/bin/niwoe-passwords`, `/usr/share/applications/org.niwoe.Passwords.desktop`, Dateityp `/usr/share/mime/packages/niwoe-passwords.xml` ([passwoerter.md](passwoerter.md)) | `desktop-file-utils shared-mime-info xdg-desktop-portal xdg-utils util-linux libfido2` |
| `niwoe-mail` | Mailprogramm `/usr/bin/niwoe-mail`, `/usr/bin/niwoe-mail-page` (zeichnet gestaltete Mails in der Sandbox), `/usr/share/applications/org.niwoe.Mail.desktop` ([mail.md](mail.md)) | `bubblewrap ca-certificates curl desktop-file-utils inter-font gnome-keyring libsecret shared-mime-info sqlcipher webkit2gtk-4.1 xdg-utils`, auf Wunsch `mesa` |
| `niwoe-portal` | Portal-Backend `/usr/libexec/xdg-desktop-portal-niwoe` (nicht im `PATH`, läuft als Benutzer) mit Benutzer-Unit, D-Bus-Datei `/usr/share/xdg-desktop-portal/portals/niwoe.portal` | `dbus systemd xdg-desktop-portal xdg-desktop-portal-gtk nautilus breeze-icons shared-mime-info` |
| `niwoe-compositor` | Der eigene Kompositor neben niri: `/usr/bin/niwoe-compositor`, `/usr/libexec/niwoe-compositor-start`, `/etc/xdg-desktop-portal/niwoe-portals.conf`, `/etc/xdg/xdg-desktop-portal-wlr/NIWOE`. Quelle in einem eigenen Repo | `niwoe-shell` (gleiche Version), `libinput mesa seatd systemd xwayland-satellite xdg-desktop-portal xdg-desktop-portal-gtk xdg-desktop-portal-wlr` |
| `niwoe-catalog` | Daten des Stores `/usr/share/niwoe/catalog/`: `details.tsv`, `icons/<paket>.svg\|png`, `QUELLEN.md` (erzeugt, siehe „Katalog“), `any` | keine |
| `niwoe-cursors` | Mauszeiger KDE Breeze, dunkel und hell: `/usr/share/icons/NIWOE_Breeze{,_Light}`, unverändert aus KDEs Freigabe (`packaging/cursors/fetch.sh`, SHA-256 festgelegt), GPL-2.0-or-later, `any` | keine |
| `niwoe-keyring` | Öffentlicher Schlüssel und Adresse des NIWOE-Repos (`/etc/pacman.d/niwoe`), `any` | `pacman` |
| `niwoe-desktop` | Metapaket; dazu `80-niwoe.preset` (welche Dienste laufen) und `10-niwoe-resolved.conf`, `any` | die Pakete darüber und alles unten unter „Metapaket“ |

Warum so:

- **Sitzung in einem Paket.** Shell, Sperre, polkit-Agent, Werkzeug und
  `niwoe-ctl` laufen alle als der angemeldete Benutzer, kommen aus einem
  Commit und sind nur zusammen getestet. Getrennte Pakete brächten
  Versionsmischungen ohne Nutzen. Ein Absturz trennt schon heute die
  Prozesse, nicht die Pakete.
- **Login getrennt.** Läuft als `greeter` unter greetd, bringt einen
  Systemdienst und Systemverzeichnisse mit; wer nur die Sitzung will (z. B.
  mit tuigreet), braucht ihn nicht. Er hängt an `niwoe-shell`, denn nach
  der Anmeldung startet er `niwoe-session` und liest die Themes.
- **Boot getrennt.** Greift in den Start ein (GRUB-Skripte, Kernel in `/boot`,
  Initramfs). Hängt an `niwoe-greeter`, weil `05_niwoe` das GRUB-Menü nur
  versteckt, wenn der letzte Start den Login erreicht hat.
- **Paketdienst getrennt:** der einzige Dienst, der als root hinter polkit
  läuft ([update-dienst.md](update-dienst.md)). Eigenes Paket heißt eigenes
  Prüfen. Der Bus startet ihn, er ist nicht eingeschaltet.
- **Portal getrennt:** „Öffnen mit“ für xdg-desktop-portal; die Dateidialoge
  reicht es an `nautilus` weiter (`system/portal/README.md`). Die Sitzung
  nennt es in `niri-portals.conf` und `niwoe-portals.conf` vor gtk; fehlt das
  Paket, nimmt das Frontend gtk.
- **Katalog getrennt:** keine Programme, nur erzeugte Daten aus fremden
  Paketen mit deren Lizenzen; wird neu gebaut, wenn sich Beschreibungen
  oder Symbole ändern, ohne dass sich an der Shell etwas ändert. Fehlt er,
  zeigt der Store nur die Kurztexte aus `katalog.tsv`.
- **Kein eigenes Datenpaket für Themes.** Themes und Bilder (rund 22 MB) brauchen
  Shell, Sperre und Login gleichermaßen; sie liegen in `niwoe-shell`, an dem
  der Login ohnehin hängt.

Die Bauanleitungen liegen in `packaging/arch/<paket>/PKGBUILD`; was alle
teilen, steht in `packaging/arch/common.sh`. `niwoe-shell`, `niwoe-greeter`
und `niwoe-boot` kommen aus einem PKGBUILD. Hinweise nach der Installation
stehen in `niwoe-boot.install`.

### Fremde Dateien

Kein Paket ersetzt eine Datei eines anderen Pakets. Wo eine Einstellung in
einer Konfigurationsdatei eines fremden Pakets steht, liefert NIWOE sie nur
als Beispiel, und der Installer bzw. der Verwalter setzt sie:

| Einstellung | Fremde Datei (Paket) | Lösung |
|---|---|---|
| greetd startet den NIWOE-Login | `/etc/greetd/config.toml` (greetd) | eigene Datei `/etc/niwoe/greetd/config.toml` und eigene Unit `niwoe-greetd.service` |
| Plymouth-Thema `niwoe`, `ShowDelay=0` | `/etc/plymouth/plymouthd.conf` (plymouth) | Beispiel `plymouthd.conf`, dann `niwoe-kernel --alle` |
| Stiller Start, Kernel-Befehlszeile | `/etc/default/grub` (grub) | Beispiel `grub-default.cfg`, dann `grub-mkconfig -o /boot/grub/grub.cfg` |
| Fehlgeschlagener Start ohne root-Shell | `rd.shell` (dracut) | eigenes dracut-Modul in `/usr/lib/dracut/modules.d/` |
| Kernel mit Versionsnummer in `/boot` | Hooks von dracut in `/usr/share/libalpm/hooks/` | gleichnamige Links auf `/dev/null` in `/etc/pacman.d/hooks/`, eigene Hooks |
| Repo von NIWOE | `/etc/pacman.conf` (pacman) | `/etc/pacman.d/niwoe`; der Installer schreibt die Zeile `Include` |

Eigene Dateien in fremden Verzeichnissen (`/etc/grub.d/`,
`/etc/xdg-desktop-portal/`, `/etc/pam.d/`) sind Absicht: Dort lesen die
Programme Ergänzungen. `05_niwoe` wirkt ab dem nächsten `grub-mkconfig` (das
auch jedes Kernel-Update ausführt); ohne `niwoe-greetd` und
`niwoe-boot-success` käme dann bei jedem Start 10 s das Menü.

Dateien in `/etc` stehen als `backup` im PKGBUILD: pacman behält Änderungen
des Verwalters und legt die neue Fassung als `.pacnew` daneben.

## Dienste

Pakete schalten nichts selbst ein. `80-niwoe.preset` (Paket `niwoe-desktop`)
sagt, was läuft; der Installer wendet es mit `systemctl preset-all` im
Zielsystem an. Von selbst täte systemd das nur, wenn `/etc/machine-id` fehlt
oder `uninitialized` enthält; eine leere Datei gilt nicht als erster Start.

## Abhängigkeiten

Alle Namen stehen in core oder extra. Welche Pakete ein Programm zum Laufen
braucht, steht von Hand im PKGBUILD; `verify.sh` installiert alles in ein
frisches Arch und sucht nach fehlenden Bibliotheken.

Im Metapaket `niwoe-desktop` (was die Funktionen des Desktops brauchen):

| Paket | Wofür |
|---|---|
| `xwayland-satellite` | X11-Programme |
| `xdg-desktop-portal`, `-gtk` (`-wlr` über den Kompositor) | Portale laut `niwoe-portals.conf` (Dateidialog, Bildschirmfreigabe, Einstellungen) |
| `networkmanager` | Netzwerk-Seite und -Menü (`nmcli`) |
| `bluez`, `bluez-utils` | Bluetooth; `bluetoothctl` hat bei Arch ein eigenes Paket |
| `swayidle` | Leerlauf, Sperre im Leerlauf |
| `brightnessctl`, `playerctl` | Helligkeits- und Medientasten |
| `wl-mirror` | Zweiter Bildschirm zeigt das Bild des Hauptbildschirms |
| `wf-recorder`, `ffmpeg` | Bildschirmvideo im Werkzeug |
| `ptyxis`, `ttf-dejavu`, `ttf-nerd-fonts-symbols` | Standard-Terminal mit Schrift und Symbolen |
| `gnome-text-editor`, `gnome-calculator`, `resources` | Texteditor, Taschenrechner, laufende Programme und Auslastung (Nutzer, 31.12.2026) |
| `zed` | Entwicklungsumgebung, unverändert aus `extra`; Farben und Vorgaben schreibt die Shell ([zed.md](zed.md)) (Nutzer, 01.01.2027) |
| `vulkan-swrast` | Zed verlangt irgendeinen Vulkan-Treiber. Ohne ihn nähme pacman auf einem Rechner ohne Treiber den von NVIDIA |
| `inter-font`, `breeze-icons` | Schrift und Symbole der Shell |
| `qt6ct` | Qt-Programme im NIWOE-Design |
| `xdg-utils` | `xdg-open` für Programme |
| `wl-clipboard` | Zwischenablage für Terminalprogramme (`wl-copy`, `wl-paste`) |
| `cups` | Drucken |
| `restic` | Datensicherung |
| `fuse2` | AppImages |
| `flatpak` | Programme von Flathub, auf Wunsch |
| `pam-u2f` | YubiKey statt Passwort für `sudo` und Rechte-Dialog ([yubikey.md](yubikey.md)) |

Nicht im Metapaket, sondern Paketauswahl von `niwoe-os`: Programme (Browser
usw.), Codecs, Grafiktreiber und Firmware.

## Bauen

```sh
NIWOE_COMPOSITOR=../niwoe-compositor packaging/arch/build.sh            # alle Pakete
NIWOE_COMPOSITOR=../niwoe-compositor packaging/arch/build.sh niwoe-pkgd # nur diese
```

Ergebnis: `target/arch/repo/` mit den unsignierten Paketen (außerhalb von
Git; `.gitignore` und ein Test halten Pakete aus dem Baum).

- **Ein Paket ist immer ein Commit.** Gebaut wird aus `git archive` von
  diesem Repo und dem des Kompositors; mit offenen Änderungen baut
  `build.sh` nicht.
- **Feste Umgebung.** `packaging/arch/lock` legt das Container-Abbild (per
  Digest) und den Tag des Arch-Archivs fest, aus dem alle Pakete kommen,
  auch Rust. Mit jeder Ausgabe bewusst erneuern.
- **Netz nur zum Holen der Quellen** (`cargo fetch --locked`, Prüfsummen in
  den `Cargo.lock`); gebaut wird ohne. `cargo auditable` schreibt die Liste
  der Crates in jedes Programm.
- Alle Quelldateien bekommen vor dem Bau die Zeit „jetzt“: Cargo entscheidet
  nach Zeitstempeln und nähme sonst eigene Crates aus einem älteren Bau.
- `niwoe-catalog` entsteht nur mit `NIWOE_CATALOG_DIR` (von
  `packaging/catalog/generate.sh`), `niwoe-keyring` nur, wenn ein
  öffentlicher Schlüssel in `packaging/arch/keys` liegt. `niwoe-desktop`
  braucht beide.
- Lizenztexte der eingebauten Crates liegen in
  `/usr/share/licenses/<paket>/THIRD-PARTY.txt` (`packaging/licenses.sh`).

Versionen: Alle PKGBUILDs nehmen die Version des Workspace (Test
`packaging_guard`). Jede veröffentlichte Änderung braucht eine höhere Version
oder `NIWOE_PKGREL=2`, sonst aktualisieren installierte Systeme nicht.

## Katalog (`niwoe-catalog`)

Welche Programme der Store zeigt, steht von Hand in
`crates/niwoe-catalog/katalog.tsv`. Beschreibungen und Symbole dazu kommen
aus Archs Paket `archlinux-appstream-data`: Arch sammelt darin mit
appstream-generator, was die Programme aus core und extra selbst mitbringen.
Daraus baut `packaging/catalog/generate.sh` **auf dem Build-Rechner, nicht
beim Nutzer** die Daten des Stores.

```sh
packaging/catalog/generate.sh                    # alle Pakete aus katalog.tsv → target/catalog/catalog/
packaging/catalog/generate.sh "" /tmp/x gimp vlc # nur diese, nach /tmp/x/catalog/
python3 -I packaging/catalog/test_appstream.py   # Tests des Lesers (Standardbibliothek)
```

Ablauf (`generate.py`, nur Standardbibliothek, im per Digest festgelegten
Arch-Abbild aus `packaging/arch/lock` oder `NIWOE_ARCH_IMAGE`):

1. `pacman -Syu python libjxl archlinux-appstream-data`; pacman prüft die
   Signaturen.
2. Version, Lizenz und Webseite je Paket aus `pacman -Si`, nur core und
   extra. Fehlt dort ein Paket aus `katalog.tsv`, bricht der Lauf ab.
3. Die Komponente des Programms aus `core.xml.gz` und `extra.xml.gz`; bei
   mehreren die, die wie das Paket heißt (`COMPONENTS` für `calibre` und
   `libreoffice-fresh`). Dokumente mit DOCTYPE, Entitäten, `xml-stylesheet`
   oder in UTF-16 werden abgelehnt, bevor expat sie sieht.
4. Beschreibung: deutsch, wenn es sie ganz auf Deutsch gibt, sonst englisch;
   nie gemischt. Höchstens 1200 Zeichen, an Absatz- bzw. Satzgrenze gekürzt.
   Webseite ohne `utm_`/`mtm_`, nur http(s).
5. Symbol: das größte ab 64 px, höchstens 128 px, von `djxl` aus JPEG XL in
   PNG gewandelt. Programme mit unfreier Lizenz bekommen keins.

Ausgabe `catalog/` (Vertrag mit dem Lader der Shell):

- `details.tsv`: UTF-8, je Paket mit Beschreibung eine Zeile, Tabulatoren:
  `paket`, `homepage`, `metadata_license` (leer: Archs Daten nennen sie
  nicht), `beschreibung`, `sprache` (`de`/`en`). Absätze durch die zwei
  Zeichen `\n`, Aufzählungspunkte als Absätze mit „• “. Ohne Kopfzeile;
  Pakete ohne Beschreibung fehlen.
- `icons/<paket>.png` (der Lader nimmt auch `.svg`).
- `QUELLEN.md`: je Paket Version, Lizenz des Programms (gilt für das
  Symbol), Komponente, Herkunft, Hinweise.

Eine Probe von fünf Paketen liegt in `packaging/catalog/beispiel/`; sonst
kommen die erzeugten Daten nicht ins Repo.

**Lauf vom 30.12.2026** (114 Pakete, Daten vom 27.12.2026): Beschreibung
deutsch 62, englisch 51; ohne Daten nur `blueman`. 4 s, Ergebnis 1,5 MB.
Aus dem Katalog gefallen ist HexChat, das Arch nicht mehr hat.

**Was der Store beim Nutzer liest:** nur pacmans eigene Kopien unter
`/var/lib/pacman`, ohne root (`niwoe_catalog::pacman`): `-Qs`, `-Ss`, `-Qo`,
`-Si`, `-Sp`. Den Index holt allein der Paketdienst. „Signiert“ heißt eine
Quelle nur, wenn `pacman-conf` für sie `PackageRequired` und
`PackageTrustedOnly` meldet.

## Signieren

```sh
packaging/arch/sign.sh SCHLÜSSELORDNER   # signiert Pakete und Datenbank in target/arch/repo
```

Der private Schlüssel bleibt bei gpg auf dem eigenen Rechner, kein Container
sieht ihn. Die Datenbank (`niwoe.db`, `niwoe.files`) schreibt Archs `repo-add`
in einem Container ohne Netz; `sign.sh` vergleicht jede Prüfsumme darin mit
den Dateien, bevor es sie signiert, und prüft jede Signatur mit dem
öffentlichen Schlüssel aus `packaging/arch/keys`.

## Der Schlüssel

Angelegt am 31.12.2026, Fingerabdruck `4EFE B718 E350 1138 C920 338D 7CAA F6C4 233F B0CB`. Der Unterschlüssel zum
Signieren endet am 30.12.2028. So geht es:

1. `packaging/arch/keygen.sh ORDNER` fragt ein Passwort ab und legt zwei Schlüssel an: den Hauptschlüssel, der nur
   beglaubigt, und darunter einen zum Signieren, der nach zwei Jahren endet.
2. Den ganzen Ordner und das Passwort verschlüsselt sichern, am besten an zwei Orten, einer davon ohne Netz.
   `revoke.asc` getrennt davon: damit lässt sich der Schlüssel zurückziehen, auch wenn er verloren ist.
3. Zum Signieren einen zweiten Ordner anlegen, in dem nur der Unterschlüssel liegt, ohne Passwort. Damit signiert eine
   neue Version ohne Nachfrage (Wunsch des Nutzers, 31.12.2026). Der Hauptschlüssel bleibt mit Passwort, wo er ist, und
   tauscht den Unterschlüssel aus, falls der Rechner in fremde Hände gerät.
4. Den Inhalt von `ORDNER/public` nach `packaging/arch/keys` legen und committen. Das ist der öffentliche Teil.

Der Schlüssel gehört nie in git, einen Container, eine VM oder zu GitHub. Signiert wird nur auf dem eigenen Rechner.
`.gitignore` und der Test `packaging_guard` halten private Schlüssel aus dem Arbeitsbaum.
Verlängern oder wechseln: `niwoe-keyring` mit dem neuen Stand ausliefern, bevor der alte Unterschlüssel endet. Danach
nimmt kein System mehr etwas an, was noch damit signiert wird.

## Repo auf einem Rechner einbinden

`niwoe-keyring` bringt `/etc/pacman.d/niwoe` mit `SigLevel = Required`: Pakete **und** Datenbank müssen signiert sein.
Der Installer schreibt ans Ende von `/etc/pacman.conf`:

```
Include = /etc/pacman.d/niwoe
```

Vor der ersten Installation muss der Schlüssel bekannt sein: `pacman-key --add niwoe.gpg`, dann
`pacman-key --lsign-key FINGERABDRUCK`. Danach pflegt ihn das Paket.

Das Repo steht hinter denen von Arch, ersetzt also nie ein Paket von Arch. Ein selbst gebautes Sicherheitsupdate
([pflege.md](pflege.md)) braucht deshalb ein zweites Repo davor, das nur so lange etwas enthält, wie Arch
hinterherhinkt. Das gibt es noch nicht.

## Wo das Repo liegt

Die Adresse in `system/pacman/niwoe.conf`
(`https://github.com/quompacc/niwoe-shell/releases/download/arch`) ist noch
leer. `packaging/arch/publish.sh --check` prüft Stand, Herkunft, Signaturen und Liste und lädt nichts hoch; ohne
`--check` lädt es hoch, die Liste zuletzt. Mit einem Testschlüssel oder einem anderen Stand als `main` verweigert es.

## Prüfen

```sh
packaging/arch/verify.sh      # signiertes Repo, zwei frische Container
```

- **Installation:** alle Pakete lassen sich installieren, Dateien sind wie im
  Paket, der Schlüssel ist danach bekannt, keine Bibliothek fehlt, die Units
  sind gültig, das Preset schaltet die richtigen Dienste an und aus, die
  Verzeichnisse des Logins haben die richtigen Rechte, die PAM-Dateien finden
  ihre Module, die Startmenüeinträge sind gültig.
- **Gegenproben**, alles muss pacman ablehnen: ein verändertes Paket, auch mit
  passend veränderter Datenbank, fehlende Signaturen, Signaturen eines
  fremden Schlüssels, die Signatur eines anderen Pakets.

In VMs geprüft (30.12.2026): Start, Kernel-Update über den Paketdienst,
Rückkehr zu einem Snapshot, Installation aus dem Store. Noch nicht: echte
Hardware und der echte Schlüssel.

## Was der Installer (`niwoe-os`) übernimmt

- Schlüssel bekannt machen, `Include`-Zeile in `/etc/pacman.conf`,
  `niwoe-desktop` und die Paketauswahl installieren.
- Dienste: `systemctl preset-all`.
- Boot: `plymouthd.conf`, Zeilen in `/etc/default/grub`,
  `niwoe-kernel --alle`, `grub-mkconfig`, `boot_success=1`.
- `/etc/niwoe/niri/keyboard.kdl` (Tastatur des Systems), optional
  `/etc/niwoe/config.toml` (Modus des Systems).
- `kernel.sysrq=0` (sonst erreicht Alt+Druck niri nicht).
- Subvolumes, `@snapshots` mit `nosuid,nodev`; bei Verschlüsselung ein
  eigenes `/boot`.
- Das Konto root sperren.
