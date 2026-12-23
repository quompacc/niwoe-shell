# Verlauf der Zwischenablage

Stand: 23.12.2026. Vorgabe des Nutzers: ein Verlauf, ohne Passwörter aus
KeePassXC.

## Verhalten

- **Super+Strg+V** öffnet ihn als Liste im Hub, ebenso die Hub-Suche nach
  „Zwischenablage“ oder „Verlauf“ und `niwoe-ctl clipboard toggle`. (Super+V
  ist mit „Fenster schweben“ belegt und bleibt so.)
- Tippen sucht im ganzen Text (erste 2000 Zeichen), Enter legt den Eintrag in
  die Zwischenablage, danach Strg+V. Entf vergisst einen Eintrag.
- Text (samt HTML), Bilder (PNG) und Dateien. Höchstens 50 Einträge und
  32 MB; ein Text bis 1 MB, ein Bild bis 12 MB.
- **Bleibt nach Programmende:** Unter Wayland verschwindet Kopiertes mit seinem
  Programm. Ist der Verlauf an, bietet die Shell den letzten Eintrag weiter an, aber
  erst, wenn die Zwischenablage 500 ms leer bleibt: kitty leert sie direkt vor
  jeder neuen Kopie, und sofortiges Anbieten verdrängte diese (behoben nach
  0.12.0).

## Datenschutz

- Nur im Arbeitsspeicher, nie auf der Platte; weg beim Abmelden.
- Was ein Programm mit `x-kde-passwordManagerHint` kennzeichnet (KeePassXC,
  `wl-copy --sensitive`), wird gar nicht erst gelesen und nach dem Leeren nicht
  wiederhergestellt.
- **Grenze:** Ein Passwort, das ohne diese Kennzeichnung kopiert wird, etwa aus
  einer Textdatei, landet im Verlauf. Entf oder „Verlauf leeren“ entfernt es.
- Ausschalten: letzter Eintrag der Liste; vergisst alles und liest nichts mehr
  (`[general] clipboard_history`).

## Aufbau

`clipboard.rs` (Einträge, Grenzen, Liste), `wayland/clipboard.rs`
(`ext-data-control-v1`, Übertragung durch Pipes in kurzen Threads mit Frist).
Keine neue Abhängigkeit, kein Pollen.

## Neue Tastenkürzel für bestehende Nutzer

`~/.config/niri/config.kdl` ist eine Kopie vom ersten Start. `niwoe-session`
erneuert sie, wenn sie noch genau einer ausgelieferten Fassung entspricht und
die Vorlage neuer ist (`system/niri/config.sums`, älteste zuerst). Eine
geänderte Datei bleibt. **Nach jeder Änderung an `system/niri/config.kdl` die
neue SHA-256 anhängen**; `packaging/test-session.sh` und die Paketprüfung
merken es sonst.
