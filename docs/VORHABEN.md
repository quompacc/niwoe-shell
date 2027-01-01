# Vorhaben

Vom Nutzer am 30.12.2026 bestellt, in dieser Reihenfolge. Was fertig ist, wandert nach [STAND.md](STAND.md).

| # | Vorhaben | Womit |
|---|---|---|
| 1 | **Mail** (`niwoe-mail`): klein, mit nahezu jedem Anbieter, sonst jeder Wert von Hand | Kern aus dem eigenen `emailclient-rs`, Oberfläche neu |
| 2 | **Kalender** und **Kontakte** (Termine lesen, anlegen und ändern gebaut, Kontakte lesen, [mail.md](mail.md)), dann Kontakte ändern, Erinnerungen, Einladungen: im selben Programm, dieselben Konten | CalDAV, CardDAV, `calcard` |
| 3 | **Suche in der Mitte** (wie Spotlight): Super + Leertaste, auch in der kompakten Ansicht | siehe unten |
| 4 | **Taschenrechner**: Fenster, rechnet mit demselben Code wie die Suche | neu, klein |
| 5 | **Nachtlicht**: wärmere Farben am Abend, nach Uhrzeit | Kompositor, Schalter in Seitenleiste und Anzeige |
| 6 | **Firmware-Updates** für Mainboard und SSD, bei den Updates im Store | `fwupd` aus Void |
| 7 | **LibreOffice** bei der Einrichtung anbieten, nicht vorinstallieren | `niwoe-os`, Installer |
| 8 | **Farbwelten**: 5 bis 10 eigene, jede dunkel und hell als Paar; keine fremden Themen | `niwoe-tokens/src/color.rs` ist die eine Quelle |

## Suche in der Mitte

Vorhanden: Programme, Fenster, Einstellungen, Tastenkürzel, Store, Zwischenablage (`hub_state.rs`). Es fehlen: Dateien als Treffer und
das Rechnen (`2+4`, Prozent, Klammern, Einheiten). Später Mails, Termine und Kontakte. Alles bleibt auf dem Rechner.

## Mail

- **Gestaltete Mails** zeichnet WebKit in einer Sandbox (fertig, [mail.md](mail.md)).
- **Anbieter:** erst die mitgelieferte Liste (Auszug der Thunderbird-Datenbank, MPL-2.0), dann die Auskunft des
  Anbieters, sonst von Hand. Ein Passwort geht nur an Server, die der Nutzer gesehen hat, und nie unverschlüsselt.
- **Microsoft** nimmt nur die Anmeldung im Browser (OAuth2): eigener Schritt, NIWOE muss dort angemeldet werden.

## Nach dem Umzug auf Arch (Nutzer, 30.12.2026)

Vor den Punkten 2 bis 8. Bestellt vom Nutzer, wie es gebaut wird, ist ein Vorschlag:

1. **Gestaltete Mails ansehen.** Mit dem WebKit von Arch prüfen, dann entscheidet der Nutzer. Reiner Text gefällt ihm bisher
   besser: ruhiger, und er passt zu unserem Aussehen. Vorschlag: Text zuerst, die Gestaltung je Mail auf Knopfdruck.
2. **Mail im Hintergrund.** Neue Mails melden sich über unsere Benachrichtigungen; ein Klick öffnet genau diese Mail.
   Nach dem Schließen läuft nur der Dienst weiter (`post.rs`, heute ein Thread im Fenster), ohne Fenster und ohne Platz in
   der Leiste, dafür mit Symbol im Tray (`status_notifier.rs`). Beenden geht dort.
   Mehrere neue Mails auf einmal ergeben eine Meldung, das erste Abholen keine. Auf dem Sperrbildschirm steht kein Inhalt.
   Start mit der Anmeldung ist ein Schalter.
3. **Passwörter im Hintergrund** und Wiederöffnen mit einer Berührung: gebaut, siehe [passwoerter.md](passwoerter.md).
4. **sudo und Rechte-Dialog mit dem YubiKey:** gebaut, siehe [yubikey.md](yubikey.md).

## Basis Arch statt Void (entschieden, Nutzer 30.12.2026)

Void liefert Korrekturen teils zu spät (WebKitGTK, Samba, gdk-pixbuf). NIWOE ist umgezogen ([pflege.md](pflege.md)). Vorgaben: offizielle Arch-Repos, Flathub nur nach Zustimmung wie heute,
AUR höchstens als Schalter, der aus ist.
