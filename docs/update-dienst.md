# Update-Dienst `niwoe-pkgd`

Stand: 30.12.2026, für Arch (pacman). Der Dienst installiert Updates und
für den Store Programme. Die Shell bleibt ohne Sonderrechte und spricht nur
über den Systembus mit ihm.

## Aufbau

- Eigener Prozess `/usr/libexec/niwoe-pkgd` (Paket `niwoe-pkgd`), läuft als
  root. Der Systembus startet ihn bei Bedarf über die Unit
  `niwoe-pkgd.service` (`SystemdService=` in der D-Bus-Dienstdatei); sie ist
  nicht eingeschaltet und braucht es nicht zu sein. Nach 60 s ohne Aufruf
  und ohne laufenden Auftrag gibt er zuerst seinen Busnamen ab, beantwortet
  noch, was ihn schon erreicht hat, und beendet sich nach weiteren 2 s
  Ruhe. Neue Aufrufe startet der Bus dann in einer neuen Instanz.
- Abhängigkeiten: nur, was der Workspace schon hat (`zbus`, `tokio`,
  `libc`, `tracing`, `tracing-subscriber`).
- Dateien unter `system/pkgd/` (siehe dortiges README): D-Bus-Dienstdatei,
  Bus-Regeln (nur root darf den Namen besitzen) und polkit-Aktionen. Die
  Unit liegt in `system/systemd/`.
- Eigene Paketlisten unter `/var/lib/niwoe-pkgd/` (siehe „Nur ganze
  Updates“).
- Ausgabe von pacman: in zwei Dateien unter `/var/log/niwoe-pkgd/`
  (Verzeichnis 0700 root, Dateien 0600, je Programmlauf neu), nicht in
  Pipes. Der Dienst liest sie, sobald inotify eine Änderung meldet (kein
  Polling). So läuft pacman weiter, wenn der Dienst stirbt; die Unit
  beendet mit `KillMode=process` nur den Dienst selbst. Die Dateien des letzten Laufs bleiben zur Fehlersuche liegen.
- Ein Absturz des Dienstes ändert an den Fenstern nichts; die Shell zeigt
  dann „Der Paketdienst hat sich unerwartet beendet. Bitte erneut prüfen.“

## Schnittstelle `org.niwoe.Packages1`

Objekt `/org/niwoe/Packages1` auf dem Systembus.

| Methode | Rückgabe | Recht |
|---|---|---|
| `CheckUpdates()` | `(b ok, s code, s detail, a(ssssts) updates)` – Name, installiert, neu, Aktion, Download-Bytes, Wirkung | `refresh` |
| `InstallUpdates(as names)` | sofort; Ergebnis per Signal. Die Liste muss leer sein, es gibt nur ganze Updates (sonst `InvalidArgs`) | `update` |
| `Install(as names)` | wie oben, mindestens ein Name | `install` |
| `Remove(as names)` | wie oben, mindestens ein Name | `remove` |
| `Cancel()` | `b` – angenommen | Auftraggeber selbst ohne Frage; sonst `cancel`, beim Suchen `refresh` |
| `GetState()` | `(s operation, s phase, b cancellable)` | keins |
| `SnapshotSupport()` | `(b btrfs, s fs)` | keins |
| `Snapshots()` | `(a(sx) Name und Zeit, neueste zuerst; b wartet auf Neustart)` | keins |
| `Rollback(s name)` | sofort; Ergebnis per Signal, Wirkung `restart` | `rollback` |

Die Aktion eines Updates ist `update`, oder `install` für ein Paket, das neu
dazukommt.

Signale: `Phase(s phase, b cancellable)`, `Progress(d fraction, s item)`,
`Log(s line)`, `Finished(b success, s code, s detail, s snapshot,
s effect, as changed)`. Nach `Finished` folgt immer `Phase("idle")`;
Clients hören bis dahin zu. Die Signale gehen als Rundsendung an alle;
die Shell nimmt sie nur vom eindeutigen Busnamen an, der
`org.niwoe.Packages1` gerade besitzt (siehe Bedrohungsmodell).

