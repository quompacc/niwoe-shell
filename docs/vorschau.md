# Vorschau (`niwoe-preview`)

Wunsch des Nutzers (25.12.2026): ein eigenes kleines Programm wie Vorschau und
TextEdit auf dem Mac, geöffnet mit Doppelklick, rahmenlos, mit einer Leiste, die
nur beim Darüberfahren erscheint. Entwurf vom Nutzer angenommen (25.12.2026).

Reihenfolge:

1. Text, Quelltext und Markdown (gebaut, siehe [STAND.md](STAND.md))
2. PDF: lesen, suchen, kopieren, drucken
3. 3D: STL, OBJ, 3MF, mit der Maus gedreht
4. Die Bildvorschau geht darin auf; Word und Excel nur als einfache Ansicht mit
   „In LibreOffice öffnen“

Dazu im Dateimanager rechts eine kleine Vorschau beim einfachen Klick.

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

| Taste | Wirkung |
| --- | --- |
| Strg+S, Strg+Umschalt+S | speichern, speichern unter |
| Strg+Z, Strg+Umschalt+Z oder Strg+Y | zurück, wieder vor |
| Strg+F, Enter, Umschalt+Enter | suchen, nächste, vorige Stelle |
| Strg+B, Strg+I | fett, kursiv (Markdown) |
| Strg+E | Ansicht oder Bearbeiten (Markdown) |
| Strg+W, Strg+Q | schließen |
| Esc | schließt nur die fertige Seite |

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

## Standardprogramm

`niwoe-mimeapps.list` nennt die Vorschau für Text und Quelltext. `xdg-open` fragt
`file`, das eigene Typnamen vergibt (`text/x-c`, `text/x-script.python`, leere
Datei `inode/x-empty`); deshalb stehen auch die in der Liste. Der Dateimanager
bestimmt den Typ selbst und startet das Programm ohne `xdg-open`.

Wer in „Standard-Apps“ schon selbst einen Texteditor gewählt hat, behält ihn.
FeatherPad wird bei niemandem entfernt.

## Bekannte Grenzen

- Kein Ersetzen, keine Rechtschreibprüfung, kein Drucken.
- Schrift von rechts nach links wird nicht umgeordnet.
- Kopiert wird reiner Text.
