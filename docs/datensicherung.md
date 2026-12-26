# Datensicherung

Seite „Datensicherung“ in den Einstellungen (Gruppe System). Jedes Konto
richtet seine eigene Sicherung ein, ohne root. Vorher passiert nichts.

## Aufbau

- `crates/niwoe-backup`: Einstellungen, Zeitplan, Orte, Aufrufe von restic.
  Ohne Fenster; die Tests laufen gegen das echte restic (in der CI Pflicht).
- `crates/niwoe-shell/src/backup.rs`, `backup/`: Zustand der Seite, Knöpfe,
  Arbeiter, Ordnerdialog über das Portal.
- `settings_view/content/backup.rs`, `backup_home.rs`, `backup_which.rs`: die Seite.

## Dateien des Benutzers

- `~/.config/niwoe/backup.toml`: Ziel, Häufigkeit, Ausnahmen, Aufbewahrung.
- `~/.config/niwoe/backup-key` (0600): der Schlüssel. Wechselt er, bleibt der
  alte als `backup-key-ZEIT` liegen: ohne ihn wäre die alte Sicherung verloren.
- `~/.local/state/niwoe/backup.toml`: was die letzten Läufe taten.
- Ziel: `NIWOE-Sicherung/KONTO-RECHNER/` am gewählten Ort.

## Regeln

- Gesichert wird der persönliche Ordner mit den Einstellungen der Programme,
  ohne Zwischenspeicher, Papierkorb, Container, andere Dateisysteme und Ordner
  mit `CACHEDIR.TAG`. Das System selbst: `docs/update-dienst.md` (Snapshots).
- Liegen am gewählten Ort schon Sicherungen, oder gibt es schon eine an einem
  anderen Ort, wird gefragt. Eine neue neben „mara-pc“ heißt „mara-pc 2“.
- Ein fehlendes Ziel wird nie neu angelegt; `init` läuft nur beim Einrichten.
- Der Schlüssel steht nie in einer Befehlszeile. Kopiert wird er als Geheimnis
  gekennzeichnet, der Verlauf der Zwischenablage behält ihn nicht.
- Aufgeräumt wird höchstens einmal am Tag und nur, was die Marke `niwoe`
  trägt: Stände aus einer übernommenen Sicherung bleiben. restic behält den
  ältesten Stand, bis die eingestellten Zahlen erreicht sind.
- Fällig: täglich heißt einmal je Kalendertag, frühestens zwei Minuten nach
  der Anmeldung. Nach einem Fehler wieder nach 15 Minuten, nach „Stopp“ nach
  drei Stunden; sofort, wenn das Laufwerk wiederkommt. Nach drei Tagen ohne
  Sicherung (wöchentlich: zehn) eine Meldung am Tag.
- Zurückgeholt wird immer in einen neuen Ordner. „Durchsuchen“ zeigt die
  Stände schreibgeschützt über FUSE.
- Netzlaufwerke öffnet der Dateimanager; das Passwort liegt im
  Schlüsselbund. Ist die Freigabe zu, öffnet `gio mount` sie wieder.

## Grenzen

- Läuft nur, solange man angemeldet ist.
- Offene Datenbanken (Browser, Mail) werden gesichert, wie sie gerade auf der
  Platte stehen.
- Ob der Platz reicht, sagt die Seite vorher nicht; sie zeigt, was frei ist.
- Verschlüsselte USB-Platten öffnet man vorher im Dateimanager.
