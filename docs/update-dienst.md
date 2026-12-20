# Update-Dienst `niwoe-pkgd`

Stand: 20.12.2026 (Phase 5, Teil 1). Der Dienst installiert Updates und
später für den Store Programme. Die Shell bleibt ohne Sonderrechte und
spricht nur über den Systembus mit ihm.

## Aufbau

- Eigener Prozess `/usr/libexec/niwoe-pkgd`, läuft als root, wird vom
  Systembus bei Bedarf gestartet (D-Bus-Aktivierung über
  `dbus-daemon-launch-helper`, kein runit-Dienst). Nach 60 s ohne Aufruf
  und ohne laufenden Auftrag beendet er sich.
- Abhängigkeiten: nur, was der Workspace schon hat (`zbus`, `tokio`,
  `libc`, `tracing`, `tracing-subscriber`).
- Dateien unter `system/pkgd/` (siehe dortiges README): D-Bus-Dienstdatei,
  Bus-Regeln (nur root darf den Namen besitzen) und polkit-Aktionen.
- Ein Absturz des Dienstes ändert an den Fenstern nichts; die Shell zeigt
  dann „Der Paketdienst hat sich unerwartet beendet. Bitte erneut prüfen.“

## Schnittstelle `org.niwoe.Packages1`

Objekt `/org/niwoe/Packages1` auf dem Systembus.

| Methode | Rückgabe | Recht |
|---|---|---|
| `CheckUpdates()` | `(b ok, s code, s detail, a(ssssts) updates)` – Name, installiert, neu, Aktion, Download-Bytes, Wirkung | `refresh` |
| `InstallUpdates(as names)` | sofort; Ergebnis per Signal. Leere Liste = alle | `update` |
| `Install(as names)` | wie oben, mindestens ein Name | `install` |
| `Remove(as names)` | wie oben, mindestens ein Name | `remove` |
| `Cancel()` | `b` – angenommen | Auftraggeber selbst, sonst die Aktion des Auftrags |
| `GetState()` | `(s operation, s phase, b cancellable)` | keins |
| `SnapshotSupport()` | `(b btrfs, s fs)` | keins |

Signale: `Phase(s phase, b cancellable)`, `Progress(d fraction, s item)`,
`Log(s line)`, `Finished(b success, s code, s detail, s snapshot,
s effect, as changed)`. Nach `Finished` folgt immer `Phase("idle")`;
Clients hören bis dahin zu.

Phasen: `refreshing`, `resolving`, `snapshot`, `self-update`,
`downloading`, `unpacking`, `configuring`, `removing`, `reconfiguring`,
`idle`.

Fehlercodes (die Shell übersetzt sie in deutsche Sätze,
`updates/text.rs`): `busy`, `locked`, `not-authorized`, `network`, `signature`, `untrusted-key`, `disk-full`, `low-space`,
`configure-failed`, `not-found`, `unresolved`, `conflict`,
`snapshot-failed`, `cancelled`, `timeout`, `transaction-failed`,
`up-to-date`. Ungültige Namen lehnt der Dienst als D-Bus-Fehler
`InvalidArgs` ab. Die Shell ergänzt `no-service`, `service-lost` und
`no-bus`.

## Rechte (polkit, `system/pkgd/org.niwoe.packages.policy`)

| Aktion | aktive lokale Sitzung | sonst | Begründung |
|---|---|---|---|
| `org.niwoe.packages.refresh` | `yes` | `no` | Liest nur die Paketquellen neu ein und vergleicht. Ändert kein installiertes Paket. Ein Passwort dafür wäre nur lästig. Fern-Sitzungen (ssh) und inaktive Sitzungen dürfen nicht, damit niemand von außen Netzlast und Sperren auslöst. |
| `org.niwoe.packages.update` | `auth_admin_keep` | `auth_admin` | Ändert das System als root. Ein Admin bestätigt mit Passwort; „keep“ erspart beim Nachfassen (z. B. erst xbps, dann der Rest) eine zweite Frage für wenige Minuten. |
| `org.niwoe.packages.install` | `auth_admin_keep` | `auth_admin` | Wie `update`: neue Software als root ins System. |
| `org.niwoe.packages.remove` | `auth_admin_keep` | `auth_admin` | Wie `update`: kann Teile des Systems entfernen. |

Die Prüfung läuft über `CheckAuthorization` mit dem Subjekt
`system-bus-name` (eindeutiger Busname des Aufrufers), nie über eine PID.
Die Abfrage erlaubt Rückfrage beim Benutzer; so erscheint der
NIWOE-polkit-Dialog (`niwoe-polkit-agent`). Die Anzahl der Namen und
„beschäftigt“ werden vor polkit geprüft, damit ein abgelehnter Aufruf
keinen Dialog öffnet.

## Was der Dienst xbps übergibt

- Nur feste Programme: `/usr/bin/xbps-install`, `xbps-remove`,
  `xbps-query`, `xbps-reconfigure`.
