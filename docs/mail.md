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

## Ansicht

Links Konten und Ordner, daneben die Liste, rechts die Mail; unter 1024 Pixeln Breite Liste oder Mail. Bei mehreren
Konten steht „Alle Posteingänge“ oben. `desk.rs` macht aus der Datenbank, was das Fenster zeigt, alles bereinigt;
`ui/mails.rs` hält Liste und Auswahl, `ui/page.rs` bricht die Mail um. Das Fenster fragt nie selbst die Datenbank,
sondern den Dienst (`Post::list`, `older`, `read`), und hört die Antwort als `News`.

- Mails werden als Text gezeigt, auch gestaltete. Bilder und Verweise fehlen noch, Anhänge stehen nur mit Namen da.
- Warnungen am Absender: anderer Name als Adresse, Antwort an einen anderen Anbieter, täuschend ähnliche Domain, vom
  Anbieter nicht bestätigt.
- Eine Mail, die offen und angekommen ist, gilt als gelesen. Knöpfe darüber, die rechte Maustaste in der Liste, Entf.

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
