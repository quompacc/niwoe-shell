# Bilder in der Vorschau (`niwoe-preview`, Modul `picture`)

Bis 0.24.0 ein eigenes Programm (`niwoe-viewer`), seither Teil der Vorschau.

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
- Die Leiste ist die der Vorschau, erscheint aber nur, wenn sich die Maus bewegt.
  Im schmalen Fenster fallen zuerst Zoomknöpfe, Zähler und Prozentzahl weg;
  Mausrad und Tasten können weiterhin alles.
- Mehrere Bilder auf einmal geöffnet teilen sich ein Fenster; jede andere Datei
  bekommt ihr eigenes.
- `niwoe-preview --pictures` ohne Datei zeigt das neueste Bild im Bilder-Ordner.

## Aufbau

- Ob eine Datei ein Bild ist, sagt die Endung oder der Inhalt (`picture::is`). SVG
  zählt nur mit Endung, weil auch Textseiten Zeichnungen enthalten.
- Das Fenster meldet sich weiter als `org.niwoe.Viewer`: Daran hängt die
  Fensterregel ohne Rand. Die Shell führt es als „Vorschau“ (`window_app`). Der
  gleichnamige Startmenü-Eintrag ist versteckt und hält ältere Einstellungen am
  Leben.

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
| GIF (bewegt), BMP, TIFF, JPEG XL | `ffmpeg`, eigene Sandbox |
| HEIC, AVIF | `heif-dec`, eigene Sandbox |

Welcher Leser drankommt, entscheidet der Inhalt. Fremde Leser laufen in einer
Sandbox (`sandbox.rs`: nur diese eine Datei, kein Netz, kein Benutzerordner) mit
festem Format und Grenzen für Zeit und Speicher. SVG läuft durch `svg_guard`.

## Bekannte Grenzen

- Text in SVG fehlt (dafür bräuchte `resvg` weitere Bausteine).
- Bewegte WebP zeigen das erste Bild; GIF endet nach zwei Minuten oder 512 MB.
- Farbprofile werden nicht umgerechnet.
- Die Textgröße der Bedienungshilfen wirkt noch nicht auf die Leiste.