Phasen: `refreshing`, `resolving`, `snapshot`, `self-update`,
`downloading`, `unpacking`, `configuring`, `removing`, `restoring`, `idle`.
`self-update` heißt: Zuerst kommen neue Schlüssel der Paketquellen.
`configuring` sind pacmans Hooks nach der Transaktion. Abbrechbar (`cancellable = true`) sind nur `refreshing`,
`resolving`, `snapshot`, `self-update` (bis zu seiner Transaktion) und das
vorgezogene `downloading`. Sobald die Transaktion beginnt, meldet der
Dienst `unpacking` bzw. `removing` mit `false`, und alles danach bleibt
`false`.

Fehlercodes (die Shell übersetzt sie in deutsche Sätze,
`updates/text.rs`): `busy`, `locked`, `not-authorized`, `network`,
`signature`, `untrusted-key`, `disk-full`, `low-space`, `boot-full`,
`kernel-not-ready`, `update-first`, `configure-failed`, `not-found`,
`unresolved`, `conflict`, `protected`, `snapshot-failed`, `cancelled`,
`timeout`, `transaction-failed`, `restart-first`, `no-snapshot`,
`rollback-failed`, `internal`, `up-to-date`. Ungültige Namen lehnt der Dienst
als D-Bus-Fehler `InvalidArgs` ab. Die Shell ergänzt `no-service`,
`service-lost` und `no-bus`.

## Rechte (polkit, `system/pkgd/org.niwoe.packages.policy`)

| Aktion | aktive lokale Sitzung | sonst | Begründung |
|---|---|---|---|
| `org.niwoe.packages.refresh` | `yes` | `no` | Liest nur die Paketquellen neu ein und vergleicht. Ändert kein installiertes Paket. Ein Passwort dafür wäre nur lästig. Fern-Sitzungen (ssh) und inaktive Sitzungen dürfen nicht, damit niemand von außen Netzlast und Sperren auslöst. |
| `org.niwoe.packages.update` | `auth_admin_keep` | `auth_admin` | Ändert das System als root. Ein Admin bestätigt mit Passwort; „keep“ (vom Nutzer so bestätigt) erspart beim Nachfassen innerhalb weniger Minuten eine zweite Frage. |
| `org.niwoe.packages.install` | `auth_admin_keep` | `auth_admin` | Wie `update`: neue Software als root ins System. |
| `org.niwoe.packages.remove` | `auth_admin` | `auth_admin` | Kann Teile des Systems entfernen; fragt deshalb jedes Mal, mit den Namen. |
| `org.niwoe.packages.cancel` | `auth_admin` | `auth_admin` | Bricht ab, was ein anderes Programm begonnen hat. Eigene Aktion, damit das Passwort dafür nichts anderes öffnet. |
| `org.niwoe.packages.rollback` | `auth_admin` | `auth_admin` | Setzt das ganze System zurück; fragt jedes Mal, mit dem Zeitpunkt. |

Die Prüfung läuft über `CheckAuthorization` mit dem Subjekt
`system-bus-name` (eindeutiger Busname des Aufrufers), nie über eine PID.
Die Abfrage erlaubt Rückfrage beim Benutzer; so erscheint der
NIWOE-polkit-Dialog (`niwoe-polkit-agent`). Die Anzahl und Form der Namen
und „beschäftigt“ werden vor polkit geprüft, damit ein abgelehnter Aufruf
keinen Dialog öffnet. Nach der Antwort von polkit wird „beschäftigt“
erneut geprüft (der Dialog kann lange offen gewesen sein); dann kommt
`busy` erst nach dem Dialog.

Der Dienst gibt polkit die Namen als Details mit: `packages` (die
gewünschten Namen, auf 200 Zeichen gekürzt, Rest als „… (+N)“) und `count`.
Die Meldungen von `install` und `remove` zeigen sie (`$(packages)`, polkit
setzt sie ein, bevor der Dialog die Meldung bekommt). Bei `remove` sind es
die gewünschten Namen; was `-Rs` mitnimmt, steht erst mit dem
Plan fest und wird gegen die Schutzliste geprüft (siehe „Ablauf“).
Bei `update` bleibt die Meldung allgemein („alle“ hat keine Namen).

