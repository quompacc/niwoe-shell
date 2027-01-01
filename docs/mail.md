# Mail

`niwoe-mail` (`crates/niwoe-mail`), ein Prozess als Nutzer ohne Sonderrechte. Klein, für jeden Anbieter, Aussehen aus
der einen Quelle. Reihenfolge der Schritte: [VORHABEN.md](VORHABEN.md).

## Konto einrichten

1. Die Adresse. `find.rs` sucht die Server und verrät dabei nur die Domain, nie die Adresse:
   eigene Liste (`own.tsv`), Liste von Thunderbird (`providers.tsv`, MPL-2.0, erzeugt mit `tools/mail/providers.py`),
   wer die Post der Domain annimmt (MX), die Auskunft des Anbieters (`config-v1.1.xml`, nur https), SRV-Einträge.
2. Die gefundenen Server stehen im Fenster, erst dann wird nach dem Passwort gefragt. „Von Hand“ ändert jeden Wert;
   wird nichts gefunden, geht es gleich dort weiter.
3. Beide Server werden mit dem Passwort geprüft. Erst wenn beide zustimmen, wird das Konto gespeichert.

Anbieter, die nur über ihre Seite im Browser hineinlassen (Microsoft, OAuth2), gehen noch nicht; das Fenster sagt es.

## Abholen und speichern

`post.rs` ist der Dienst dahinter: ein Thread mit der Datenbank und je Konto einer Verbindung (`sync/`). Reihenfolge:
Ordner, Köpfe der letzten 90 Tage (Posteingang zuerst), die 30 neuesten Mails des Posteingangs ganz, dann IDLE. Alle
fünf Minuten werden die anderen Ordner gefragt. Bricht die Verbindung ab, geht es dort weiter, mit wachsenden Pausen.
Nach einem abgelehnten Passwort wird nicht von selbst weiter versucht: Anbieter sperren sonst das Konto.

- **Abholen ändert nichts:** Ordner öffnet `EXAMINE`, Mails liest `BODY.PEEK`. Geändert wird nur, was der Nutzer tut,
  siehe „Ändern“. Was hinausgehen darf, steht in `sync/wire.rs`.
- **Datenbank:** `~/.local/share/niwoe/mail/mail.db` (0600), verschlüsselt mit Voids SQLCipher. Der Schlüssel sind 32
  zufällige Bytes im Schlüsselbund. Ohne Verschlüsselung in der Bibliothek geht sie nicht auf. Fehlt der Schlüssel,
  wird nie ein neuer über eine vorhandene Datenbank gelegt; „Alles neu abholen“ wirft sie weg, wenn der Nutzer es will.
- Mails mit mehr als 25 MB werden nicht geholt. Ganze Mails belegen höchstens 500 MB, die am längsten ungelesenen
  gehen zuerst. Wird ein Konto entfernt, gehen seine Mails auf diesem Rechner mit.
- Schritte der Datenbank stehen in `store/mod.rs`; ein veröffentlichter Schritt wird nie geändert.
- „Alle Nachrichten“ und „Markiert“ (Gmail) wiederholen nur andere Ordner und werden nicht geholt. Sagt ein Server
  nicht, wozu ein Ordner dient, zählt sein Name (`net/folders.rs`).

Gebaut wird gegen `sqlcipher-devel`.

## Ändern

Gelesen, ungelesen, markiert, verschoben, gelöscht (`store/tasks.rs`, `sync/outbox.rs`):

- Es zählt hier sofort und steht als Auftrag in der Datenbank (`task`), bis der Server zugestimmt hat; auch ohne Netz
  und nach einem Neustart. Lehnt der Server ab, ist alles wie vorher, und das Fenster sagt es.
- Jeder Befehl nennt genau eine Mail. Vorher wird geprüft, ob die Nummern des Ordners noch dieselben sind; sonst
  geschieht nichts. Nur solange ein Ordner dafür offen ist (`SELECT`), lässt `sync/wire.rs` solche Befehle hinaus.
- Kann ein Server nicht verschieben, wird kopiert und danach entfernt. Bricht die Verbindung dazwischen ab, gibt es
  keine zweite Kopie. Kann er nicht einzeln entfernen und haben andere Programme dort weitere Mails als gelöscht
  gekennzeichnet, bleibt die Mail am Server gekennzeichnet liegen und wird hier nicht mehr gezeigt.
- Löschen heißt: in den Papierkorb. Im Papierkorb, oder wenn das Konto keinen hat, wird endgültig gelöscht, nur nach
  Rückfrage.
