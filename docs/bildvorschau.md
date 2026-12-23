# Bildvorschau (`niwoe-viewer`)

Wunsch des Nutzers (23.12.2026): ein Bild schwebt frei in der Mitte, ohne Rand,
lässt sich an den Ecken größer ziehen und schließt mit Super + Q. Loupe passte
nicht ins Konzept.

## Verhalten

- Das Fenster **ist** das Bild: seine Form, kein Rahmen, keine Titelleiste. Es
  öffnet in Originalgröße, höchstens mit 82 % des Bildschirms.
- Ecken und Kanten ziehen ändert die Größe, das Seitenverhältnis bleibt. Am
  Bild ziehen verschiebt das Fenster, bei vergrößertem Bild den Ausschnitt.
- Mausrad, `+`, `-` zoomen, `0` passt ein, `1` zeigt die Originalgröße, `R`
  dreht (nur die Ansicht), `F`, F11, Enter oder Doppelklick schalten den ganzen
  Bildschirm um. Pfeile, Pos 1, Ende blättern im Ordner. Esc, Leertaste, `Q`
  und Super + Q schließen.
- Name und Leiste erscheinen nur, wenn sich die Maus bewegt.
- Ohne Datei (Startmenü) öffnet sie das neueste Bild im Bilder-Ordner.

## Aufbau

- Das Fenster hält ein einziges gestrecktes Pixel als Grund. Bild und Leisten
  sind Unterflächen; niri skaliert das Bild auf dem Grafikchip (`wp_viewport`).
  Ziehen, Zoomen und Verschieben zeichnen das Bild deshalb nicht neu.
- Ist das Fenster kleiner als das Bild, rechnet der Hintergrund-Thread nach dem
  Ziehen eine scharfe Fassung in Fenstergröße.
- Die Fensterregel schreibt die Shell nach `generated/appearance.kdl`
  (`niri_settings.rs`), hinter die Regel für schwebende Fenster. In
  `config.kdl` würde sie überstimmt.
- Beim Blättern hält ein niri-Befehl die Fenstermitte fest.

## Formate

| Format | Wer liest |
| --- | --- |
| PNG, JPEG, WebP, SVG | eingebaut |
| GIF (bewegt), BMP, TIFF, JPEG XL | `ffmpeg`, eigener Prozess |
| HEIC, AVIF | `heif-dec`, eigener Prozess |

Der Inhalt entscheidet, nicht die Endung. Fremde Leser bekommen ein festes
Format (ffmpeg dazu kein Netzprotokoll) und Grenzen für Zeit und Speicher; eine
kaputte Datei trifft nur sie. SVG läuft durch `svg_guard`.

## Bekannte Grenzen

- Text in SVG fehlt (dafür bräuchte `resvg` weitere Bausteine).
- Bewegte WebP zeigen das erste Bild; GIF endet nach zwei Minuten oder 512 MB.
- Farbprofile werden nicht umgerechnet.
- Die Textgröße der Bedienungshilfen wirkt noch nicht auf die Leiste.
