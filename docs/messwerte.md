# Messwerte

Ziele aus `UEBERGABE.md` Abschnitt 10. Pro Phase eine neue Zeile.

## Codezeilen ohne Tests

Gezählt: `.rs`-Zeilen ohne Leer- und Kommentarzeilen, ohne `tests/`,
`examples/`, Dateien mit `tests` im Namen und `#[cfg(test)] mod …`-Blöcke.
Ziel: unter 45.000 für den gesamten Desktop.

| Crate | Phase 0 |
|---|---:|
| `niwoe-shell` | 38.678 |
| `niwoe-config` | 3.999 |
| `niwoe-ui` | 2.450 |
| `niwoe-polkit` | 1.605 |
| `niwoe-lock` | 1.309 |
| `niwoe-tokens` | 1.113 |
| `niwoe-ipc` | 920 |
| `niwoe-app-catalog` | 418 |
| `niwoe-freetype` | 218 |
| **Summe** | **50.710** |

Der Raum-Code wird erst in Phase 2 entfernt.

## Crate-Abhängigkeiten

Externe Crates, gezählt mit `cargo tree --workspace` (eindeutige Name+Version).

| | Phase 0 |
|---|---:|
| normal | 158 |
| normal + build + dev | 176 |
| Pakete in `Cargo.lock` (inkl. 9 eigene) | 234 |

## Speicher und CPU im Leerlauf

| | Ausgangswert | Phase 0 | Ziel |
|---|---|---|---|
| RSS der Shell | 82 MB (sway, headless, laut Übergabe) | nicht gemessen | unter 60 MB |
| CPU im Leerlauf | – | nicht gemessen | praktisch 0 % |

Gemessen wird ab Phase 1 unter niri in der VM.

## Build und Tests

| | Phase 0 (WSL Ubuntu) | Fedora-Host |
|---|---|---|
| Tests bestanden / fehlgeschlagen / ignoriert | 760 / 0 / – | 760 / 0 / 1 |
| `cargo clippy` (erster Lauf) | – | 11,5 s |
| `cargo test --workspace` (nach clippy) | – | 17,4 s |
