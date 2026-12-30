# Dateimanager

`niwoe-files` (Crate `crates/niwoe-files`, eigenes Paket) zeigt Ordner, Laufwerke
und Freigaben. Die Grundlage teilt es sich mit dem Dateidialog: Lesen, Suche,
Orte und Vorschau liegen in `crates/niwoe-folder`. Entwurf vom Nutzer angenommen
(25.12.2026: https://claude.ai/artifact/Ld8e2gAUSGBHXw5FHVfg8D).

## Bedienung

- Keine Titelleiste, keine Menüleiste. In Ruhe sind nur Seitenleiste, Pfad und
  Dateien zu sehen. Zurück, Vor, Suche, Menü und Schließen erscheinen, sobald der
  Zeiger im Fenster ist. Am freien Platz oben und links lässt es sich ziehen.
- Unter „Orte“ stehen immer alle Ordner der Grundausstattung (Schreibtisch, Dokumente, Downloads, Musik,
  Bilder, Videos, Vorlagen, Öffentlich, Projekte), auch leere, mit eigenem Symbol; ebenso im Dateidialog.
  Lesezeichen sind nur, was man selbst anlegt.
- Menü: Kacheln oder Liste, Kachelgröße, Sortierung, versteckte Dateien, Vorschau
  daneben, Öffnen mit einem Klick, neues Fenster, zwei Ordner nebeneinander.
- Rechts steht eine kleine Vorschau: Ein Klick zeigt die Datei dort (Bild, erste
  Seite, 3D-Modell, Filmbild oder Textanfang), darunter Art, Größe und Datum. Ein
  Doppelklick öffnet sie. In einem schmalen Fenster entfällt die Spalte. Was kein
  einfaches Bild ist, zeichnet `niwoe-preview --picture` ([vorschau.md](vorschau.md)).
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
| F3, Tab | zweiter Ordner auf oder zu, Seite wechseln |
| Strg+N, Strg+W | neues Fenster, schließen |
| Strg+C, Strg+X, Strg+V, Strg+Z | kopieren, ausschneiden, einfügen, rückgängig |
| F2, Entf, Umschalt+Entf | umbenennen, in den Papierkorb, endgültig löschen |

Rechtsklick zeigt nur, was zur Auswahl passt: bei Bildern „Als Hintergrundbild
einstellen“, bei Archiven die drei Arten zu entpacken, im Papierkorb
Wiederherstellen und Leeren.

## Zwei Ordner nebeneinander

F3 oder das Menü öffnet neben dem Ordner einen zweiten, F3 schließt die Seite, die
gerade nicht dran ist. Dran ist die mit der Linie in der Akzentfarbe; ein Klick oder
Tab wechselt. Seitenleiste, Knöpfe, Tasten und Vorschau gelten für sie. Jede Seite hat
eigenen Ordner, Verlauf, Suche und Auswahl; Ansicht, Sortierung und versteckte Dateien
gelten für beide.

- Dateien hinüberziehen, oder Rechtsklick → „Auf die andere Seite kopieren“ und
  „… verschieben“. Die beiden stehen dann statt „Kopieren nach …“.
- Unter 856 px Breite macht die Seitenleiste Platz, die Vorschau unter 1836 px.
- Neue Fenster beginnen mit einem Ordner.
- Technik (`ui/halves.rs`): Die Seite, die dran ist, liegt in den Feldern von `App`, die
  andere in `Half`; ein Wechsel tauscht sie. Antworten der Fäden nennen die Nummer der
  Seite, für die sie sind. Jede Seite hat ihre eigene inotify-Instanz.

## Archive

- Entpacken: hier, in eigenen Ordner, nach …; Packen als zip, 7z oder tar.gz.
  Arbeit machen 7-Zip, tar und gzip.
- Entpackt wird in einen versteckten Ordner daneben und erst am Ende verschoben;
  gibt es den Namen schon, wird gefragt.
- Passwörter gehen über die Standardeingabe an 7-Zip, nie über die Befehlszeile,
  und erscheinen nicht im Protokoll. Für zip sind nur ASCII-Zeichen möglich.

## Netz und Geräte

- „Durchsuchen“ findet Rechner über avahi, über Port 445 im eigenen privaten
  /24-Netz und über Namensabfragen. Es geht nur hinaus, die Firewall bleibt zu.
- Freigaben öffnet gvfs; gemerkte Passwörter liegen im Schlüsselbund. Einträge aus
  `/etc/fstab` und die Lesezeichen von GTK stehen in der Seitenleiste.
- USB-Sticks und verschlüsselte Sticks über udisks2, iPhone, Android und Kameras
  über gvfs. `usbmuxd` startet seine udev-Regel beim Anstecken. Voids
  Version 1.1.1 hängt manchmal nach dem Abstecken, dann erscheint kein iPhone mehr
  (auf dem Rechner des Nutzers gemessen); NIWOE liefert sie repariert mit.
- Ein iPhone steht als „iPhone“ (Fotos, `afc://<Kennung>`) und „Dateien der Apps“
  (`:3`) in der Seitenleiste. gvfs 1.62 meldet nur die Apps, und gar nichts, wenn
  „Vertrauen“ erst nach dem Anstecken kam; die Kamera, die es immer meldet, bleibt
  leer. Beide Meldungen nennen die Kennung, daraus bildet `net/devices.rs` die Adressen.
- Vorschau von HEIC und AVIF mit `heif-dec`, von Filmen mit `ffmpeg`, höchstens 8 s.

## Andere Programme

`niwoe-files --service` beantwortet `org.freedesktop.FileManager1` („Im Ordner
zeigen“), `--select PFAD` wählt eine Datei aus. Thunar bringt denselben Dienst mit:
Sind beide installiert, ist offen, wer antwortet. Thunar deshalb entfernen.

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

## Spalten der Liste (29.12.2026)

Neben dem Namen: Typ, Geändert, Größe; dazu wählbar Erstellt, Besitzer und
Rechte. Gewählt wird mit der rechten Maustaste auf die Spaltenköpfe oder im
Menü unter „Spalten …“. Ein Klick auf einen Kopf sortiert danach. Reicht die
Breite nicht, gehen Rechte, Besitzer, Erstellt, Typ und Geändert in dieser
Reihenfolge; der Name behält immer seinen Platz. Gespeichert in
`~/.config/niwoe/files.toml` (`columns`), Code: `ui/columns.rs`.