**Reichweite von „keep“:** polkit merkt sich eine Bestätigung für einige
Minuten für dieselbe Aktion und denselben aufrufenden Prozess, unabhängig
von den Details. Ein bestätigtes Update erlaubt also für diese Zeit weitere
Updates derselben Shell ohne Frage, ein bestätigtes Installieren weitere
Installationen beliebiger Pakete aus den eingerichteten Quellen durch
denselben Prozess. Entfernen ist deshalb ohne „keep“.

## Nur ganze Updates

Arch kennt nur ganze Updates: Ein Paket aus einer neueren Paketliste braucht
vielleicht Bibliotheken, die das System noch nicht hat. Daraus folgt:

- **Suchen ändert nichts am System.** Der Dienst holt die Listen in eine
  eigene Kopie (`/var/lib/niwoe-pkgd`, `pacman -Sy --dbpath …`), die sich die
  Liste der installierten Pakete mit dem System teilt. Plan und Download
  eines Updates arbeiten mit dieser Kopie. Erst unmittelbar vor der
  Transaktion ersetzt sie die Listen des Systems unter
  `/var/lib/pacman/sync`.
- **Einzelne Updates gibt es nicht**, `InstallUpdates` nimmt keine Namen.
- **Installieren benutzt die Listen des Systems**, holt also keine neuen.
  Zwei Fälle enden mit `update-first`: Ein Update blieb auf halbem Weg stehen
  (`pacman -Qu` nennt offene Pakete; mit `IgnorePkg` zurückgehaltene zählen
  nicht), oder der Server hat die Fassung aus der Liste nicht mehr.
- **Neue Schlüssel zuerst:** Bringt ein Update `archlinux-keyring` oder
  `niwoe-keyring` mit, kommen diese vor dem Rest, denn mit alten Schlüsseln
  würden neue Pakete abgelehnt.

Die Pakete kommen direkt von Arch (core, extra) und aus dem eigenen Repo;
ein eigener, verzögerter Stand dazwischen würde Sicherheitsupdates aufhalten.
Gegen ein misslungenes Update hilft der Snapshot.

## Was der Dienst pacman übergibt

- Nur feste Programme: `/usr/bin/pacman` und `/usr/bin/niwoe-rollback`.
- Feste Argumentlisten, Paketnamen immer nach `--`. Keine Shell.
- Paketnamen: ASCII-Buchstaben und -Ziffern sowie `@ + - . _`, erstes Zeichen
  Buchstabe oder Ziffer, höchstens 96 Zeichen, kein `..`, nicht auf
  `.pkg.tar.zst` endend; also keine Fassungen (`foo>=1`), Quellen
  (`core/foo`) oder Pfade. Höchstens 256 Namen pro Auftrag, Doppelte
  entfallen. Alles andere ist `InvalidArgs` – es wird nichts gestartet.
- Feste Umgebung: `PATH=/usr/bin:/usr/sbin:/bin:/sbin`, `LANG=C`,
  `LC_ALL=C`, `HOME=/root`; Arbeitsverzeichnis `/`; stdin `/dev/null`. Keine
  Proxy-Variablen des Aufrufers (der Dienst erbt nichts von ihm).
- Eigene Prozessgruppe; Abbruch mit SIGTERM, nach 5 s SIGKILL – nur bei
  Schritten, die nichts ändern.
- Zeitgrenzen: Listen holen 10 min, Abfragen 5 min, Laden 2 h. Die
  Transaktion hat keine Zeitgrenze und lässt sich nicht abbrechen.
- Ausgabe: Zeilen auf 1024 Zeichen gekürzt, Steuerzeichen und ANSI-Folgen
  entfernt, höchstens 20 000 Protokollzeilen pro Auftrag. Für das Auswerten
  (Plan, Paketliste) werden je Programmlauf höchstens 8 MiB der
  Standardausgabe behalten. Die Dateien unter `/var/log/niwoe-pkgd/` selbst
  sind nicht begrenzt (ein Limit würde pacman mitten im Lauf beenden).
- Nur die eingerichteten Paketquellen. Der Dienst ändert nie
  `/etc/pacman.conf` und bestätigt keine Schlüssel: Alle Läufe haben
  `--noconfirm` und stdin `/dev/null`, ein unbekannter Schlüssel endet mit
  `untrusted-key`. Schlüssel kommen vom Installer und aus den Paketen
  `archlinux-keyring` und `niwoe-keyring`.