- Ungelesen zählt auch die älteren Mails, die nicht hier sind (`UID SEARCH … UNSEEN`).

Es geht jeweils eine Mail; mehrere auf einmal auswählen kann das Fenster noch nicht.

## Schreiben und senden

`letter.rs` baut die Mail, `store/letters.rs` bewahrt sie, `net/smtp.rs` sendet, `sync/letters.rs` legt die Kopie in
„Gesendet“. Im Fenster: `ui/writing.rs` (die Seite), `ui/desk.rs` (was mit ihr geschieht).

- Neu (Strg+N), antworten (Strg+R, mit Umschalt allen), weiterleiten (Strg+L, mit den Anhängen), senden (Strg+Eingabe).
  Ein `mailto:`-Verweis in einer Mail öffnet die Seite und füllt nur An, Kopie, Betreff und Text.
- Was geschrieben ist, steht nach zwei Sekunden in der verschlüsselten Datenbank (`letter`, `letter_file`) und links
  unter „Mail schreiben“. Es liegt nur auf diesem Rechner, nicht im Ordner „Entwürfe“ des Anbieters.
- **Nie doppelt:** Vor dem Senden steht in der Datenbank, dass es losgeht. Endet alles mitten darin, oder kommt auf die
  ganze Mail keine Antwort, heißt sie „unklar“ und geht erst wieder hinaus, wenn der Nutzer es will. Lehnt der Server
  einen Empfänger ab, bekommt sie niemand. Ohne Netz wartet sie auf die nächste Verbindung.
- **Kopie in „Gesendet“:** Erst wird dort nach der `Message-ID` gesucht (manche Anbieter legen sie selbst ab), dann
  `APPEND`, höchstens fünf Versuche. Gmail und Microsoft legen immer selbst ab.
- Die Mail verrät weder Programm noch Rechner noch Zeitzone. Blindkopien stehen nur im Umschlag. Kein getipptes Zeichen
  kann eine neue Kopfzeile beginnen. Höchstens 25 MB, 100 Empfänger, 20 Anhänge.
- Der Name neben der Adresse kommt vom Benutzerkonto des Systems und lässt sich auf der Seite des Mailkontos ändern.
- Wird das Fenster geschlossen, während noch gesendet wird, wartet es damit; ein zweites Schließen gilt sofort.

Es fehlen: gestaltete Mails schreiben, Unterschrift, Vorschläge für Adressen, Dateien hineinziehen.

## Ansicht

Links Konten und Ordner, daneben die Liste, rechts die Mail; unter 1024 Pixeln Breite Liste oder Mail. Bei mehreren
Konten steht „Alle Posteingänge“ oben. `desk.rs` macht aus der Datenbank, was das Fenster zeigt, alles bereinigt;
`ui/mails.rs` hält Liste und Auswahl, `ui/page.rs` bricht die Mail um. Das Fenster fragt nie selbst die Datenbank,
sondern den Dienst (`Post::list`, `older`, `read`), und hört die Antwort als `News`.

- Textmails zeichnet das Fenster selbst, gestaltete WebKit (nächster Abschnitt). Verweise in Textmails lassen sich
  noch nicht öffnen.
- **Anhänge** (`post/parts.rs`): Ein Klick auf die Zeile öffnet sie, der Knopf am Ende speichert sie. Geöffnet wird nur, was
  man ansieht: Bilder, Ton, Film, PDF, Text und Office-Dateien ohne Makros. Alles andere (Programme, Skripte, HTML, SVG,
  Archive) und alles, dessen Endung das System nicht kennt, lässt sich nur speichern. Zum Ansehen liegt die Datei schreibgeschützt in `$XDG_RUNTIME_DIR/niwoe-mail`, also
  im Arbeitsspeicher und nur bis zum Abmelden: Die Mail auf der Platte ist verschlüsselt, der Anhang soll nicht offen
  daneben liegen.
- Warnungen am Absender: anderer Name als Adresse, Antwort an einen anderen Anbieter, täuschend ähnliche Domain, vom
  Anbieter nicht bestätigt.
- Verweise im Text sind anklickbar (`ui/text.rs`), auch ohne `https://` davor, mit denselben Warnungen wie in gestalteten
  Mails. Wird eine gestaltete Mail als Text gezeigt, führen die Wörter eines Verweises weiter an sein Ziel
  (`clean::html_to_linked_text`); ohne WebKit ginge es sonst verloren.