- Feste Argumentlisten, Paketnamen immer nach `--`. Keine Shell.
- Paketnamen: ASCII-Buchstaben und -Ziffern sowie `+ - . _`, erstes Zeichen
  Buchstabe oder Ziffer, höchstens 96 Zeichen, kein `..`, nicht auf
  `.xbps` endend; höchstens 256 Namen pro Auftrag, Doppelte entfallen.
  Alles andere ist `InvalidArgs` – es wird nichts gestartet.
- Feste Umgebung: `PATH=/usr/bin:/usr/sbin:/bin:/sbin`, `LANG=C`,
  `LC_ALL=C`, `HOME=/root`; Arbeitsverzeichnis `/`; stdin `/dev/null`.
  Keine Proxy-Variablen des Aufrufers (der Dienst erbt nichts von ihm).
- Eigene Prozessgruppe; Abbruch mit SIGTERM, nach 5 s SIGKILL.
- Zeitgrenzen: Synchronisieren 10 min, Abfragen 5 min, Transaktion 2 h
  **bis zum Entpacken**. Danach wird nie mehr abgebrochen (siehe unten).
- Ausgabe begrenzt: Zeilen auf 1024 Zeichen gekürzt, Steuerzeichen und
  ANSI-Folgen entfernt, höchstens 20 000 Protokollzeilen und 8 MiB pro
  Auftrag.
- Nur die eingerichteten Paketquellen. Der Dienst ändert nie die
  Repo-Konfiguration und importiert keine Schlüssel: Weil stdin
  `/dev/null` ist, lehnt xbps einen neuen Repo-Schlüssel ab
  (`untrusted-key`). Ein neuer Schlüssel wird bewusst von Hand oder vom
  Installer eingetragen.

## Ablauf eines Auftrags

1. Ist die xbps-Sperre (`flock` auf `/var/db/xbps/lock`) belegt, endet der
   Auftrag mit `locked`. xbps würde sonst still warten.
2. Quellen synchronisieren (nicht beim Entfernen). Abbruchpunkt.
3. Trockenlauf (`-n`): Plan, Größen, Fehler wie fehlende Pakete oder
   Konflikte. Nichts zu tun → `up-to-date`.
4. Snapshot (siehe unten). Schlägt er fehl, endet der Auftrag; es wurde
   nichts geändert.
5. Meldet xbps „The 'xbps' package must be updated“, wird zuerst xbps
   allein aktualisiert, danach der Plan neu berechnet.
6. Transaktion. Mit `[*] Unpacking packages` ist der Punkt ohne Rückkehr
   erreicht: `Cancel` wird ab da abgelehnt, die Zeitgrenze gilt nicht mehr
   (ein halb entpacktes System ist schlimmer als ein langsames).
7. Bleiben Pakete unkonfiguriert (Fehler in einem INSTALL-Skript,
   `[configure]`), läuft `xbps-reconfigure -a` (nicht abbrechbar), dann
   wird erneut geprüft. Bleibt etwas unkonfiguriert, lautet das Ergebnis
   `configure-failed` mit den Paketnamen.
8. Wirkung bestimmen: Kernel (`linux`, `linux6.18` usw.), `glibc`, `dbus`,
   `elogind`, `eudev`, `runit` → Neustart; `niri`, `mesa`, `pipewire`,
   `wireplumber`, Portale, `niwoe*` → Abmelden. Bei Neustart schreibt der
   Dienst `/run/niwoe/restart-required` (eine Zeile, z. B. „Neuer Kernel
   installiert“). Die Shell liest die Datei über `restart_required.rs` und
   markiert die Kachel „Neu starten“.

Es läuft immer nur ein Auftrag; ein zweiter bekommt `busy`.

## Snapshot vor dem Update

- Nur wenn `/` auf Btrfs liegt (`statfs`, Magie `0x9123683E`). Sonst
  läuft das Update ohne Snapshot, die Seite sagt vorher und im Protokoll
  ehrlich „Kein Snapshot möglich: / liegt auf ext4, nicht auf Btrfs“.
- Schreibgeschützter Snapshot des Subvolumes von `/` per ioctl
  (`BTRFS_IOC_SNAP_CREATE_V2`, Flag `RDONLY`), kein Aufruf von
  `btrfs-progs`.
- Ort und Name: `/.snapshots/niwoe-JJJJMMTT-HHMMSS-<grund>`, Zeit in UTC,
  Grund `update`, `install` oder `remove`; bei gleicher Sekunde Zusatz
  `-2` … `-9`. `/.snapshots` wird mit 0700 angelegt und muss root gehören
  und darf nicht für Gruppe oder andere beschreibbar sein; geöffnet ohne
  Symlinks zu folgen.