### Warum erst laden, dann eine Transaktion ohne Abbruch

pacman schreibt seine Standardausgabe in eine Datei; glibc puffert sie dann
in Blöcken. Am Text lässt sich also nicht rechtzeitig erkennen, ob pacman
schon entpackt. Darum:

1. Die Pakete werden vorher in pacmans Cache geladen
   (`/var/cache/pacman/pkg`; `-Suw` mit der eigenen Kopie der Listen, bei
   Installationen `-Sw`). pacman prüft dabei jede Signatur. Dieser Schritt
   ist abbrechbar und hat 2 h Zeitgrenze.
2. Die Transaktion (`-Su`, `-S --needed`, `-Rs`) läuft dann vom ersten
   Augenblick an ohne Abbruch und ohne Zeitgrenze. Sie findet die Dateien im
   Cache und braucht in der Regel kein Netz. Entfernen hat keinen Ladeschritt
   und ist nie abbrechbar.

## Ablauf eines Auftrags

1. Wartet das System nach einer Rückkehr zu einem Snapshot auf den Neustart,
   endet der Auftrag mit `restart-first`.
2. Hält ein anderes pacman die Paketdatenbank (`/var/lib/pacman/db.lck`),
   endet er mit `locked`. Eine Sperre, die ein Ausschalten mitten im Lauf
   hinterließ (älter als dieser Start, kein pacman läuft), entfernt der
   Dienst.
3. Update: Listen in die eigene Kopie holen. Installieren: prüfen, ob ein
   Update offen ist (`update-first`). Abbruchpunkt.
4. Plan (`pacman -Sup`, `-Sp`, `-Rsp` mit `--print-format`): Namen, Fassungen,
   Größen. Nichts zu tun → `up-to-date`. Beim Installieren muss jeder
   gewünschte Name selbst im Plan stehen oder schon installiert sein, sonst
   `not-found`; pacman nähme sonst auch eine Gruppe oder ein Paket, das den
   Namen nur mitbringt.
5. Schutzliste (nur beim Entfernen): Steht ein geschütztes Paket im Plan,
   endet der Auftrag mit `protected` und den Namen. Geprüft wird der Plan,
   nicht die Eingabe, so ist auch erfasst, was `-s` mitnähme. Geschützt
   (`names.rs`, `PROTECTED`): `base`, `filesystem`, `glibc`, `systemd`,
   `systemd-libs`, `dbus`, `dbus-broker`, `pacman`, `pacman-mirrorlist`,
   `archlinux-keyring`, `grub`, `dracut`, `mkinitcpio`, `btrfs-progs`,
   `cryptsetup`, `linux-firmware`, `networkmanager`, `sudo`, `polkit`,
   `greetd`, `niri`, alle Kernel (`linux`, `linux-lts` …) und alle
   `niwoe-*`. Ohne sie startet das System nicht, kann sich nicht mehr selbst
   aktualisieren, ist nicht erreichbar oder hat keine Rechteprüfung und
   keinen Desktop. Was andere Pakete noch brauchen, entfernt schon pacman
   nicht (`unresolved`). Beim Installieren wird nichts entfernt: pacman fragt,
   bevor es ein Paket ersetzt, und ohne Antwort lässt es das.
6. Platz prüfen: 1 GiB auf `/` (`low-space`, nur wenn ein Snapshot möglich
   ist). Ist `/boot` ein eigenes Dateisystem, dort 300 MiB je neuem Kernel
   (`boot-full`); pacman sieht nur auf seine eigenen Dateien und meldet auch
   ohne Initramfs Erfolg.
7. Laden in den Cache (abbrechbar, siehe oben), dann der Snapshot (siehe
   unten). Schlägt er fehl, endet der Auftrag; es wurde nichts geändert. Ab
   hier nennt das Ergebnis den Snapshot und die geänderten Pakete, auch bei
   einem Fehler.
8. Bringt das Update neue Schlüssel, gilt Schritt 7 zuerst nur ihnen; danach
   wird der Plan neu berechnet und der Rest geladen.