- Text lässt sich mit der Maus markieren und kopieren (Strg+C, Strg+A). Die rechte Maustaste kopiert das Markierte, den
  ganzen Text, auch den einer gestalteten Mail, oder das Ziel eines Verweises. Im Bild einer gestalteten Mail markieren
  geht nicht.
- Eine Mail, die offen und angekommen ist, gilt als gelesen. Knöpfe darüber, die rechte Maustaste in der Liste, Entf.

## Kalender und Kontakte

Eine schmale Leiste am Rand (`ui/area.rs`, Strg+1 bis 3) führt zu Mail, Kalender und Kontakten; jeder Bereich hat seine
eigene Spalte, was offen war, bleibt offen. `src/cal/` in der Bibliothek, `post/calendar.rs` im Dienst. **Termine**
lassen sich anlegen, ändern und löschen, **Kontakte** bisher nur lesen.

- **Kalender im Fenster:** Tag, Woche, Monat und Jahr (`cal::View`, gemerkt als `view` in `mail.toml`). Zustand und Tasten in
  `ui/dates.rs`, Plätze in `ui/dates_place.rs`, die Stunden in `ui/hours.rs`.
- **Ein Termin wird angelegt oder geändert** auf der Seite des Tages (`ui/plan.rs`, `ui/planning.rs`; Strg+N, Strg+Eingabe
  speichert). Geschrieben wird sofort beim Anbieter, es gibt keine Warteschlange: Klappt es nicht, bleibt die Seite mit dem
  Getippten stehen und sagt, warum. Ein neuer Termin behält beim zweiten Versuch seinen Namen und liegt darum nie doppelt.
- **Im Text eines Termins ändern sich nur die betroffenen Zeilen** (`cal/lines.rs`, `cal/change.rs`): Erinnerungen und
  alles, was NIWOE nicht kennt, bleiben stehen. Zeiten bekommen die Zone des Rechners mit ihrer Beschreibung (`cal/zone.rs`).
- **Fremde Änderungen werden nie überschrieben** (`cal/write.rs`): `If-Match` nennt die Fassung, die hier liegt. Ist es dort
  eine andere, wird sie geholt und die eigene Änderung einmal darauf versucht; betrifft beides dasselbe, sagt die Seite das.
- **Noch gesperrt:** Termine mit Eingeladenen (der Server könnte ihnen schreiben), Kalender ohne Schreibrecht
  (`current-user-privilege-set`), und die Zeiten einer Serie. Aus einer Serie lässt sich ein einzelner Termin löschen.
- **Kontakte** (`ui/people.rs`): Liste mit Suche, daneben die Karte. Ein Adressbuch liegt wie ein Kalender in der Datenbank
  (`kind` = 1), ein Kontakt wie ein Termin; `cal/people.rs` liest ihn (vCard).
- **Fotos** (`cal/faces.rs`): Manche Anbieter legen sie in den Kontakt, iCloud nennt nur eine Adresse auf
  `gateway.icloud.com` und will dort dasselbe Passwort. Geholt wird nur beim selben Besitzer und verschlüsselt (`may_lead`),
  bei anderen gar nicht. Behalten wird ein kleines JPEG von eigener Hand (Tabelle `face`), das fremde Bild nie. Lehnt der
  Bilderserver das Passwort ab, fragt NIWOE dort erst wieder, wenn der Nutzer mit F5 aktualisiert.
- **Verbinden will der Nutzer selbst:** Die Seite „Kalender verbinden“ oder „Kontakte verbinden“ (`ui/links.rs`) nennt zuerst den Server, erst der Knopf schickt das
  Passwort des Mailkontos dorthin. Die Adresse steht danach als `calendar` oder `contacts` in `mail.toml`; „Trennen“ wirft das Geholte hier weg.
- **Server finden** (`cal/place.rs`): kleine Liste nach dem Mailserver, sonst der SRV-Eintrag der Domain. Er ist nicht
  signiert, darum zählt nur ein Server desselben Besitzers; dasselbe gilt für jede Umleitung und jeden Verweis des Servers.
  Google lässt nur über den Browser hinein und geht noch nicht. Von Hand eintragen (Nextcloud) geht noch nicht.
- **Abgleich** (`cal/sync.rs`): alle 15 Minuten und mit F5. Nur Kalender mit neuer Kennung werden angesehen, nur geänderte
  Termine geholt. Nach einem abgelehnten Passwort erst wieder, wenn der Nutzer es will.
