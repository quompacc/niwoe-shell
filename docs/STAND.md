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

## Nächster Schritt: Phase 1

Mit dem Nutzer abstimmen, dann Phase 1 laut `UEBERGABE.md` beginnen: Void
(glibc, Basis-Image) in der VM mit virtio-gpu und 3D (virgl), niri mit
`niri --session`, Shell unverändert starten, Probleme notieren,
VM-Snapshot anlegen.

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