9. Transaktion (nicht abbrechbar). Scheitert dabei nur das Skript eines
   Pakets oder ein Hook, macht pacman weiter, der Dienst auch; im Protokoll
   steht „Nicht alles eingerichtet“.
10. Jeder neue Kernel muss mit seiner Fassung und einem Initramfs in `/boot`
    liegen, sonst `kernel-not-ready`. Welche Fassung das ist, steht in
    pacmans Dateiliste des Pakets. Dorthin legt sie der Hook `niwoe-kernel`
    ([login-und-boot.md](login-und-boot.md), „Kernel in /boot“).
11. Wirkung bestimmen: Kernel, `glibc`, `systemd`, `systemd-libs`, `dbus`,
    `dbus-broker`, `nvidia-utils` → Neustart; `niri`, `mesa`, `pipewire`,
    `wireplumber`, `xwayland-satellite`, Portale und die Teile von `niwoe*`,
    die in der Sitzung laufen → Abmelden. Bei Neustart schreibt der Dienst
    `/run/niwoe/restart-required` (eine Zeile, z. B. „Neuer Kernel
    installiert“). Die Shell liest die Datei über `restart_required.rs` und
    markiert die Kachel „Neu starten“.
12. Alte Snapshots entfernen, nach einem Update auch alte beiseitegelegte
    Systeme, und das Startmenü erneuern.

Es läuft immer nur ein Auftrag; ein zweiter bekommt `busy`. Ein `Cancel`
gilt nur dem Auftrag, nach dem er gefragt hat (der Dienst vergleicht nach
der polkit-Antwort die Auftragsnummer). Eine Panik im Auftrag endet mit
`internal` und gibt den Platz frei.

## Snapshot vor dem Update

- Nur wenn `/` auf Btrfs liegt (`statfs`, Magie `0x9123683E`). Sonst
  läuft das Update ohne Snapshot, die Seite sagt vorher und im Protokoll
  ehrlich „Kein Snapshot möglich: / liegt auf ext4, nicht auf Btrfs“.
- Schreibgeschützter Snapshot des Subvolumes von `/` per ioctl
  (`BTRFS_IOC_SNAP_CREATE_V2`, Flag `RDONLY`), kein Aufruf von
  `btrfs-progs`.
- Ort und Name: `/.snapshots/niwoe-JJJJMMTT-HHMMSS-<grund>`, Zeit in UTC,
  Grund `update`, `install` oder `remove`; bei gleicher Sekunde Zusatz
  `-2` … `-9`. `/.snapshots` wird mit 0700 angelegt, muss root gehören und
  darf nicht für Gruppe oder andere beschreibbar sein (sonst Abbruch);
  Lese- und Suchrechte für andere nimmt der Dienst auf dem geöffneten
  Verzeichnis weg (`fchmod` 0700). Grund: alte Programme im Snapshot
  behalten ihr setuid-Bit; wer sie erreicht, könnte eine Fassung starten,
  deren Lücke das Update gerade geschlossen hat. Geöffnet ohne Symlinks zu
  folgen.
- Der Installer hängt das Subvolume `@snapshots` mit `nosuid,nodev` ein
  (zweite Sicherung gegen dasselbe).
- Behalten werden die letzten **5** NIWOE-Snapshots. Begründung: genug, um
  über mehrere Update-Runden (etwa ein bis zwei Wochen bei täglichem
  Prüfen) zurückzugehen; wenig genug, dass alte Kernel und Bibliotheken
  nicht unbemerkt viele GB belegen. Gelöscht werden nur Snapshots, deren
  Name exakt unserem Muster folgt; fremde Snapshots (snapper, eigene)
  bleiben unberührt. Der eben angelegte wird nie gelöscht. Die Reihenfolge
  kommt aus der Zeit im Namen; sieht ein vorhandener Snapshot jünger aus
  als der eben angelegte (Uhr falsch, jetzt oder damals), wird nichts
  gelöscht und das Protokoll sagt es.
