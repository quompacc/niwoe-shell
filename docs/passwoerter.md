# Passwörter

Stand: 29.12.2026. Fertig sind der Kern `crates/niwoe-vault` und ein Fenster, das liest
und schreibt (`crates/niwoe-passwords`, Paket `niwoe-passwords`, ab 0.29.0 im Metapaket und damit im Installer). Entwurf vom Nutzer angenommen (29.12.2026):
https://claude.ai/artifact/5HmCjc3Mp35EQLc9xNrA8j

## Vorgaben des Nutzers

- KeePass-Dateien lesen und schreiben, ganz im Aussehen von NIWOE, übersichtlich: ein
  Eintrag zeigt alles auf einen Blick, auch Einmalcode und weitere Passwörter.
- Die Verschlüsselung wählt das Programm („Empfohlen“), daneben „Manuell“.
- Hauptpasswort, Schlüsseldatei und YubiKey. Keine Browser-Erweiterung.
- Die Datei liegt auf einem NAS und ist auf mehreren Geräten zugleich offen.

## Speichern

1. Datei neu lesen. Ist sie anders als zuletzt, wird zusammengeführt: je Eintrag gilt der
   neuere Stand, der andere steht im Verlauf.
2. Danach muss jeder Stand beider Seiten noch da sein, sonst wird nicht gespeichert
   (`merge.rs`). Das Zusammenführen selbst macht `keepass` (`_merge`, dort unfertig).
   Was dort fehlt, ergänzt `merge.rs`: Verläufe kommen auch dann zusammen, wenn der
   heutige Stand gleich ist. Wer etwas nach dem endgültigen Löschen verschiebt oder
   zurückholt, behält es. Von zwei Papierkörben bleibt der neuere, der andere kommt hinein.
3. Die neue Datei wird im Speicher zur Probe geöffnet und verglichen.
4. Der alte Stand kommt verschlüsselt in einen Ordner auf diesem Rechner (20 Stück).
5. Noch einmal nachsehen, ob jemand geschrieben hat, dann ersetzen.

**Grenze:** Schreibt ein anderes Gerät genau zwischen dem letzten Nachsehen und dem
Ersetzen, gewinnt dieser Rechner; der andere Stand ist dann nur auf jenem Gerät. Haben
beide Seiten denselben Eintrag geändert und er hat Anhänge, kann das Speichern mit
`Conflict` enden, statt etwas zu verlieren. Ebenso, wenn zwei Geräte Ordner gegenseitig
ineinander verschieben (NIWOE kann Ordner noch nicht verschieben, andere Programme schon).

## Verschlüsselung

Empfohlen: KDBX 4.1, AES-256, Argon2id, 64 MB, Runden auf rund eine Sekunde gemessen.
Mehr Speicher wäre stärker, iOS gibt dem automatischen Ausfüllen aber wenig; mit
KeePassium ist das noch zu prüfen.

Manuell (`cipher::Manual`): AES-256 oder ChaCha20, Argon2id oder Argon2d, 64 MB bis 1 GB,
1 bis 5 Sekunden, 1 bis 8 Threads. Schwächer als „Empfohlen“ im Speicher geht nicht. Auch
eine Schlüsseldatei wird hier gewählt oder angelegt.

Schwächere Datenbanken, auch KDBX 3.1, zeigen links „Verschlüsselung erneuern“. Umgestellt
wird erst nach Rückfrage (`strengthen`); der alte Stand bleibt in der Ablage.

## Neue Datenbank

„Neue Datenbank“ auf der Karte zum Entsperren oder dort Strg+N: Hauptpasswort zweimal,
Verschlüsselung, dann der Ort. Eine vorhandene Datei wird nie ersetzt, auch nicht, wenn im
Dateidialog „Ersetzen“ gewählt wird. Unter 12 Zeichen warnt die Karte, verbietet es aber
nicht. Wird währenddessen gesperrt, bleibt es gesperrt.

## Abhängigkeit `keepass`