- **Rechnen** (`cal/dates.rs`): `calcard` 0.3.14 liest Termine und löst Serien auf. Drei seiner Fehler werden vorher
  berichtigt (`mend`): Ein verschobener Termin einer Serie stand doppelt da, wenn seine Versionsnummer eine andere war als die der Serie, Serien mit Zeiten in UTC lagen eine Stunde oder zwei daneben, und ein Serienende in UTC verlor den
  letzten Tag. `tests_dates.rs` hält alles fest; bei einer neuen Version prüfen, ob `mend` noch nötig ist.
- Termine liegen in derselben verschlüsselten Datenbank (`calendar`, `event`). Text von außen wird bereinigt.
- `tools/mail/caldav.sh` prüft den Abgleich und das Schreiben, auch mit zwei Programmen zugleich, gegen einen echten Server (Radicale), der nur dafür läuft.

Es fehlen: anlegen und ändern, Einladungen aus Mails, Erinnerungen, Vorschläge aus den Kontakten im Feld „An“.

## Suchen

- Das Feld steht über der Liste (Strg+F). Beim Tippen kommt sofort, was hier liegt: jedes Wort, auch mitten in einem
  anderen, ohne Groß- und Kleinschreibung und Umlautpunkte (`niwoe_i18n::plain`, auch für Musik). Gesucht wird in allen
  Ordnern aller Konten außer Spam und Papierkorb; wer dort beginnt, sucht nur dort. Der Ordner steht am Treffer.
- `message_text` hält dafür Kopf und Text jeder Mail in vereinfachter Schreibweise, verschlüsselt wie der Rest. Den Text
  gibt es erst, wenn eine Mail einmal ganz hier war; er bleibt, wenn ihr Inhalt wieder Platz macht. Kein Volltextindex:
  30.000 Mails mit 5.000 Texten brauchen höchstens 60 ms (`finding_speed`), und ein Index fände keine Wortteile.
- „Auch beim Anbieter suchen“ (Enter) fragt die Server mit `UID SEARCH TEXT`, je Ordner die neuesten 200. Die Wörter
  gehen als Literale hinaus und können kein Befehl sein (`wire::look_for`). Was dabei neu herkommt, ist `apart`: Es steht
  in keiner Liste, bis sie dort ankommt, und geht beim nächsten Start wieder.

## Gestaltete Mails

Seit 31.12.2026 steht zuerst der Text da, die Gestaltung zeigt ein Knopf („Mit Gestaltung zeigen“, zurück „Als Text zeigen“).
Hat eine Mail keinen Text, kommt sie gleich gestaltet. WebKit läuft damit nur, wenn es jemand will.

1. `clean/html.rs` schreibt jeden HTML-Teil neu aus einer Liste dessen, was bleiben darf. Skripte, Formulare, Rahmen, SVG
   fallen weg, CSS ohne alles, was etwas nachlädt (`clean/css.rs`). Ein Verweis bekommt statt des Ziels eine Nummer.
2. `web/` startet für diese eine Mail `niwoe-mail-page` in einer Sandbox (`niwoe_sys::sandbox`, dieselbe wie bei der
   Vorschau): kein Netz, kein Zuhause, keine anderen Programme, auch nicht der Bildschirm. GTK bekommt dort einen eigenen,
   der nichts zeigt (`web/screen.rs`). WebKit führt keine Skripte der Mail aus.
3. Zurück kommen ein Bild in der Auflösung des Bildschirms und die Orte der Verweise mit ihrer Nummer, gelesen wie die
   Angabe eines Fremden. Wohin ein Verweis führt, weiß nur das Fenster. Danach endet der Prozess; er dauert rund eine
   Sekunde und braucht etwa 230 MB.

- Höchstens 20 Sekunden, 800 MB (die Sandbox zählt selbst mit: feste Grenzen verträgt WebKit nicht) und 16000 Pixel Höhe.
  Geht es nicht, zeigt das Fenster den Text und sagt es.
- Bringt eine Mail eigene Farben mit, steht sie auf einem weißen Blatt, sonst nimmt sie die des Fensters.
- Bilder, die in der Mail stecken, werden gezeigt (PNG, JPEG, GIF, WebP; zusammen 12 MB). Der
  Rest von `web/` kennt kein Netz.
- **Bilder aus dem Netz** (`pictures.rs`) kommen nur, wenn der Nutzer in dieser Mail „Bilder laden“ drückt; gemerkt wird das
  nicht. Der Absender erfährt dabei, dass und wann sie geöffnet wurde, darum steht das neben dem Knopf. `curl` holt sie:
  nur HTTPS auf Port 443 (`http://` wird umgeschrieben), mit nichtssagender Kennung, ohne Cookies und Proxy, höchstens 5 MB und 10 Sekunden je
  Bild, 100 Bilder, 25 Sekunden für alle. Den Namen lösen wir selbst auf und geben nur öffentliche Adressen weiter, auch
  bei jeder Umleitung: Eine Mail darf nicht an den Router oder ein Gerät zu Hause. Was für ein Bild es ist, sagen seine
  ersten Bytes, nicht der Server. In die Sandbox gelangt es wie ein beigelegtes. Zählpixel werden nie geholt.