- Aufgeräumt wird erst **nach** einer erfolgreichen Änderung. Nach einem
  Fehler bleiben bis zu 10, denn der neueste kann schon den kaputten Stand
  zeigen. Begann keine Transaktion, verschwindet der neue Snapshot wieder.
  Die 3 neuesten Update-Snapshots bleiben immer; Installationen
  aus dem Store verdrängen sie nicht.
- Vor dem Snapshot müssen mindestens **1 GiB** frei sein (`low-space`),
  weil ein Snapshot zwar sofort fast nichts kostet, das Update danach aber
  alte und neue Dateien doppelt hält.
- Schlägt der Snapshot fehl, wird nicht aktualisiert. Eine Wahl „ohne
  Snapshot“ gibt es bewusst nicht (Entscheidung 20.12.2026).

## Zurück zu einem Snapshot

Drei Wege, ein Skript (`system/pkgd/niwoe-rollback`, Paket `niwoe-pkgd`):

- **Oberfläche:** Einstellungen → System → Wiederherstellung. Fragt nach,
  verlangt das Administrator-Passwort, danach „Neu starten“. Bis zum
  Neustart lehnt der Dienst jede Änderung ab (`restart-first`): Sie ginge
  verloren, weil noch das beiseitegelegte System läuft.
- **Startmenü:** „Einen Snapshot wiederherstellen“. Kommt nach einem
  gescheiterten Start von selbst, sonst mit Esc beim Einschalten. Ohne
  Passwort, außer dem der Verschlüsselung (wer am Startmenü sitzt, kann auch
  sonst alles ändern).
  Das Menü nennt nur Snapshots, deren GRUB gesperrt ist
  (`/etc/grub.d/01_niwoe_lock`). Ein älteres brächte root ohne Passwort
  zurück; zu ihm geht es nur aus dem laufenden System.
- **Terminal:**

```sh
sudo niwoe-rollback                  # Snapshots mit Zeit und Anlass
sudo niwoe-rollback NAME             # zurück, danach neu starten
sudo niwoe-rollback --aufraeumen     # beiseitegelegte Systeme löschen
```

**Hilft auch das Startmenü nicht:** vom NIWOE-Stick starten und im Terminal:

```sh
lsblk -f                             # Systempartition suchen (btrfs)
sudo cryptsetup open /dev/sdX3 niwoe # nur verschlüsselt (crypto_LUKS)
sudo niwoe-rollback --geraet /dev/sdX2            # Liste
sudo niwoe-rollback --geraet /dev/sdX2 NAME       # zurück
```

Verschlüsselt ist das Gerät danach `/dev/mapper/niwoe`.

- `/home`, `/var/log` und `/var/cache` sind eigene Subvolumes und bleiben.
  Programme, `/etc` und Passwörter sind danach wie damals.
- Der Snapshot bleibt unverändert; das bisherige System heißt
  `@vorher-DATUM` und belegt Platz. Ist es älter als 14 Tage, löscht es das
  nächste erfolgreiche Update.
- **So arbeitet der Eintrag im Startmenü:** `niwoe-rollback --startmenue`
  schreibt `/boot/grub/niwoe-snapshots.cfg` (eingebunden von
  `/etc/grub.d/42_niwoe_snapshots`) und eine kleine zweite Initramfs
  `/boot/niwoe-rollback.img` mit Skript und dracut-Hook. Der Eintrag startet
  den Kernel des Snapshots mit `niwoe.rollback=NAME`: aus `/boot`, aus
  `/boot/niwoe-alt` oder aus dem Snapshot selbst, sonst den ersten im Menü.
  Der Hook führt das Skript mit den Programmen des Snapshots aus, bevor das
  System eingehängt ist, und startet neu. Die normale Initramfs bleibt
  unverändert. Misslingt es, steht der Grund 20 s auf dem Schirm, dann
  startet das bisherige System. Erneuert wird das Menü nach jeder Änderung
  über den Dienst und durch den pacman-Hook `95-niwoe-snapshots`, wenn Kernel
  kommen oder gehen. `pacman` im Terminal legt keinen Snapshot an.
