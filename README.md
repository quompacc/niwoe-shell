# NIWOE Shell

Desktop-Shell für NIWOE: Leiste, Hub, Einstellungen, Benachrichtigungen,
Sperrbildschirm und Passwortabfrage. Geschrieben in Rust, läuft als normaler
Wayland-Client unter dem Compositor [niri](https://github.com/YaLTeR/niri) auf
Void Linux.

Status: in Entwicklung, noch kein Download. Phasen 1 bis 5 sind gebaut und
in einer Test-VM unter niri geprüft; der aktuelle Stand steht in
[`docs/STAND.md`](docs/STAND.md). Projektseite:
<https://quompacc.github.io/niwoe/>.

## Crates

| Crate | Aufgabe |
|---|---|
| `niwoe-shell` | Leiste, Hub, Einstellungen, Schnelleinstellungen, Benachrichtigungen, Tray |
| `niwoe-lock` | Sperrbildschirm |
| `niwoe-polkit` | Passwortabfrage (polkit-Agent) |
| `niwoe-config` | Konfiguration lesen und schreiben |
| `niwoe-ui` | gemeinsame UI-Bausteine |
| `niwoe-tokens` | einzige Quelle für Farben, Radien, Abstände, Schriften |
| `niwoe-niri` | einzige Stelle, die niri kennt (Ereignisstrom, Aktionen) |
| `niwoe-ctl` | Kommandozeile für niri-Tastenkürzel, spricht mit der Shell |
| `niwoe-app-catalog` | installierte Programme |
| `niwoe-freetype` | Schriftdarstellung |

## Bauen

Nur unter Linux. Benötigt werden unter anderem libclang, wayland, xkbcommon,
freetype, dbus und PAM (Paketliste für Void in `.github/workflows/ci.yml`).

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Dokumente

- [docs/UEBERGABE.md](docs/UEBERGABE.md): verbindlicher Plan und Phasen
- [docs/HERKUNFT.md](docs/HERKUNFT.md): woher der Code stammt
- [docs/DESIGN.md](docs/DESIGN.md): Designregeln
- [docs/messwerte.md](docs/messwerte.md): Messwerte pro Phase
- [docs/STAND.md](docs/STAND.md): aktueller Stand und nächster Schritt

## Lizenz

GPL-3.0-or-later, siehe [LICENSE](LICENSE).
