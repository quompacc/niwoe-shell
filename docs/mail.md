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