- Unter dem Zeiger steht, wohin ein Verweis führt. Zeigt sein Text eine andere Adresse oder sieht das Ziel nach einer
  Falle aus, steht der Grund dabei, und erst ein zweiter Klick öffnet es.
- `webkit2gtk-4.1` ist auf Arch eine Abhängigkeit des Pakets (Nutzer, 31.12.2026). Es wird nur in der Sandbox geladen, beim Namen (`web/webkit.rs`);
  fehlt es, zeigt das Fenster ohne weiteren Hinweis den Text (`web::is_there`). Dasselbe gilt für die Baureihe, bei der Void
  stehen blieb (Bibliothek `0.19`, WebKit 2.50) und jede ältere: Andere Programme bringen sie mit, etwa `wxWidgets-gtk3`.

## Vorgabe: WebKit nur gepflegt (30.12.2026)

Arch hält `webkit2gtk-4.1` aktuell; Voids Paket stand seit Januar 2026 bei 2.50.4, mit gut 330 offenen CVEs.
Der Nutzer will nichts auf ein Paket bauen, das liegen bleibt. Darum:

- `niwoe-mail` wird nur mit einem gepflegten WebKit veröffentlicht. Die Sandbox begrenzt den
  Schaden, sie ersetzt keine Aktualisierung.
- Alles muss ohne WebKit gehen: Fehlt `webkit2gtk-4.1`, zeigt das Fenster den Text.
- WebKit bleibt hinter `web/` austauschbar. Kein anderer Teil ruft es auf, und schreiben, senden und Anhänge bauen
  nicht darauf auf.
- Auf Arch ist WebKit deshalb wieder erlaubt und wird mitgeliefert. `tools/cve` prüft es wie jedes andere Paket.

## Sicherheit

- TLS 1.2 oder neuer, Zertifikate gegen den Speicher des Systems geprüft, kein Schalter dagegen. STARTTLS ist Pflicht,
  wo es gewählt ist: Ohne Verschlüsselung wird nichts gesagt, auch nicht der Benutzername. Tests: `net/*_tests.rs`.
- Das Passwort liegt nur im Schlüsselbund (`secret.rs`, `secret-tool`, über Pipes, nie in einer Befehlszeile).
  `~/.config/niwoe/mail.toml` (0600) kennt Adresse und Server. Ist die Datei unlesbar, wird sie nicht überschrieben.
- Was ein Server sagt, wird weder gezeigt noch protokolliert. Jede Antwort hat eine Zeit- und eine Mengengrenze.
- Kein Speicherabbild, kein ptrace durch andere Programme des Nutzers.

## Von Hand prüfen

- `cargo test -p niwoe-mail --lib -- --ignored real_`: echte Anbieter suchen, echte Server grüßen, ohne Anmeldung.
- `tools/mail/keyring.sh`: der Schlüsselbund, in einer eigenen Sitzung mit eigenem Schlüsselbund.
- `NIWOE_MAIL_PREVIEW=<Ordner> cargo test -p niwoe-mail preview`: Bilder des Fensters.

## Im Hintergrund

Seit 31.12.2026: Minimieren und Schließen legen das Fenster weg, der Prozess holt weiter Mails. Er steht nur noch als
Symbol in der Leiste (`niwoe_client::background`, auch für andere Programme): Klick öffnet das Fenster, das Menü hat
„Mail schreiben“, „Mit der Anmeldung starten“ (ab Werk aus) und „Beenden“. Ohne Konto endet Mail mit dem Fenster.

- **Neue Mails** meldet eine Benachrichtigung mit Absender und Betreff, mehrere auf einmal eine gemeinsame; ein Klick
  öffnet die neueste. Neu ist, was im Posteingang über der zuletzt gesehenen UID liegt und ungelesen ist
  (`Event::Arrived`): auch, was kam, während der Rechner aus war, nie das erste Abholen eines Kontos.
- **Ein Mal je Benutzer:** Ein zweiter Start reicht seine Worte (`mailto:`) an den ersten weiter und endet.
- Der Sperrbildschirm zeigt keine Meldungen.