Fest angeheftet (0.18.14): Sie wird oft veröffentlicht, das Schreiben nennt sie selbst
experimentell. Vor jedem Wechsel die Tests laufen lassen, auch gegen KeePassXC
(`cargo test -p niwoe-vault -- --ignored`). Bekannt und hier abgefangen: Absturz bei
kaputtem Kopf (#395), Reihenfolge des Verlaufs (#389), acht statt sechs Ziffern (#412).
Offen: Klartext in Zwischenspeichern wird nicht gelöscht (#391), keine Grenze beim
Entpacken (#411), siehe „Sicherheitsprüfung“.

## Fenster

`niwoe-passwords [Datei]`, eigener Wayland-Client wie `niwoe-files`. Links Suche und Baum,
in der Mitte Liste oder Eintrag, rechts die Fakten, bei wenig Breite darunter. Tippen
sucht. Der Weg oben („Alle Einträge › Ordner › Eintrag“) ist anklickbar. Strg+B, C und T kopieren Benutzername, Passwort und Einmalcode, Strg+L sperrt.

- **Speicher:** kein Speicherabbild, für andere Programme des Benutzers über ptrace und
  `/proc` nicht lesbar (`PR_SET_DUMPABLE`). Das Portal lehnt so einen Prozess ab, deshalb
  fragt ein zweiter ohne Geheimnisse nach Dateien (`choose.rs`).
- **Zwischenablage:** gekennzeichnet mit `x-kde-passwordManagerHint`, nach 20 s und beim
  Sperren gelöscht. Hat dann ein anderes Fenster den Fokus, kann der Kompositor das Löschen
  ablehnen; angeboten wird der Text trotzdem nicht mehr.
- **Sperren:** Strg+L, 5 Minuten ohne Eingabe, vor dem Ruhezustand und mit dem Bildschirm.
  `niwoe-lock` schreibt dazu bei jedem Sperren `$XDG_RUNTIME_DIR/niwoe/screen-lock/locked`
  (`niwoe_sys::screen_lock`, ohne D-Bus). Das Fenster ersetzt sein Bild sofort, auch hinter
  dem Sperrbildschirm. Eine fremde Bildschirmsperre bemerkt es nicht.
- **Hauptpasswort ändern** („Alle Einträge“, `Vault::rekey`): fragt nach dem bisherigen,
  damit niemand am offenen Rechner aussperrt. Was andere Geräte schrieben, kommt vorher
  dazu; die neue Datei wird mit dem neuen Schlüssel geöffnet, bevor sie die alte ersetzt.
  Offene Geräte können danach nicht mehr speichern und sagen warum. Die 20 früheren Stände
  unter `~/.local/state/niwoe/passwords` öffnen weiter mit ihrem alten Passwort.
- **Schlüsseldatei** (`key_file.rs`): Format 2.0 (`.keyx`) mit Prüfsumme, 224 Bit Zufall
  (7 je Byte, so kommt die Prüfsumme ohne weiteres Crate aus `keepass`), nur für den
  Benutzer lesbar, ersetzt nie eine Datei. Vorgeschlagen wird der persönliche Ordner, nicht
  der der Datenbank. Mit KeePassXC geprüft.
- **YubiKey** (`stick.rs`, Fenster `ui/stick.rs`): zusätzlich zum Hauptpasswort. Er beantwortet
  eine Frage aus der Datei (HMAC-SHA1), jedes Speichern stellt eine neue: Der Stick muss also
  beim Öffnen und bei jedem Speichern stecken. Seine Antwort gilt nur für einen Vorgang (das
  Prüfen des Geschriebenen fragt dasselbe) und wird dann vergessen. Der Schalter sucht den Platz,
  der antwortet, zuerst Platz 2; noch einmal gedrückt der nächste, dann keiner. Steckt der
  gemerkte nicht, wird ein anderer gefragt (Ersatzstick mit demselben Geheimnis). Für eine neue
  Datenbank: erst anlegen, dann über „Hauptpasswort ändern“ dazunehmen.
- **YubiKey einrichten** (`stick_setup.rs`, Fenster `ui/setup.rs`): „Hauptpasswort ändern“ →
  „Einrichten“. Zeigt beide Plätze und schlägt nur einen freien vor. Einen belegten muss man selbst
  wählen; eine Warnung steht dabei, und der Knopf heißt dann „Platz … überschreiben“ (die Eingabetaste
  löst ihn nicht aus). Das Geheimnis (160 Bit aus dem Zufall des Systems) steht vorher zum
  Aufschreiben da und wird nirgends gespeichert. Danach wird der Stick gefragt, ob er damit richtig
  antwortet. Ein Ersatzstick bekommt dasselbe, gleich danach oder später vom Zettel. Geschrieben wird
  nur an einer Stelle (`challenge_response/src/setup.rs`), und direkt davor werden Nummer und Belegung
  noch einmal gelesen. Ist ein Platz mit einem Code geschützt, lehnt der Stick ab.
- **Das Gespräch mit dem Stick** (`crates/challenge_response`): eigenes Crate anstelle des
  gleichnamigen, das `keepass` sonst nähme (`[patch.crates-io]`); neu von außen ist nur `sha1`.
  Grund: Das andere füllt die Frage anders auf als KeePassXC, eine von 256 Dateien ginge dort nicht
  auf. Es übernimmt über `/dev/bus/usb` kurz die Tastatur-Schnittstelle und gibt sie zurück;
  FIDO bleibt unberührt. Belegung nur lesen: `cargo run -p challenge_response --example slots`.
- **Gemerkt** werden nur die Pfade von Datenbank und Schlüsseldatei, Nummer und Platz des
  YubiKeys (`~/.config/niwoe/passwords.toml`).

## Ändern

Neu (Strg+N), Bearbeiten (Strg+E), Speichern (Strg+S), Löschen in den Papierkorb, dort
nach Rückfrage endgültig. Einen Ordner legt an, wer im Feld „Ordner“ einen neuen Namen
tippt. Der Schlüssel für Einmalcodes geht als `otpauth://`-Adresse oder so, wie ihn
Webseiten in Gruppen zeigen.

- Geändert und gespeichert wird eine Kopie auf einem eigenen Thread. Scheitert es, bleiben
  Datei, Ansicht und Eingabe, wie sie waren.
- Ein Klick daneben verwirft nichts. Sperren, Ruhezustand und Schließen speichern, was im
  Formular steht; der Stand davor liegt im Verlauf. Zweimal Schließen wartet nicht mehr.
- **Datei nicht erreichbar** (`niwoe-vault/src/waiting.rs`): Beim Sperren und Schließen kommt das Getippte zuerst
  verschlüsselt nach `~/.local/state/niwoe/passwords/waiting`, mit dem Schlüssel der Datenbank, erst dann auf das NAS.
  Klappt das Speichern, verschwindet die Kopie; sonst kommt sie beim nächsten Entsperren dazu wie eine Änderung von
  einem anderen Gerät. Bekam die Datei inzwischen ein anderes Passwort, bleibt die Kopie liegen, und das Fenster sagt wo.
  Mit YubiKey entsteht sie nur, wenn der Stick antwortet.
- **Ordner** (`folders.rs`): Ein Klick zeigt, was darin ist, der Pfeil davor klappt nur auf
  und zu. Umbenennen mit Strg+E. Gelöscht wird in den Papierkorb, mit allem darin; von dort
  zurück an den alten Platz oder nach Rückfrage endgültig. Oberste Ebene, Papierkorb und ein
  Ordner, in dem der Papierkorb liegt, bleiben. Namen sind je Ebene einmalig.
- Legt ein anderes Gerät inzwischen etwas in einen gelöschten Ordner, bleibt es erhalten:
  im Papierkorb, oder der Ordner kommt mit ihm wieder. Beides ist getestet.
- **Ablaufdatum** (`ui/expiry.rs`): gewählt (3, 6, 12 Monate, nie) oder getippt. Es gilt bis
  23:59 Uhr des Tages; eine Uhrzeit aus anderen Programmen bleibt, solange niemand das Datum
  ändert. Ab 14 Tagen vorher steht der Eintrag unter „Passwort ändern“.
- Ein geändertes Passwort beendet ein abgelaufenes Ablaufdatum, wenn kein neues gesetzt wird.

Zum Ansehen mit erfundenen Einträgen: `NIWOE_PASSWORDS_PREVIEW=<Ordner>` (Bilder) oder
`NIWOE_PASSWORDS_SAMPLE=<neue Datei>` (Datenbank), siehe `ui/tests.rs`.

## Sicherheitsprüfung (29.12.2026)

Eigene Durchsicht von Kern, Fenster und den benutzten Teilen von `keepass`, keine
unabhängige Prüfung. Angenommene Angreifer: jemand mit Schreibzugriff auf das NAS, ein
anderes Programm ohne besondere Rechte, jemand am entsperrten Rechner.

Behoben:

- **Datei legt den Rechner lahm:** Speicher und Runden stehen unbewiesen am Dateianfang,
  `keepass` nahm bis zu 4 TB. `header.rs` prüft sie vorher (2 GB, 256 GB mal Runden, 64
  Threads, 1 Milliarde Runden bei AES). KeePass 1 (`.kdb`) wird abgelehnt.
- **Absturzprotokoll:** Die Meldung konnte Text aus der Datenbank enthalten. Jetzt stehen
  dort nur Zeit und Stelle (`install_silent`).
- **Bildschirmaufnahme:** Beide Kompositoren zeigen das Fenster in Bildschirmfotos, Aufnahmen und
  Übertragungen schwarz: niri mit `block-out-from "screen-capture"`, der eigene in
  `capture/private.rs`, dort auch das kleine Bild über der Taskleiste.
- **Absturz in einem Thread** ließ das Fenster ewig warten; jetzt kommt eine Meldung.

Geprüft und in Ordnung: Fälschen ohne Schlüssel (auch als untergeschobene 3.1-Datei),
Adressen nur `http` und `https`, Zufall des Generators, Zwischenablage, Speicherabbild,
Protokolle, Dateirechte. Kaputte Dateien werden massenhaft probiert (`tests/broken.rs`).
KDBX 4 öffnet verändert nie; fehlt nur die leere Endmarke, merkt `keepass` das nicht.

Restrisiken:

- **Ein älterer Stand auf dem NAS** wird nicht als solcher erkannt. Das kann das Format
  nicht; beim Speichern aus einem offenen Fenster geht nichts verloren.
- **KDBX 3.1** schützt den Dateianfang nur über eine Prüfsumme, die `keepass` nicht prüft.
  Wer die Datei ändern kann, kann geschützte Felder unlesbar machen, aber nicht lesen.
  Abhilfe: „Verschlüsselung erneuern“.
- **Wer das Hauptpasswort kennt**, kann eine Datei bauen, die beim Entpacken (#411) oder
  durch tiefe Verschachtelung das Programm beendet. Geheimnisse gibt das nicht preis.
  Ein eigener Prozess für den Kern brächte nur hier etwas.
- **Klartext im Speicher** wird nicht überall überschrieben (#391). Lesen kann ihn root,
  und er kann in die Auslagerungsdatei geraten; bei NIWOE liegt die nur bei
  verschlüsselter Installation geschützt.
- **Programme desselben Benutzers** können das Programm nicht auslesen, aber etwa
  Tastatureingaben über eine geänderte Umgebung abfangen. Dagegen hilft nur, ihnen nicht
  zu vertrauen.

## Offen


- Wörter im Generator, Anhänge hinzufügen, einen früheren Stand zurückholen, Ordner
  verschieben, den Papierkorb auf einmal leeren.
- Stärke des Passworts, Anhänge öffnen.
- YubiKey: Einrichten, Öffnen und Speichern am 30.12.2026 mit einem echten Stick (Firmware 5.2.7) geprüft,
  in beide Richtungen auch mit KeePassXC 2.8.0 (`niwoe-vault/examples/try_stick.rs`, ändert Platz 2).
  Auch die Pflicht zur Berührung, mit und ohne. Offen: Sperrt sich
  die Datenbank von selbst, während etwas getippt ist, und verlangt der Stick eine Berührung,
  geht das Getippte verloren, wenn niemand ihn berührt.
- Änderungen anderer Geräte zeigt das Fenster erst nach erneutem Entsperren.
- Ein YubiKey mit abgeschalteter Smartcard-Funktion (CCID) ist für den Benutzer nicht lesbar: Nur die
  Regeln von eudev und elogind für Smartcards geben ihn frei.
- Ältere Einmalcode-Felder (`TimeOtp-*`, `TOTP Seed`) und Verweise (`{REF:…}`) erscheinen roh.
- Große Datenbanken,
  KeePassium.

## Im Hintergrund

Seit 31.12.2026: Ist eine Datenbank offen, legt Schließen das Fenster nur weg; Minimieren tut das immer. Das Symbol in der
Leiste holt es zurück und kann sperren und beenden (`niwoe_client::background`). Gesperrt wird wie bisher: nach fünf
Minuten ohne Eingabe, mit dem Bildschirm und vor der Bereitschaft. Ein zweiter Start zeigt das laufende Fenster; eine
andere Datei sperrt zuerst, was offen ist. Über den Bus lässt sich nichts entsperren. Die Zeit bis zum Sperren
stellt das Menü des Symbols ein (1 bis 60 Minuten).

## Mit einer Berührung wieder öffnen

Schalter „Mit einer Berührung wieder öffnen“ auf der Sperrseite (`ui/reopen.rs`, `niwoe-vault/src/touch.rs`), ab Werk aus:

- Zuerst öffnet nur, was sonst eingestellt ist. Danach wird das Hauptpasswort mit einem Geheimnis verschlüsselt, das nur
  der YubiKey und nur nach einer Berührung liefert (FIDO2 `hmac-secret`, ChaCha20-Poly1305 aus `ring`). Ein neuer Stick
  braucht dabei einmalig zwei Berührungen.
- Das Verschlüsselte steht nur im Arbeitsspeicher. Beenden, Neustart, ein neues Hauptpasswort und drei falsche Antworten
  löschen es; keine Berührung zählt nicht als falsch.
- Gehört zur Datenbank selbst ein YubiKey oder eine Schlüsseldatei, wird das weiter zusätzlich gebraucht.
- `passwords.toml` merkt sich nur die Kennungen der Sticks. Sie öffnen nichts, auf dem Stick wird nichts gespeichert.
- FIDO2 machen die Programme aus `libfido2`. Ein Stick, der dafür seine PIN verlangt, geht nicht; das wird gesagt.
