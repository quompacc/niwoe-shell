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

| | Ausgangswert | Phase 0 | Phase 1 | Ziel |
|---|---|---|---|---|
| RSS der Shell | 82 MB (sway, headless, laut Übergabe) | nicht gemessen | 96 MB | unter 60 MB |
| CPU im Leerlauf | – | nicht gemessen | 0,8 % (0,5 s CPU in 60 s) | praktisch 0 % |

Phase 1: niri 26.04 in der VM (virgl), Release-Build, Hub offen, gemessen
über `/proc/<pid>/status` (VmRSS) und `/proc/<pid>/stat` (utime+stime)
während 60 s ohne Eingabe. Die CPU-Last kommt vom Polling-Ersatz, solange
der alte IPC-Socket fehlt.

## Build und Tests

| | Phase 0 (WSL Ubuntu) | Fedora-Host |
|---|---|---|
| Tests bestanden / fehlgeschlagen / ignoriert | 760 / 0 / – | 760 / 0 / 1 |
| `cargo clippy` (erster Lauf) | – | 11,5 s |
| `cargo test --workspace` (nach clippy) | – | 17,4 s |
