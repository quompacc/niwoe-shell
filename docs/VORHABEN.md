# Vorhaben

Vom Nutzer am 30.12.2026 bestellt, in dieser Reihenfolge. Was fertig ist, wandert nach [STAND.md](STAND.md).

| # | Vorhaben | Womit |
|---|---|---|
| 1 | **Mail** (`niwoe-mail`): klein, mit nahezu jedem Anbieter, sonst jeder Wert von Hand | Kern aus dem eigenen `emailclient-rs`, Oberfläche neu |
| 2 | **Kalender**, dann **Kontakte**, im selben Programm: dieselben Konten, Empfänger und Einladungen | CalDAV, CardDAV |
| 3 | **Suche in der Mitte** (wie Spotlight): Super + Leertaste, auch in der kompakten Ansicht | siehe unten |
| 4 | **Taschenrechner**: Fenster, rechnet mit demselben Code wie die Suche | neu, klein |
| 5 | **Nachtlicht**: wärmere Farben am Abend, nach Uhrzeit | Kompositor, Schalter in Seitenleiste und Anzeige |
| 6 | **Firmware-Updates** für Mainboard und SSD, bei den Updates im Store | `fwupd` aus Void |
| 7 | **LibreOffice** bei der Einrichtung anbieten, nicht vorinstallieren | `niwoe-os`, Installer |
| 8 | **Farbwelten**: 5 bis 10 eigene, jede dunkel und hell als Paar; keine fremden Themen | `niwoe-tokens/src/color.rs` ist die eine Quelle |

## Suche in der Mitte

Vorhanden: Programme, Fenster, Einstellungen, Tastenkürzel, Store, Zwischenablage (`hub_state.rs`) und die Dateisuche
des Dateimanagers (`niwoe-folder/src/worker_find.rs`). Es fehlen: das eigene Feld in der Mitte, Dateien als Treffer und
das Rechnen (`2+4`, Prozent, Klammern, Einheiten). Später Mails, Termine und Kontakte. Alles bleibt auf dem Rechner.

## Mail

- **Gestaltete Mails** zeichnet WebKit als eigener Prozess in einer Sandbox (`bwrap`): kein Netz, kein Zuhause, keine
  Skripte; das Fenster bekommt nur ein Bild und die Orte der Links. Versuch vom 30.12.2026 mit WebKitGTK 2.50.4: 0,95 s
  vom Start bis zum Bild, 232 MB, solange eine Mail offen ist.
- **Anbieter:** erst die mitgelieferte Liste (Auszug der Thunderbird-Datenbank, MPL-2.0), dann die Auskunft des
  Anbieters, sonst von Hand. Ein Passwort geht nur an Server, die der Nutzer gesehen hat, und nie unverschlüsselt.
- **Microsoft** nimmt nur die Anmeldung im Browser (OAuth2): eigener Schritt, NIWOE muss dort angemeldet werden.
