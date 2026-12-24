# Musiksammlung

`niwoe-music` (Crate `crates/niwoe-music`, eigenes Paket) zeigt die eigene Musik
nach Alben, Künstlern und Titeln, führt Wiedergabelisten und spielt Musik von
YouTube, nur den Ton. Entwurf vom Nutzer angenommen (24.12.2026:
https://claude.ai/artifact/R79vtn94J6WWCZ8dWuiBbw).

## Bedienung

- Links: Suche, Alben, Künstler, Titel, YouTube, Wiedergabelisten, Musikordner.
  Unten: was läuft, Tasten, Zeit, Lautstärke. Rechts auf Wunsch „Als Nächstes“;
  in schmalen Fenstern nimmt es den Platz der Mitte ein.
- Rechtsklick auf Titel oder Album: als Nächstes, am Ende, zu einer Liste.
- Ein zweiter Start holt das laufende Fenster nach vorn. Mit dem Fenster endet
  auch die Musik.
- Medientasten und Kopfhörertasten gehen über `mpv-mpris`.

## Ordner

Vorgabe ist der Musikordner des Nutzers, weitere kommen unter „Musikordner“
dazu, auch auf Netzlaufwerken. Das Programm liest nur, es ändert keine
Musikdatei. Ist ein Ordner nicht erreichbar oder plötzlich leer, bleiben seine
Titel in der Sammlung. Änderungen in lokalen Ordnern meldet inotify; bei
Netzlaufwerken sieht es nur eigene Änderungen, dafür gibt es „Neu einlesen“.

| Was | Wo |
|---|---|
| Ordner, Lautstärke, Zufall | `~/.config/niwoe/music.toml` |
| gelesene Titel | `~/.local/share/niwoe/music/songs.json` |
| Wiedergabelisten (m3u8) | `~/.local/share/niwoe/music/lists/` |
| verkleinerte Titelbilder | `~/.cache/niwoe/music/` |
| Protokoll | `~/.local/state/niwoe/music.log` |

## Technik

- Es spielt ein eigenes mpv (`--no-config`), gesteuert über ein privates
  Socketpaar. Kein Socket im Dateisystem, also kann kein anderes Programm es
  darüber steuern. Endet das Fenster, endet mpv.
- `lofty` liest Titel, Künstler und Bilder (Nutzer, 24.12.2026: ja). Ohne Angaben
  in der Datei zählen Ordner- und Dateiname. lofty bringt `paste` mit, das nicht
  mehr gepflegt wird: ein Makro, das nur beim Bauen läuft (`deny.toml`).
- Die Sekundenanzeige zeichnet nur, solange Musik läuft und das Fenster zu sehen
  ist.

## YouTube

`yt-dlp` sucht und findet den Tonstrom, mpv spielt ihn. `yt-dlp` braucht dafür
eine JavaScript-Maschine; `quickjs-ng` ist die kleinste, die Void hat.

- Nur Ton, kein Video, kein Herunterladen, kein Konto.
- Suchwörter und die Adresse des Rechners gehen an YouTube, aber erst nach Enter
  auf der Seite YouTube oder beim Spielen eines YouTube-Titels aus einer Liste.
  Sonst geht nichts ins Netz.
- Es ist kein offizieller Weg: YouTube erlaubt ihn in seinen Bedingungen nicht,
  und nach Änderungen dort kann er ausfallen, bis Void ein neues `yt-dlp` hat.
- Bis der Ton beginnt, vergehen einige Sekunden („Lädt …“).
