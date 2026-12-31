# Vorschau (`niwoe-preview`)

Wunsch des Nutzers (25.12.2026): ein eigenes kleines Programm wie Vorschau und
TextEdit auf dem Mac, geöffnet mit Doppelklick, rahmenlos, mit einer Leiste, die
nur beim Darüberfahren erscheint. Entwurf vom Nutzer angenommen (25.12.2026).

Reihenfolge:

1. Text, Quelltext und Markdown (gebaut, siehe [STAND.md](STAND.md))
2. PDF: lesen, suchen, kopieren, drucken (gebaut)
3. 3D: STL, OBJ, 3MF, mit der Maus gedreht (gebaut)
4. Bilder: die frühere Bildvorschau geht darin auf (gebaut, eigenes Fenster,
   siehe [bildvorschau.md](bildvorschau.md))
5. Word und Excel nur als einfache Ansicht mit „In LibreOffice öffnen“ (gebaut)

Dazu im Dateimanager rechts eine kleine Vorschau beim einfachen Klick (gebaut).

## Verhalten

- Die Leiste ist nur da, solange die Maus im Fenster ist, oder bei offener Suche.
  An ihr wird das Fenster gezogen.
- Text und Quelltext sind sofort bearbeitbar. Markdown öffnet als fertige Seite;
  „Ansicht | Bearbeiten“ oder Strg+E wechselt.
- Ein Punkt hinter dem Namen heißt: nicht gespeichert. Dann steht „Speichern“ in
  der Leiste, und Schließen fragt nach.
- Ohne Datei gestartet ist es ein leerer Text, der beim Speichern nach dem Namen
  fragt.
- Ändert ein anderes Programm die Datei, wird sie neu geladen; gibt es eigene
  Änderungen, fragt eine Karte. Ist die Datei weg, bleibt der Text als nicht
  gespeichert stehen.
- Verweise auf Texte öffnen in einem eigenen Fenster, Netzadressen im Browser,
  andere Dateien werden im Ordner gezeigt und nicht gestartet.

- PDF: alle Seiten untereinander, so breit wie das Fenster (höchstens 1100). Die
  häufigste Seitenbreite bestimmt die Größe; breitere Seiten werden eingepasst. Zu
  markiertem Text erscheinen „Kopieren“ und „Suchen“. Wird die Datei neu
  geschrieben, bleibt man an derselben Stelle. Gespeichert wird an einem PDF nichts.

- 3D: Ziehen dreht den Körper, die rechte oder mittlere Taste (oder Umschalt)
  verschiebt ihn, das Mausrad vergrößert dort, wo die Maus steht, ein Doppelklick
  zeigt ihn wieder wie am Anfang. In der Leiste stehen Breite, Tiefe und Höhe. Wird
  die Datei neu geschrieben, bleibt der Blickwinkel.

- Word (docx, odt): Text, Überschriften, Listen mit ihren Nummern, Tabellen, Bilder,
  Verweise und Fußnoten auf einer durchgehenden Seite. Excel (xlsx, ods): die Werte so,
  wie Excel sie zeigt, mit Blättern unten; Zellen lassen sich auswählen und kopieren.
  CSV wird genauso gezeigt; das Trennzeichen findet das Programm selbst.
  Geändert wird nichts. „In LibreOffice öffnen“ steht in der Leiste; ist es nicht
  installiert, führt „LibreOffice holen“ in den Store.

| Taste | Wirkung |
| --- | --- |
| Strg+S, Strg+Umschalt+S | speichern, speichern unter |
| Strg+Z, Strg+Umschalt+Z oder Strg+Y | zurück, wieder vor |
| Strg+F, Enter, Umschalt+Enter | suchen, nächste, vorige Stelle |
| Strg+B, Strg+I | fett, kursiv (Markdown) |
| Strg+E | Ansicht oder Bearbeiten (Markdown) |
| Strg und +, -, 0 oder Mausrad | PDF größer, kleiner, wieder passend |
| Pfeil links, rechts | PDF: vorige, nächste Seite; vergrößert seitwärts |
| Pfeile, mit Umschalt | 3D: drehen, verschieben |
| +, -, 0 | 3D: größer, kleiner, wie am Anfang |
| Pfeile, mit Umschalt; Strg+Bild auf/ab | Tabelle: Zelle wählen, erweitern; Blatt wechseln |
| Strg+P | PDF drucken |
| Strg+W, Strg+Q | schließen |
| Esc | schließt Markdown-Ansicht, PDF und 3D, nicht das Bearbeiten |

## Sicherheit und Datentreue

- Markdown wird mit `pulldown-cmark` zerlegt. HTML darin wird weggelassen, nichts
  wird ausgeführt, Bilder kommen nur aus lokalen Dateien: Eine Seite holt nichts
  aus dem Netz.
- Kodierung (UTF-8, mit BOM, UTF-16, Windows-1252) und Zeilenenden bleiben. Erst
  wenn ein Zeichen nicht hineinpasst, wird UTF-8 daraus, mit Hinweis.
