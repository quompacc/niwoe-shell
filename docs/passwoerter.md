# Passwörter

Stand: 29.12.2026. Fertig sind der Kern `crates/niwoe-vault` und ein Fenster, das liest
und schreibt (`crates/niwoe-passwords`, noch in keinem Paket). Entwurf vom Nutzer angenommen (29.12.2026):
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
KeePassium ist das noch zu prüfen.

Manuell (`cipher::Manual`): AES-256 oder ChaCha20, Argon2id oder Argon2d, 64 MB bis 1 GB,
1 bis 5 Sekunden, 1 bis 8 Threads. Schwächer als „Empfohlen“ im Speicher geht nicht. Auch
eine Schlüsseldatei wird hier gewählt; neu erzeugen kann das Programm noch keine.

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
Entpacken (#411). Deshalb kommt der Kern in einen eigenen Prozess mit Grenzen.

## Fenster

`niwoe-passwords [Datei]`, eigener Wayland-Client wie `niwoe-files`. Links Suche und Baum,
in der Mitte Liste oder Eintrag, rechts die Fakten, bei wenig Breite darunter. Tippen
sucht. Strg+B, C und T kopieren Benutzername, Passwort und Einmalcode, Strg+L sperrt.

- **Speicher:** kein Speicherabbild, für andere Programme des Benutzers über ptrace und
  `/proc` nicht lesbar (`PR_SET_DUMPABLE`). Das Portal lehnt so einen Prozess ab, deshalb
  fragt ein zweiter ohne Geheimnisse nach Dateien (`choose.rs`).
- **Zwischenablage:** gekennzeichnet mit `x-kde-passwordManagerHint`, nach 20 s und beim
  Sperren gelöscht. Hat dann ein anderes Fenster den Fokus, kann der Kompositor das Löschen
  ablehnen; angeboten wird der Text trotzdem nicht mehr.
- **Sperren:** Strg+L, 5 Minuten ohne Eingabe, vor dem Ruhezustand.
- **Gemerkt** werden nur die Pfade von Datenbank und Schlüsseldatei
  (`~/.config/niwoe/passwords.toml`).

## Ändern

Neu (Strg+N), Bearbeiten (Strg+E), Speichern (Strg+S), Löschen in den Papierkorb, dort
nach Rückfrage endgültig. Einen Ordner legt an, wer im Feld „Ordner“ einen neuen Namen
tippt. Der Schlüssel für Einmalcodes geht als `otpauth://`-Adresse oder so, wie ihn
Webseiten in Gruppen zeigen.

- Geändert und gespeichert wird eine Kopie auf einem eigenen Thread. Scheitert es, bleiben
  Datei, Ansicht und Eingabe, wie sie waren.
- Ein Klick daneben verwirft nichts. Sperren, Ruhezustand und Schließen speichern, was im
  Formular steht; der Stand davor liegt im Verlauf. Zweimal Schließen wartet nicht mehr.
- Ein geändertes Passwort beendet ein abgelaufenes Ablaufdatum.

Zum Ansehen mit erfundenen Einträgen: `NIWOE_PASSWORDS_PREVIEW=<Ordner>` (Bilder) oder
`NIWOE_PASSWORDS_SAMPLE=<neue Datei>` (Datenbank), siehe `ui/tests.rs`.

## Offen

- Hauptpasswort ändern, Schlüsseldatei erzeugen.
- Wörter im Generator, Ordner umbenennen und löschen, Anhänge hinzufügen, Ablaufdatum setzen,
  einen früheren Stand zurückholen.
- YubiKey, Stärke des Passworts, Anhänge öffnen.
- Sperren mit der Bildschirmsperre. `niwoe-lock` meldet sie noch niemandem.
- Änderungen anderer Geräte zeigt das Fenster erst nach erneutem Entsperren.
- Ältere Einmalcode-Felder (`TimeOtp-*`, `TOTP Seed`) und Verweise (`{REF:…}`) erscheinen roh.
- Eigener Prozess mit Grenzen für den Kern, große Datenbanken,
  Fuzzing, Sicherheitsprüfung, KeePassium, Paket und Installer.
