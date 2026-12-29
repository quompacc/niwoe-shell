# Passwörter

Stand: 29.12.2026. Fertig ist der Kern `crates/niwoe-vault`, ein Fenster gibt es noch
nicht. Entwurf vom Nutzer angenommen (29.12.2026):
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
3. Die neue Datei wird im Speicher zur Probe geöffnet und verglichen.
4. Der alte Stand kommt verschlüsselt in einen Ordner auf diesem Rechner (20 Stück).
5. Noch einmal nachsehen, ob jemand geschrieben hat, dann ersetzen.

**Grenze:** Schreibt ein anderes Gerät genau zwischen dem letzten Nachsehen und dem
Ersetzen, gewinnt dieser Rechner; der andere Stand ist dann nur auf jenem Gerät. Haben
beide Seiten denselben Eintrag geändert und er hat Anhänge, kann das Speichern mit
`Conflict` enden, statt etwas zu verlieren.

## Verschlüsselung

Empfohlen: KDBX 4.1, AES-256, Argon2id, 64 MB, Runden auf rund eine Sekunde gemessen.
Mehr Speicher wäre stärker, iOS gibt dem automatischen Ausfüllen aber wenig; mit
KeePassium ist das noch zu prüfen. Schwächere Datenbanken werden erkannt und nur auf
Wunsch umgestellt (`strengthen`).

## Abhängigkeit `keepass`

Fest angeheftet (0.18.14): Sie wird oft veröffentlicht, das Schreiben nennt sie selbst
experimentell. Vor jedem Wechsel die Tests laufen lassen, auch gegen KeePassXC
(`cargo test -p niwoe-vault -- --ignored`). Bekannt und hier abgefangen: Absturz bei
kaputtem Kopf (#395), Reihenfolge des Verlaufs (#389), acht statt sechs Ziffern (#412).
Offen: Klartext in Zwischenspeichern wird nicht gelöscht (#391), keine Grenze beim
Entpacken (#411). Deshalb kommt der Kern in einen eigenen Prozess mit Grenzen.

## Offen

Fenster, YubiKey, Wörter im Generator, eigener Prozess, Sperren bei Ruhezustand, KDBX 3.1
mit echten Dateien, Fuzzing, Sicherheitsprüfung, Paket und Installer.
