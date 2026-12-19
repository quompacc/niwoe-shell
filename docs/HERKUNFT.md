# Herkunft

Der Code in diesem Repo stammt aus `quompacc/niwoe-desktop`.

| | |
|---|---|
| Herkunftscommit | `9e5b035` („docs: park NIWOE with handover and verified test environment“), Branch `codex/niwoe-p00` |
| In der Übergabe genannt | `9e3431c` auf `main`, Merge von PR #1 |
| Übernommen am | 18.12.2026, per `git archive` ohne Änderungen (Commit `1599202`) |

## Warum `9e5b035` statt `9e3431c`

`9e3431c` ist bei allen übernommenen Pfaden identisch mit `68f3308`. Danach
folgen auf `codex/niwoe-p00` noch zwei Commits, die nie nach `main` gemergt
wurden:

- `dc5b65d` feat(ui): unify Control Center and calm native desktop controls.
  In den übernommenen Crates 182 Dateien, +13.218 / −5.410 Zeilen.
- `9e5b035` nur Dokumentation.

Die vereinheitlichte Einstellungs-App aus `dc5b65d` ist dem Nutzer am
wichtigsten. Deshalb wurde auf Entscheidung des Nutzers `9e5b035` übernommen.

## Übernommen

- `crates/niwoe-{shell,config,ui,polkit,lock,ipc,tokens,app-catalog,freetype}`
  samt Tests, Beispielen und Assets (Schriften mit Lizenzen in
  `niwoe-tokens/assets/fonts`)
- `themes/dark`
- `themes/light`, vorübergehend: Die helle Palette steckt in `niwoe-tokens`,
  `niwoe-config` und der Shell, und `design_themes.rs` liest die Datei ein.
  Ausbau in einem eigenen Commit.
- `assets/wallpapers`
- `assets/ui/niwoe-context-landscape-v1.png`: fehlte in der Übernahmeliste der
  Übergabe, wurde von `niwoe-shell/src/landscape.rs` fest eingebunden. Mit dem
  neuen Hub in Phase 4 entfernt.
- `LICENSE` (GPL-3.0), `rust-toolchain.toml`, `Cargo.lock` (danach von Cargo
  bereinigt, keine Versionsänderung)

## Nicht übernommen

`niwoe-compositor`, `niwoe-wm`, `niwoe-xwayland-drm-bridge`, das Root-Programm
in `src/`, `third_party/smithay`, `niwoe-login`, `niwoe-boot-common`,
`niwoe-compass-render`, `niwoe-portal`, BSD-Dateien, `packaging/`, `scripts/`,
`docs/` (außer dem Design-Auszug in `DESIGN.md`), Phasenberichte, Logs, alte
Pläne und Audits, Mockup- und Screenshot-Bilder.

## Abweichungen von Abschnitt 4 der Übergabe

Beim Abgleich mit dem Code am 18.12.2026 festgestellt:

- Neben den genannten Raum-Pfaden erwähnen 41 weitere Shell-Dateien Räume,
  etwa `wayland/state/popups.rs`, `panel_view_tests.rs`,
  `wayland/state/panel_form.rs`, `window_picker.rs`, `wayland/state.rs`,
  `wayland/state/control_center.rs` und `wayland/ipc.rs`.
- `room_preferences.rs` gibt es nur in `niwoe-ipc`. In `niwoe-config` sind
  `rooms` und `layouts` jeweils Ordner und `.rs`-Datei.
- `niwoe-ui` hat ohne Tests rund 2.450 statt 3.200 Zeilen, `niwoe-shell` rund
  38.700 statt 42.200 (Zählweise in `messwerte.md`).
- 14 Dateien der übernommenen Crates enthalten noch BSD-`cfg`-Zweige.
- `xkbcommon` ist doppelt eingebunden: 0.7 in `niwoe-config`, 0.8 in
  `niwoe-lock` und `niwoe-polkit`.
- Einzige Verweise auf nicht übernommene Crates sind zwei Kommentare
  (`niwoe-shell/src/main.rs`, `niwoe-tokens/src/font.rs`).
