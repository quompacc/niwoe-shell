# NIWOE Shell – Regeln für Claude Code

Verbindlich ist `docs/UEBERGABE.md`. Bei Widersprüchen gilt: ausdrückliche
Anweisung des Nutzers, dann `docs/UEBERGABE.md`, dann alles andere.

**Zu Beginn jeder Sitzung `docs/STAND.md` lesen.** Dort stehen der aktuelle
Stand, die Entscheidungen des Nutzers und der nächste Schritt. Nach jedem
größeren Schritt aktualisieren.

## Grundlagen

- Produktname NIWOE, Repo `niwoe-shell`, alle Crates mit Präfix `niwoe-`.
- Zwei Sitzungen: der eigene Kompositor (eigenes Repo `niwoe-compositor`, vom Nutzer am 28.12.2026 bestellt) und niri
  aus den Arch-Paketen als Rückfall. Kein niri-Fork, kein Smithay in diesem Repo. Was die beiden trennt, fragt
  `session_env::on_niwoe()`.
- Nur Linux (Arch, glibc, x86_64, systemd). Kein BSD-Code.
- Keine Räume und keine Loge. Es gibt nur normale niri-Arbeitsbereiche.
- Ein Repo, eine Version, getrennte Prozesse. Ein Absturz der Shell darf keine
  Fenster schließen.
- ISO, Installer und Distribution gehören in das spätere Repo `niwoe-os`.
- Das alte Repo `niwoe-desktop` ist Archiv: nur lesen, nie verändern.

## Arbeitsregeln

1. Design kommt nur aus `niwoe-tokens` und `niwoe-config`. Keine festen Farben,
   Radien oder Transparenzen im Zeichencode. Details: `docs/DESIGN.md`.
   **Verbindlich (Nutzer, 30.12.2026):** Jedes Programm, jedes Fenster und jedes
   Element holt sein ganzes Aussehen (Farbe, Rundung, Rand, Schatten, Unschärfe,
   Glas, Maße) aus dieser einen Quelle. Gibt es ein Teil schon, wird es benutzt,
   nicht nachgebaut: Fenster, Tastatur, Zwischenablage und Protokoll aus
   `niwoe-client`, Zeichenteile aus `niwoe-scene/src/kit.rs`, Karten der Shell aus
   `glass_card.rs`. Braucht ein zweites Programm etwas, zieht es zuerst in das
   gemeinsame Crate um. `one_source` und `copies_guard` prüfen das. Ein Audit sucht
   Doppelbauten maschinell über alle Programme, nicht nur feste Werte, und
   `MOST` in `copies_guard` wird nur gesenkt.
2. Eine Designsprache in zwei Modi, dunkel und hell (`docs/DESIGN.md`). Nur die fünf Farbwelten in
   `niwoe-tokens/src/world.rs`, keine weiteren Themes. Fenster sind deckend; Glas haben Leiste, Hub und Menüs.
   Beide Aufbauten der Leiste sehen gleich aus.
3. Keine Rust-Datei über 600 Zeilen (`source_size_guard`).
4. Die Shell läuft ohne Sonderrechte. Privilegiertes nur über polkit oder
   kleine, eng begrenzte Helfer.
5. Ereignisgesteuert, kein Polling. Im Leerlauf wird nichts neu gezeichnet.
   Keine Heap-Allokation und keine Theme-Kopien im Render-Loop.
6. Neue Abhängigkeiten nur mit Begründung und nach Rückfrage.
7. Nur core und extra von Arch und das eigene signierte Repo als Paketquellen,
   kein AUR. Updates kommen direkt von Arch und immer als Ganzes; Lücken, die
   Arch offen lässt: `docs/pflege.md`.
   Ausnahme (Nutzer, 22.12.2026): Flathub für Programme, die Arch nicht hat,
   erst nach Zustimmung im Store und dort gekennzeichnet.
8. Kleine Commits. Nach jeder Phase anhalten und auf Freigabe warten.

## Vor jedem Commit mit Rust-Änderung

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

Die Guards (`design_guard`, `source_size_guard`, `contrast`,
`centralization_guard`, `design_themes`) laufen mit `cargo test` und bleiben grün.

## Nachweise

- Gebaut und getestet wird unter Linux (WSL, CI im Arch-Container oder
  Linux-Rechner). Ein Build unter Windows ist kein Nachweis.
- Ehrlich trennen: gebaut, in der VM gesehen, auf echter Hardware geprüft.
- Messwerte pro Phase in `docs/messwerte.md` nachtragen.
