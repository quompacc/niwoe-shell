# NIWOE Shell

Desktop und Programme von NIWOE, einem Linux aus einem Guss: Leiste, Startmenü,
Einstellungen, Store, Anmeldung und Sperre, dazu Vorschau, Passwortmanager,
Musik und Medienspieler. Geschrieben in Rust, auf Arch Linux. Dateien, Terminal,
Texteditor und Taschenrechner kommen von GNOME und bekommen unsere Farben,
ebenso der Editor Zed.

Die Fenster zeichnet und ordnet der eigene Kompositor
[niwoe-compositor](https://github.com/quompacc/niwoe-compositor). Wer Kacheln und
Tastatur lieber mag, wählt beim Anmelden „NIWOE mit niri“; dieselbe Shell läuft auch
unter [niri](https://github.com/YaLTeR/niri).

Status: in Entwicklung, täglich in Benutzung, noch kein Download für alle. Der
aktuelle Stand steht in [`docs/STAND.md`](docs/STAND.md). Projektseite:
<https://quompacc.github.io/niwoe/>.

*English: the desktop shell and programs of NIWOE, a Linux built as one, with its own
compositor. More on the [project page](https://quompacc.github.io/niwoe/en/).*

## Crates

Die wichtigsten:

| Crate | Aufgabe |
|---|---|
| `niwoe-shell` | Leiste, Startmenü, Einstellungen, Store, Seitenleiste, Benachrichtigungen |
| `niwoe-greeter`, `niwoe-lock` | Anmeldung und Sperrbildschirm |
| `niwoe-portal` | „Öffnen mit“ (Dateimanager und Dateidialog sind GNOMEs `nautilus`) |
| `niwoe-preview` | Vorschau für Bilder, Texte, PDF, Word, Excel und 3D-Modelle |
| `niwoe-passwords`, `niwoe-vault` | Passwortmanager für KeePass-Datenbanken |
| `niwoe-mail` | Mailprogramm, im Aufbau |
| `niwoe-music`, `niwoe-player` | Musiksammlung und Medienspieler, beide mit mpv |
| `niwoe-screenshot` | Bildschirmfoto und Bildschirmvideo |
| `niwoe-backup` | Datensicherung mit restic |
| `niwoe-pkgd` | Pakete installieren und aktualisieren, mit Snapshot davor |
| `niwoe-polkit` | Passwortabfrage (polkit-Agent) |
| `niwoe-tokens`, `niwoe-ui`, `niwoe-scene` | gemeinsame Farben, Maße und Bausteine |
| `niwoe-config`, `niwoe-i18n` | Einstellungen lesen und schreiben, Texte auf Deutsch und Englisch |
| `niwoe-niri`, `niwoe-ctl` | Verbindung zum Kompositor, Kommandozeile für Tastenkürzel |

## Bauen

Nur unter Linux. Benötigt werden unter anderem wayland, xkbcommon,
freetype, fontconfig, SQLCipher und PAM (Paketliste für Arch in `.github/workflows/ci.yml`).

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Dokumente

- [docs/UEBERGABE.md](docs/UEBERGABE.md): verbindlicher Plan und Phasen
- [docs/HERKUNFT.md](docs/HERKUNFT.md): woher der Code stammt
- [docs/DESIGN.md](docs/DESIGN.md): Designregeln
- [docs/pakete.md](docs/pakete.md): Pakete, Bau und Signatur
- [docs/pflege.md](docs/pflege.md): bekannte Lücken prüfen und beurteilen
- [docs/messwerte.md](docs/messwerte.md): Messwerte pro Phase
- [docs/STAND.md](docs/STAND.md): aktueller Stand und nächster Schritt

## Lizenz

GPL-3.0-or-later, siehe [LICENSE](LICENSE).
