# Dateimanager

`niwoe-files` (Crate `crates/niwoe-files`, eigenes Paket) zeigt Ordner, Laufwerke
und Freigaben. Die Grundlage teilt es sich mit dem Dateidialog: Lesen, Suche,
Orte und Vorschau liegen in `crates/niwoe-folder`. Entwurf vom Nutzer angenommen
(25.12.2026: https://claude.ai/artifact/Ld8e2gAUSGBHXw5FHVfg8D).

## Bedienung

- Keine Titelleiste, keine Menüleiste. In Ruhe sind nur Seitenleiste, Pfad und
  Dateien zu sehen. Zurück, Vor, Suche, Menü und Schließen erscheinen, sobald der
  Zeiger im Fenster ist. Am freien Platz oben und links lässt es sich ziehen.
- Menü: Kacheln oder Liste, Kachelgröße, Sortierung, versteckte Dateien, Details
  daneben, Öffnen mit einem Klick, neues Fenster.
- Lostippen sucht im offenen Ordner und darunter, `Esc` beendet die Suche.
- Ziehen auf freiem Grund wählt mit einem Rahmen aus, mittlere Taste öffnet einen
  Ordner in einem neuen Fenster.

| Taste | Wirkung |
|---|---|
| Pfeile, Bild auf/ab, Pos1, Ende, Enter | bewegen, öffnen |
| Rücktaste, Alt+↑ | eine Ebene höher |
| Alt+←, Alt+→ | zurück, vor |
| Strg+L | Pfad eintippen |
| Strg+F, Strg+H, Strg+A, Strg+R | suchen, Verstecktes, alles auswählen, neu lesen |
| Strg+1, Strg+2, Strg++, Strg+− | Kacheln, Liste, größer, kleiner |
| Strg+N, Strg+W | neues Fenster, schließen |

## Technik

- Ein Prozess je Fenster: `niwoe-files [Ordner|Datei|file://…]`. Eine Datei wird in
  ihrem Ordner gezeigt.
- Einstellungen `~/.config/niwoe/files.toml`, Protokoll
  `~/.local/state/niwoe/files.log`.
- Änderungen im offenen Ordner meldet inotify, neue Laufwerke die Mount-Tabelle des
  Kernels. Es wird nichts regelmäßig abgefragt.
- Vorschaubilder kommen aus `~/.cache/thumbnails` und werden dort abgelegt (512 px,
  nur für den Nutzer lesbar).
- Dateien öffnet `xdg-open` mit dem Standardprogramm.
