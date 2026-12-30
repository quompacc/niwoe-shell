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
3. **Passwörter im Hintergrund**, ebenso mit Symbol im Tray. Nach dem Start des Rechners öffnet nur die volle
   Anmeldung (Hauptpasswort und was sonst eingestellt ist). Später gesperrt, genügt der YubiKey mit einer Berührung.
   Wann gesperrt wird, soll einstellbar sein (heute fest 5 Minuten).
   - Der Stick muss den Schlüssel wirklich freigeben, nicht nur „ja“ sagen: Beim Sperren wird der Schlüssel der
     Datenbank mit einem Geheimnis verschlüsselt, das nur der Stick nach einer Berührung liefert (FIDO2 `hmac-secret`),
     und der Klartext gelöscht. Es steht nur im Arbeitsspeicher; nach Neustart, Beenden oder mehreren Fehlversuchen
     gilt wieder die volle Anmeldung.
   - FIDO2 belegt keinen der beiden Plätze des Sticks. Zuerst mit dem alten Stick (5.2.7) prüfen; an den beiden
     genutzten nichts ohne Freigabe des Nutzers. Braucht voraussichtlich `libfido2`: vorher fragen.
   - Ein YubiKey, der schon zum Öffnen der Datenbank gehört, wird beim Speichern weiter gebraucht (`stick.rs`).
4. **sudo mit dem YubiKey** (`pam_u2f`): Berühren statt Passwort, das Passwort bleibt als zweiter Weg. Beide Sticks
   anmelden. Gilt für `sudo` und unseren polkit-Dialog, nicht für die Anmeldung am Rechner: Ohne
   das Passwort bliebe der Schlüsselbund zu, und mit ihm Mail. Nur mit offener Root-Konsole einrichten.

## Basis Arch statt Void (entschieden, Nutzer 30.12.2026)

Void liefert Korrekturen teils zu spät (WebKitGTK, Samba, gdk-pixbuf). NIWOE zieht um; der Nutzer bereitet das selbst vor,
bis dahin gelten die Void-Regeln in `CLAUDE.md`. Vorgaben: offizielle Arch-Repos, Flathub nur nach Zustimmung wie heute,
AUR höchstens als Schalter, der aus ist.