- Behalten werden die letzten **5** NIWOE-Snapshots. Begründung: genug, um
  über mehrere Update-Runden (etwa ein bis zwei Wochen bei täglichem
  Prüfen) zurückzugehen; wenig genug, dass alte Kernel und Bibliotheken
  nicht unbemerkt viele GB belegen. Gelöscht werden nur Snapshots, deren
  Name exakt unserem Muster folgt; fremde Snapshots (snapper, eigene)
  bleiben unberührt.
- Vor dem Snapshot müssen mindestens **1 GiB** frei sein (`low-space`),
  weil ein Snapshot zwar sofort fast nichts kostet, das Update danach aber
  alte und neue Dateien doppelt hält.
- Schlägt der Snapshot fehl, wird nicht aktualisiert. Eine Wahl „ohne
  Snapshot“ gibt es bewusst nicht (Entscheidung 20.12.2026).
- **Offen für `niwoe-os` (Phase 6):** Rückkehr über das Bootmenü. Der Name
  enthält Datum, Uhrzeit und Grund, der Ort ist fest; ein Bootmenü-Eintrag
  kann daraus später erzeugt werden.

## Bedrohungsmodell (kurz)

| Wer / was | Was er kann | Was ihn begrenzt |
|---|---|---|
| Benutzer in der aktiven lokalen Sitzung | Updates suchen ohne Passwort; Updates, Installieren, Entfernen nur mit Admin-Passwort | polkit pro Aufruf, Subjekt = Busname |
| Böswilliger lokaler Benutzer ohne Admin-Passwort | Suchen (Netzlast, kurz die xbps-Sperre), `GetState`, `SnapshotSupport` | ein Auftrag zur Zeit; Zeitgrenzen; keine Änderung am System ohne Passwort; ssh und inaktive Sitzungen dürfen nicht einmal suchen |
| Manipulierte Paketnamen (`-y`, `--rootdir=…`, `a;b`, `../x`, Pfade, Dateinamen `*.xbps`) | nichts | strenge Namensprüfung vor polkit, Namen nach `--`, keine Shell, feste Programme und Umgebung |
| Fremder Prozess, der den Busnamen übernehmen will | nichts | Bus-Regel: nur root besitzt `org.niwoe.Packages1` |
| Abbruch mitten im Update (Cancel, Absturz der Shell, Abmelden) | vor dem Entpacken: sauberer Abbruch, nichts geändert; danach läuft die Transaktion zu Ende | Punkt ohne Rückkehr, Dienst unabhängig von der Shell |
| Absturz oder Stromausfall des Dienstes während der Transaktion | halb konfigurierte Pakete | beim nächsten Auftrag `xbps-reconfigure -a` und Meldung `configure-failed`; Snapshot (Btrfs) als Rückweg |
| Volle Platte | Update bricht ab | Prüfung 1 GiB vor dem Snapshot; xbps prüft den Platz selbst (`disk-full`) |
| Manipulierte Pakete oder Spiegel | nichts | xbps prüft die RSA-Signatur (`signature`); neue Schlüssel werden nie automatisch angenommen |
| Riesige oder bösartige Ausgabe von xbps | nichts | Zeilen gekürzt, Steuerzeichen entfernt, Grenzen für Zeilen und Bytes |
| Symlink-Angriffe auf Marker oder Snapshot-Ort | nichts | `/run/niwoe` und `/.snapshots` müssen root gehören, nicht fremd beschreibbar; `O_NOFOLLOW`, neue Datei, dann `rename` |

## Nachweise

- Unit-Tests (`cargo test -p niwoe-pkgd`, 44): Namensprüfung, Parser mit
  aufgezeichneten xbps-Ausgaben (`crates/niwoe-pkgd/tests/fixtures/`, in
  der VM aufgenommen; drei aus den xbps-Quellen nachgebaut und als
  `*-constructed.txt` gekennzeichnet), Zustandsmaschine mit falschen
  xbps-Programmen (Abbruch vor und nach dem Punkt ohne Rückkehr,
  Selbst-Update, Konfigurationsfehler, Sperre, Snapshot-Fehler),
  Snapshot-Namen und Aufräumen, Runner (Umgebung, Zeitgrenze, Gruppen-
  Kill, Kürzen), Marker.
- Btrfs-Snapshots echt (ioctl, schreibgeschützt, Aufräumen auf 5,
  Zusatz `-2`, fremder Snapshot bleibt): **nur auf einem Loop-Image** in
  der VM (`real_btrfs_snapshots_on_a_scratch_file_system`, mit
  `NIWOE_PKGD_BTRFS_TEST`), weil `/` der VM ext4 ist. Ein Update mit
  Snapshot auf einem echten Btrfs-`/` ist nicht geprüft.
- In der VM über den Systembus (siehe `STAND.md`): Aktivierung, Suchen,
  Installieren und Entfernen von `sl`, echtes Update nur von `cairo`,
  Abbruch vor dem Entpacken, belegte Sperre, `busy`, Ablehnung über ssh,
  Ende nach 60 s Leerlauf.