- **Eigenes `/boot` (verschlüsselt):** liegt nicht im Snapshot. Der Kernel
  eines Snapshots wartet deshalb in `/boot/niwoe-alt/FASSUNG`, solange ein
  Snapshot seine Module hat, und kommt bei der Rückkehr wieder nach `/boot`.
  Neuere Kernel, deren Module dem Snapshot fehlen, legt der Befehl nach
  `@vorher-DATUM/boot` und schreibt das Startmenü neu: Sie würden starten,
  aber keine Treiber finden. Passt kein Kernel, lehnt er vorher ab.
- Vom Live-System aus läuft kein Programm des kaputten Systems.
- Geprüft am 30.12.2026 in VMs (GRUB, UEFI): Kernel-Update über den
  Paketdienst und Rückkehr über das Startmenü, unverschlüsselt und
  verschlüsselt. Nicht auf echter Hardware.

## Bedrohungsmodell

| Wer / was | Was er kann | Was ihn begrenzt |
|---|---|---|
| Benutzer in der aktiven lokalen Sitzung | Updates suchen ohne Passwort; Updates, Installieren, Entfernen nur mit Admin-Passwort | polkit pro Aufruf, Subjekt = Busname; Entfernen fragt jedes Mal |
| Derselbe Prozess kurz nach einer Bestätigung | weitere Updates bzw. Installationen beliebiger Pakete ohne erneute Frage (`auth_admin_keep`, einige Minuten, je Prozess; siehe „Rechte“) | nur aus den eingerichteten, signierten Quellen; Schutzliste; nicht für Entfernen |
| Benutzer der aktiven Sitzung ohne Admin-Passwort | kann durch wiederholtes Suchen den einzigen Auftragsplatz belegen, so dass ein Update `busy` bekommt | Suchen ist zeitlich begrenzt (10 + 5 min); keine Änderung am System. Nicht weiter begrenzt (offen) |
| Böswilliger lokaler Benutzer ohne Admin-Passwort | `GetState`, `SnapshotSupport` aufrufen und die Rundsende-Signale mitlesen (Phase, Fortschritt, Protokollzeilen, Ergebnis mit Paketnamen und Snapshot-Name) | keine Änderung am System; ssh und inaktive Sitzungen dürfen nicht einmal suchen. Die Signale sind bewusst nicht geheim: Paketnamen und Versionen eines Systems gelten nicht als vertraulich |
| Lokaler Benutzer, der der Shell gefälschte Signale schickt (`Finished(true,…)`, `Phase("idle")`, riesige `Log`) | nichts | die Shell nimmt Signale nur vom eindeutigen Busnamen des Dienstes; Texte gekürzt (1024 bzw. 128 Zeichen, ohne Steuerzeichen), höchstens 4096 Namen, 200 Protokollzeilen |
| Zurückkehren über `Rollback` | nur auf einen vorhandenen, eigenen Snapshot, mit Admin-Passwort | eigene polkit-Aktion, fragt jedes Mal; der Name muss in der Liste stehen, bevor ihn das Skript bekommt |
| Manipulierte Paketnamen (`-y`, `--rootdir=…`, `a;b`, `../x`, Pfade, Dateinamen `*.pkg.tar.zst`, `core/foo`, `foo>=1`) | nichts | strenge Namensprüfung vor polkit, Namen nach `--`, keine Shell, feste Programme und Umgebung |
| Store, der Teile des Grundsystems entfernen oder ersetzen will (auch über `-Rs`, Gruppen oder Namen, die ein anderes Paket mitbringt) | nichts | Schutzliste gegen den Plan, vor dem Snapshot; Installieren nur genau der genannten Pakete, ohne etwas zu ersetzen |
| Fremder Prozess, der den Busnamen übernehmen will | nichts | Bus-Regel: nur root besitzt `org.niwoe.Packages1` |
| Abbruch mitten im Update (Cancel, Absturz der Shell, Abmelden) | beim Holen der Listen, Planen, Laden und Snapshot: sauberer Abbruch, nichts geändert; ab der Transaktion wird nicht mehr abgebrochen | Transaktion ohne Abbruch und Zeitgrenze von Beginn an; Dienst unabhängig von der Shell |
| Absturz oder Ende des Dienstes während der Transaktion | pacman läuft zu Ende | Ausgabe in Dateien (kein SIGPIPE), `KillMode=process` in der Unit |
| Stromausfall während der Transaktion | halb eingespieltes Update | die übrig gebliebene Sperre räumt der Dienst weg; Installieren endet mit `update-first`, bis der Rest des Updates da ist; sonst Snapshot (Btrfs) als Rückweg |
| Volle Platte | Update bricht ab | Prüfung 1 GiB vor dem Snapshot; pacman prüft den Platz selbst (`disk-full`). Ist die Platte ganz voll, fehlt auch die Ausgabe in `/var/log/niwoe-pkgd` |
| Manipulierte Pakete oder Spiegel | nichts installieren | pacman prüft die GPG-Signatur jedes Pakets, beim eigenen Repo auch die der Liste (`signature`); fremde Schlüssel werden nie angenommen |
| Spiegel, der alte Paketlisten ausliefert (Einfrieren) | Updates bleiben aus, ohne Fehlermeldung | nicht begrenzt: pacman kennt kein Ablaufdatum der Listen |
| Riesige oder bösartige Ausgabe von pacman | nichts | Zeilen gekürzt, Steuerzeichen entfernt, Grenzen für Zeilen; Signal-Warteschlange begrenzt (1024, Fortschritt wird bei voller Schlange verworfen) |
| Symlink-Angriffe auf Marker, Snapshot-Ort, Ausgabe-Verzeichnis, eigene Paketlisten | nichts | `/run/niwoe`, `/.snapshots`, `/var/log/niwoe-pkgd`, `/var/lib/niwoe-pkgd` müssen root gehören und dürfen nicht fremd beschreibbar sein; Links werden nicht verfolgt |