- Gespeichert wird in eine neue Datei, die dann den Platz der alten einnimmt.
  Dateien mit mehreren Namen oder fremdem Besitzer werden an Ort und Stelle
  geschrieben, schreibgeschützte nicht.
- Dateien über 64 MiB und solche, die kein Text sind, werden abgelehnt.

## PDF

`pdfinfo` (Größen), `pdftoppm` (eine Seite als Bild) und `pdftotext` (Wörter mit
ihrem Platz) aus `poppler-utils` lesen das PDF, nie das Programm selbst (`pdf.rs`).
Jeder Aufruf läuft in einer eigenen Abschottung (`bwrap`): Er sieht `/usr`, die
Schriftarten und nur diese eine Datei, keinen Benutzerordner, kein Netz, keine
anderen Prozesse, und hat Grenzen für Zeit und Speicher. Ohne Abschottung wird
nichts gelesen. JavaScript im PDF wird nicht ausgeführt.

Gezeichnet wird, was zu sehen ist, und je eine Seite davor und danach. Die Texte
aller Seiten kommen im Hintergrund, deshalb findet die Suche in langen Dateien
erst nach einem Augenblick alles. Gedruckt wird über das Portal; dessen Dialog
stammt von GNOME.

## 3D

STL (binär und als Text) und OBJ liest das Programm selbst, in sicherem Rust und mit
festen Grenzen (12 Millionen Dreiecke). 3MF ist ein ZIP: `7z` entpackt es in
derselben Abschottung wie PDF (`sandbox.rs`), gelesen werden nur die Körper und wo
sie stehen (`solid_zip.rs`).

Gezeichnet wird auf dem Prozessor (`raster.rs`), ohne Grafikbibliothek: erst
hinterlässt jedes Dreieck seine Nummer in den Punkten, die es verdeckt, dann bekommen
nur die sichtbaren Punkte ihr Licht. In Bewegung entsteht ein schnelles Bild, in Ruhe
folgt ein geglättetes; ohne Bewegung wird nicht gerechnet. Flache Übergänge erscheinen
rund, Kanten ab etwa 30 Grad bleiben scharf (`solid.rs`).

## Word und Excel

Die Dateien sind ZIP-Archive mit XML. `7z` entpackt sie in derselben Abschottung, gelesen
wird das XML vom Programm selbst (`office/`), mit festen Grenzen (384 MiB, 40 000 Absätze,
1,5 Millionen Zellen; darüber wird nur der Anfang gezeigt). Makros und Verweise nach außen
werden nie ausgeführt oder geladen.

## Ein Bild ohne Fenster

`niwoe-preview --picture <Punkte> <Ziel.png> <Datei>` zeichnet ein einzelnes kleines Bild.
Der Dateimanager ruft das auf (`system/preview/niwoe-preview.thumbnailer`), ebenso die Vorschau
selbst für Zeichnungen (`outside.rs`). So gibt es nur einen Ort, der fremde Formate liest.

## Standardprogramm

Word und Excel öffnen in LibreOffice, wenn es installiert ist, sonst in der Vorschau.


`niwoe-mimeapps.list` nennt die Vorschau für Text und Quelltext. `xdg-open` fragt
`file`, das eigene Typnamen vergibt (`text/x-c`, `text/x-script.python`, leere
Datei `inode/x-empty`); deshalb stehen auch die in der Liste. Der Dateimanager
bestimmt den Typ selbst und startet das Programm ohne `xdg-open`.

Wer in „Standard-Apps“ schon selbst einen Texteditor gewählt hat, behält ihn.
FeatherPad wird bei niemandem entfernt.

## Bekannte Grenzen

- Text: kein Ersetzen, keine Rechtschreibprüfung, kein Drucken.
- PDF: keine mit Passwort, keine Verweise und kein Inhaltsverzeichnis, keine
  Formulare, keine Notizen. „Öffnen mit“ führt zu Papers, wo das nötig ist.
- 3D: keine Farben und Texturen, bei OBJ keine Einheit (die Maße stehen ohne „mm“).
  STL hat auch keine, dort sind Millimeter angenommen. Eingedellte Vielecke in OBJ
  können falsch gefüllt sein. `xdg-open` hält STL für unbekannt und 3MF für ein
  Archiv, weil `file` sie nicht kennt; der Dateimanager erkennt beide.
- Word und Excel: kein Seitenumbruch, keine Kopf- und Fußzeilen, keine Farben, Formen
  und Diagramme; WMF- und EMF-Bilder erscheinen als „Bild“. Die alten Formate doc und xls
  und Dateien mit Passwort werden nicht gelesen. Formeln zeigen ihren gespeicherten Wert.
- Eingescannte PDF haben keinen Text zum Suchen.
- Schrift von rechts nach links wird nicht umgeordnet.
- Kopiert wird reiner Text.
