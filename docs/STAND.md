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

## Nächster Schritt: Testumgebung auf Fedora

Der Nutzer installiert Fedora auf dem Entwicklungsrechner. Danach:

1. Repo klonen, Rust per rustup, Build-Pakete aus den offiziellen
   Fedora-Repos (unter anderem `clang-devel`, `pam-devel`, `wayland-devel`,
   `libxkbcommon-devel`, `freetype-devel`, `fontconfig-devel`). Paketnamen vorher
   mit `dnf search` prüfen.
2. `cargo fmt`, `clippy`, `test` lokal grün bekommen.
3. Virtualisierung einrichten: virt-manager mit QEMU/KVM, Grafik virtio-gpu mit
   3D-Beschleunigung (virgl). Vorher prüfen, ob VT-x bzw. AMD-V im UEFI aktiv
   ist.
4. Mit dem Nutzer abstimmen, dann Phase 1 laut `UEBERGABE.md` beginnen: Void
   (glibc, Basis-Image) in der VM, niri mit `niri --session`, Shell unverändert
   starten, Probleme notieren, VM-Snapshot anlegen.

## Offen für später

- **`pam-sys` ersetzen** durch eigene FFI-Deklarationen in `niwoe-lock`
  (`pam_start`, `pam_authenticate`, `pam_end`, Gesprächsfunktion, 7
  Konstanten). Grund: Void liefert kein unversioniertes `libclang.so`, das
  bindgen über `clang-sys` braucht. Die CI legt bis dahin einen Symlink an.
  Erster Commit von Phase 2, mit Tests.
- `actions/checkout` und `actions/cache` auf eine Version mit Node.js 24
  anheben (bisher nur eine Warnung).
- Void liefert Rust 1.99, gebaut wird mit 1.100. Wichtig für die XBPS-Pakete
  in Phase 5.
- `xkbcommon` ist doppelt eingebunden (0.7 und 0.8).

## Sicherung

Vor dem Wechsel auf Fedora wurde eine Sicherung angelegt (Git-Bundles beider
Repos, die nie eingecheckte Übergabe aus `niwoe-desktop`, das Claude-Gedächtnis).
Wo sie liegt, weiß der Nutzer.