### Härtung des Dienstes (offen)

Der Dienst behält alle Rechte von root. Capabilities abzulegen wurde
geprüft und verworfen, solange es nicht in der VM getestet ist: pacman und
die Skripte der Pakete brauchen u. a. `CAP_CHOWN`, `CAP_DAC_OVERRIDE`,
`CAP_FOWNER`, `CAP_FSETID`, `CAP_SETFCAP` (Datei-Capabilities wie bei
`iputils`), `CAP_MKNOD`, Kernel-Pakete rufen dracut und GRUB auf, der
Snapshot braucht `CAP_SYS_ADMIN`. `no_new_privs` brächte einem Prozess,
der schon root ist, kaum etwas. Kandidaten für später: `CAP_SYS_MODULE`,
`CAP_SYS_BOOT`, `CAP_NET_ADMIN`, `CAP_SYS_PTRACE` aus der Bounding-Menge
entfernen – erst nach einem vollen Update samt Kernel in der VM.

## Nachweise

- Unit-Tests (`cargo test -p niwoe-pkgd`): Namensprüfung und Schutzliste,
  Parser mit aufgezeichneten Ausgaben von pacman
  (`crates/niwoe-pkgd/tests/fixtures/`), Zustandsmaschine mit einem falschen
  pacman (Suchen lässt die Listen des Systems in Ruhe; Abbruch beim Laden;
  Abbruch während der Transaktion wird abgelehnt, auch wenn die Ausgabe erst
  am Ende kommt; Schlüssel zuerst; `update-first`; Schutzliste gegen den Plan;
  volles `/boot`; Kernel ohne Dateien in `/boot`; Sperre; Snapshot-Fehler),
  Snapshot-Namen, Aufräumen und Rechte von `/.snapshots`, Runner (Umgebung,
  Zeitgrenze, Gruppen-Kill, Kürzen, pacman überlebt einen verschwundenen
  Leser), polkit-Details, Marker.
- Nur auf Anforderung: `packaging/test-pkgd-in-arch.sh` lässt den Dienst als
  root in einem Wegwerf-Container gegen das echte pacman laufen (Suchen,
  Update, Abbruch, Installieren, Entfernen);
  `real_btrfs_snapshots_on_a_scratch_file_system` prüft die Snapshots auf
  einem Btrfs aus einer Datei (`NIWOE_PKGD_BTRFS_TEST`).
- In VMs am 30.12.2026: Kernel-Update über den Dienst, Rückkehr zu einem
  Snapshot über das Startmenü, Installation aus dem Store mit Passwort. Noch
  nicht: echte Hardware.
