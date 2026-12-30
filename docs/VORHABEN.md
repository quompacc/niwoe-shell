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

- **Gestaltete Mails** zeichnet WebKit in einer Sandbox (fertig, [mail.md](mail.md)).
- **Sperre für die Auslieferung (Nutzer, 30.12.2026):** Mail geht mit Voids WebKit 2.50.4 (Januar 2026) nicht hinaus, auch
  nicht als einzelnes Paket. Aktuell ist die Reihe 2.54; seitdem wurden sehr viele Lücken geschlossen, die Sandbox mildert
  das nur. Offen bei Void: void-packages #63948 (2.54.5). Danach gehört WebKit in `tools/cve/packages.txt`.
- **Unterbau (Nutzer, 30.12.2026):** NIWOE zieht von Void nach Arch um, weil Void Sicherheitsupdates zu spät bringt. Der
  Nutzer bereitet das selbst vor; hier geht zuerst Mail weiter. Bis dahin gelten die Void-Regeln in `CLAUDE.md`.
- **Anbieter:** erst die mitgelieferte Liste (Auszug der Thunderbird-Datenbank, MPL-2.0), dann die Auskunft des
  Anbieters, sonst von Hand. Ein Passwort geht nur an Server, die der Nutzer gesehen hat, und nie unverschlüsselt.
- **Microsoft** nimmt nur die Anmeldung im Browser (OAuth2): eigener Schritt, NIWOE muss dort angemeldet werden.

## Basis Arch statt Void (zu prüfen, Nutzer 30.12.2026)

Void liefert Korrekturen teils zu spät (WebKitGTK, Samba, gdk-pixbuf). Erst nach der Überwachung und den offenen Punkten
daraus prüfen, dann entscheiden. Vorgaben: offizielle Arch-Repos, Flathub nur nach Zustimmung wie heute, AUR höchstens als
Schalter, der aus ist.
