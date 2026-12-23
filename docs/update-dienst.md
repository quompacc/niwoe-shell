# Update-Dienst `niwoe-pkgd`

Stand: 20.12.2026 (Phase 5, Teil 1, nach der Sicherheitsprüfung). Der
Dienst installiert Updates und später für den Store Programme. Die Shell
bleibt ohne Sonderrechte und spricht nur über den Systembus mit ihm.

## Aufbau

- Eigener Prozess `/usr/libexec/niwoe-pkgd` (Paket `niwoe-pkgd`), läuft als
  root, wird vom Systembus bei Bedarf gestartet (D-Bus-Aktivierung über
  `dbus-daemon-launch-helper`, kein runit-Dienst). Nach 60 s ohne Aufruf
  und ohne laufenden Auftrag gibt er zuerst seinen Busnamen ab, beantwortet
  noch, was ihn schon erreicht hat, und beendet sich nach weiteren 2 s
  Ruhe. Neue Aufrufe startet der Bus dann in einer neuen Instanz.
- Abhängigkeiten: nur, was der Workspace schon hat (`zbus`, `tokio`,
  `libc`, `tracing`, `tracing-subscriber`).
- Dateien unter `system/pkgd/` (siehe dortiges README): D-Bus-Dienstdatei,
  Bus-Regeln (nur root darf den Namen besitzen) und polkit-Aktionen.
- Ausgabe von xbps: in zwei Dateien unter `/var/log/niwoe-pkgd/`
  (Verzeichnis 0700 root, Dateien 0600, je Programmlauf neu), nicht in
  Pipes. Der Dienst liest sie, sobald inotify eine Änderung meldet (kein
  Polling). So läuft xbps weiter, wenn der Dienst stirbt (siehe
  „Absturz“). Die Dateien des letzten Laufs bleiben zur Fehlersuche liegen.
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
| `Snapshots()` | `(a(sx) Name und Zeit, neueste zuerst; b wartet auf Neustart)` | keins |
| `Rollback(s name)` | sofort; Ergebnis per Signal, Wirkung `restart` | `rollback` |

`CheckUpdates` führt Pakete, die ein früherer Lauf unkonfiguriert
zurückließ, mit der Aktion `configure` auf (installiert = neu); das nächste
Installieren richtet sie zuerst ein.

Signale: `Phase(s phase, b cancellable)`, `Progress(d fraction, s item)`,
`Log(s line)`, `Finished(b success, s code, s detail, s snapshot,
s effect, as changed)`. Nach `Finished` folgt immer `Phase("idle")`;
Clients hören bis dahin zu. Die Signale gehen als Rundsendung an alle;
die Shell nimmt sie nur vom eindeutigen Busnamen an, der
`org.niwoe.Packages1` gerade besitzt (siehe Bedrohungsmodell).

Phasen: `refreshing`, `resolving`, `snapshot`, `self-update`,
`downloading`, `unpacking`, `configuring`, `removing`, `reconfiguring`,
`restoring`, `idle`. Abbrechbar (`cancellable = true`) sind nur `refreshing`,
`resolving`, `snapshot`, `self-update` (bis zu seiner Transaktion) und das
vorgezogene `downloading`. Sobald die Transaktion beginnt, meldet der
Dienst `unpacking` bzw. `removing` mit `false`, und alles danach bleibt
`false`.

Fehlercodes (die Shell übersetzt sie in deutsche Sätze,
`updates/text.rs`): `busy`, `locked`, `not-authorized`, `network`,
`signature`, `untrusted-key`, `disk-full`, `low-space`, `boot-full`,
`kernel-not-ready`, `not-installed`,
`configure-failed`, `not-found`, `unresolved`, `conflict`, `protected`,
`snapshot-failed`, `cancelled`, `timeout`, `transaction-failed`,
`restart-first`, `no-snapshot`, `rollback-failed`, `internal`, `up-to-date`. Ungültige Namen lehnt der Dienst als D-Bus-Fehler
`InvalidArgs` ab. Die Shell ergänzt `no-service`, `service-lost` und
`no-bus`.

## Rechte (polkit, `system/pkgd/org.niwoe.packages.policy`)

| Aktion | aktive lokale Sitzung | sonst | Begründung |
|---|---|---|---|
| `org.niwoe.packages.refresh` | `yes` | `no` | Liest nur die Paketquellen neu ein und vergleicht. Ändert kein installiertes Paket. Ein Passwort dafür wäre nur lästig. Fern-Sitzungen (ssh) und inaktive Sitzungen dürfen nicht, damit niemand von außen Netzlast und Sperren auslöst. |
| `org.niwoe.packages.update` | `auth_admin_keep` | `auth_admin` | Ändert das System als root. Ein Admin bestätigt mit Passwort; „keep“ (vom Nutzer so bestätigt) erspart beim Nachfassen innerhalb weniger Minuten eine zweite Frage. |
| `org.niwoe.packages.install` | `auth_admin_keep` | `auth_admin` | Wie `update`: neue Software als root ins System. |
| `org.niwoe.packages.remove` | `auth_admin` | `auth_admin` | Kann Teile des Systems entfernen; fragt deshalb jedes Mal, mit den Namen. |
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
die gewünschten Namen; was `-R` mitnehmen würde, steht erst nach dem
Trockenlauf fest und wird gegen die Schutzliste geprüft (siehe „Ablauf“).
Bei `update` bleibt die Meldung allgemein („alle“ hat keine Namen).

**Reichweite von „keep“ (in der VM belegt, 21.12.2026):** polkit merkt
sich eine Bestätigung für einige Minuten für dieselbe Aktion und denselben
aufrufenden Prozess, unabhängig von den Details. Gesehen: derselbe Prozess
installierte nach `Install(cowsay)` mit Dialog `Install(figlet)` ohne
Dialog; ein anderer Prozess wurde eine Minute später erneut gefragt;
`Remove` fragte jedes Mal. Ein bestätigtes Update
erlaubt also für diese Zeit weitere Updates derselben Shell ohne Frage,
ein bestätigtes Installieren weitere Installationen beliebiger Pakete aus
den eingerichteten Quellen durch denselben Prozess. Entfernen ist deshalb
ohne „keep“.

## Was der Dienst xbps übergibt

- Nur feste Programme: `/usr/bin/xbps-install`, `xbps-remove`,
  `xbps-query`, `xbps-reconfigure`, `xbps-fetch`.
- Feste Argumentlisten, Paketnamen immer nach `--`. Keine Shell.
- Paketnamen: ASCII-Buchstaben und -Ziffern sowie `+ - . _`, erstes Zeichen
  Buchstabe oder Ziffer, höchstens 96 Zeichen, kein `..`, nicht auf
  `.xbps` endend, keine genaue Version (`foo-1.0_1`); höchstens 256 Namen
  pro Auftrag, Doppelte entfallen. Alles andere ist `InvalidArgs` – es wird
  nichts gestartet.
- Feste Umgebung: `PATH=/usr/bin:/usr/sbin:/bin:/sbin`, `LANG=C`,
  `LC_ALL=C`, `HOME=/root`; Arbeitsverzeichnis `/` (beim Laden der
  Paket-Cache); stdin `/dev/null`. Keine Proxy-Variablen des Aufrufers (der
  Dienst erbt nichts von ihm).
- Eigene Prozessgruppe; Abbruch mit SIGTERM, nach 5 s SIGKILL – nur bei
  Schritten, die nichts ändern.
- Zeitgrenzen: Synchronisieren 10 min, Abfragen 5 min, Laden 2 h. Die
  Transaktion und `xbps-reconfigure` haben keine Zeitgrenze und lassen
  sich nicht abbrechen.
- Ausgabe: Zeilen auf 1024 Zeichen gekürzt, Steuerzeichen und ANSI-Folgen
  entfernt, höchstens 20 000 Protokollzeilen pro Auftrag (der Rest wird
  gezählt). Für das Auswerten (Trockenlauf, Paketliste) werden je
  Programmlauf höchstens 8 MiB der Standardausgabe behalten. Die Dateien
  unter `/var/log/niwoe-pkgd/` selbst sind nicht begrenzt (ein Limit würde
  xbps mit SIGXFSZ mitten im Lauf beenden).
- Nur die eingerichteten Paketquellen. Der Dienst ändert nie die
  Repo-Konfiguration und importiert keine Schlüssel: Weil stdin
  `/dev/null` ist, lehnt xbps einen neuen Repo-Schlüssel ab
  (`untrusted-key`). Ein neuer Schlüssel wird bewusst von Hand oder vom
  Installer eingetragen.

### Warum erst laden, dann eine Transaktion ohne Abbruch

xbps schreibt seine Standardausgabe an eine Pipe oder Datei; glibc puffert
sie dann in Blöcken zu 4 KiB. `[*] Unpacking packages` und die Zeilen danach
kommen deshalb erst, wenn der Puffer voll ist oder xbps endet (in der VM
und im Void-Container mit echtem xbps gesehen: alle `[*]`-Zeilen einer
Installation kommen gemeinsam am Ende an; `xbps-remove` leert nie
vorher). Am Text lässt sich also nicht rechtzeitig erkennen, ob xbps schon
entpackt. Darum:

1. Die Pakete des Plans werden vorher mit `xbps-fetch` in xbps' Cache
   geladen (`/var/cache/xbps`, Datei und `.sig2`, schon vorhandene nicht
   noch einmal). Dieser Schritt ist abbrechbar und hat 2 h Zeitgrenze;
   xbps selbst hat für ein hängendes Laden keine. `xbps-install -D` ist
   keine Lösung: es lädt den ganzen Abhängigkeitsbaum, als wäre nichts
   installiert (im Container: `-D -u` wollte alle 172 installierten Pakete
   laden).
2. Die Transaktion (`xbps-install -y`, `xbps-remove -y -R`) läuft dann vom
   ersten Augenblick an ohne Abbruch und ohne Zeitgrenze. xbps prüft jede
   Datei aus dem Cache erneut per RSA-Signatur, bevor es entpackt.
   Entfernen hat keinen Ladeschritt und ist nie abbrechbar.

Ist im Cache kein Platz, gehört das Cache-Verzeichnis nicht root oder ist
für andere beschreibbar, oder setzt eine Datei unter `/etc/xbps.d` bzw.
`/usr/share/xbps.d` ein eigenes `cachedir`, lädt der Dienst nicht vor und
sagt das im Protokoll; xbps lädt dann innerhalb der Transaktion (ohne
Abbruch und ohne Zeitgrenze).

## Ablauf eines Auftrags

1. Ist die xbps-Sperre (`flock` auf `/var/db/xbps/lock`) belegt, endet der
   Auftrag mit `locked`. xbps würde sonst still warten. Der Dienst setzt
   die Sperrdatei beim Start auf 0600: xbps legt sie für alle lesbar an,
   und schon damit könnte jeder Benutzer sie dauerhaft belegen. Abfragen
   als Benutzer (`xbps-query`, `xbps-install -Mun`) brauchen sie nicht.
2. Pakete, die ein früherer Lauf unkonfiguriert ließ (Dienst oder Rechner
   während der Transaktion gestorben), werden mit `xbps-reconfigure -a`
   fertig eingerichtet (nicht abbrechbar). Bleibt etwas offen, endet eine
   Installation mit `configure-failed` und den Namen. Aktualisieren und
   Entfernen laufen weiter, denn nur sie beheben ein kaputtes Paket.
   Einzeln genannte Updates müssen installiert sein (`not-installed`):
   `xbps-install -u NAME` würde sonst Neues installieren.
3. Quellen synchronisieren (nicht beim Entfernen). Abbruchpunkt.
4. Trockenlauf (`-n`): Plan, Größen, Fehler wie fehlende Pakete oder
   Konflikte. Nichts zu tun → `up-to-date`.
5. Schutzliste (beim Installieren und Entfernen, nicht beim Update): steht
   im Plan ein geschütztes Paket mit der Aktion `remove`, endet der Auftrag
   mit `protected` und den Namen, bevor etwas geändert wird. Geprüft wird
   der Plan, nicht die Eingabe, so sind `-R` und virtuelle Namen erfasst.
   Geschützt (`names.rs`, `PROTECTED`): `base-system`, `base-files`,
   `xbps`, `glibc`, `linux-base`, alle Kernel (`linux`, `linux6.18`,
   `linux-lts` …), `runit`, `runit-void`, `dbus`, `elogind`, `polkit`,
   `niri`, alle `niwoe-*`. Begründung: ohne sie startet das System nicht,
   kann sich nicht mehr selbst aktualisieren oder hat keinen Sitz, Bus,
   keine Rechteprüfung und keinen Desktop. `base-system` ist ein
   Metapaket, von dem nichts abhängt; mit `-R` nähme seine Entfernung
   alles mit, was es mitgebracht hat. Vieles andere schützt xbps selbst
   (es entfernt nichts, was andere Pakete noch brauchen; im Container
   gesehen: `Remove(["xbps"])` endet mit `unresolved`). Installieren und
   Aktualisieren dieser Pakete bleibt erlaubt. Updates werden nicht
   geprüft: sie kommen so, wie die signierten Quellen sie liefern.
6. Platz prüfen: 1 GiB auf `/` (`low-space`). Ist `/boot` ein eigenes
   Dateisystem, dort 300 MiB je neuem Kernel (`boot-full`); xbps prüft das
   nicht und meldet auch ohne Initramfs Erfolg.
7. Laden in den Cache (abbrechbar, siehe oben), dann der Snapshot (siehe
   unten). Schlägt er fehl, endet der Auftrag; es wurde nichts geändert.
   Ab hier nennt das Ergebnis den Snapshot und die geänderten Pakete, auch
   bei einem Fehler.
8. Meldet xbps „The 'xbps' package must be updated“, gelten Laden und
   Snapshot zuerst nur xbps selbst; danach wird der Plan neu berechnet,
   neu geprüft und geladen.
9. Transaktion (nicht abbrechbar). Schlägt sie fehl, wird eingerichtet,
   was sie unkonfiguriert ließ. Danach muss jeder neue Kernel in `/boot`
   ein Initramfs haben, sonst `kernel-not-ready`.
10. Bleiben Pakete unkonfiguriert (Fehler in einem INSTALL-Skript,
    `[configure]`), läuft `xbps-reconfigure -a` (nicht abbrechbar), dann
    wird erneut geprüft. Bleibt etwas unkonfiguriert, lautet das Ergebnis
    `configure-failed` mit den Paketnamen.
11. Wirkung bestimmen: Kernel (`linux`, `linux6.18` usw.), `glibc`, `dbus`,
    `elogind`, `eudev`, `runit` → Neustart; `niri`, `mesa`, `pipewire`,
    `wireplumber`, Portale, `niwoe*` → Abmelden. Bei Neustart schreibt der
    Dienst `/run/niwoe/restart-required` (eine Zeile, z. B. „Neuer Kernel
    installiert“). Die Shell liest die Datei über `restart_required.rs` und
    markiert die Kachel „Neu starten“.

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
- **Für `niwoe-os`:** das Subvolume `@snapshots` mit `nosuid,nodev`
  einhängen (zweite Sicherung gegen dasselbe).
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
  Mindestens die 3 neuesten Update-Snapshots bleiben immer; Installationen
  aus dem Store verdrängen sie nicht.
- Vor dem Snapshot müssen mindestens **1 GiB** frei sein (`low-space`),
  weil ein Snapshot zwar sofort fast nichts kostet, das Update danach aber
  alte und neue Dateien doppelt hält.
- **Alte Kernel** (`kernels.rs`): Void entfernt sie nie selbst. Nach jedem
  erfolgreichen Update, und vorher, wenn `/boot` zu voll ist, entfernt der
  Dienst sie mit `vkpurge rm`. Es bleiben: der laufende, die aktuellen der
  installierten Pakete, der neueste alte als zweiter Startweg und bei
  eigenem `/boot` der Kernel, mit dem jeder Snapshot startet. Sind die
  Snapshots nicht lesbar, bleibt alles. Fehler stehen nur im Protokoll.
- Schlägt der Snapshot fehl, wird nicht aktualisiert. Eine Wahl „ohne
  Snapshot“ gibt es bewusst nicht (Entscheidung 20.12.2026).
- **Offen für `niwoe-os` (Phase 6):** Rückkehr über das Bootmenü. Der Name
  enthält Datum, Uhrzeit und Grund, der Ort ist fest; ein Bootmenü-Eintrag
  kann daraus später erzeugt werden.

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
  Snapshots von vor 0.5.9 stehen nicht im Bootmenü: Sie brächten ein GRUB
  ohne Sperre zurück, und damit root ohne Passwort. Zurück geht es zu ihnen
  aus dem laufenden System (Einstellungen oder `sudo niwoe-rollback NAME`).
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
  einen vorhandenen Kernel mit `niwoe.rollback=NAME`; der Hook führt das
  Skript mit den Programmen des Snapshots aus, bevor das System eingehängt
  ist, und startet neu. Die normale Initramfs bleibt unverändert. Misslingt
  es, steht der Grund 20 s auf dem Schirm, dann startet das bisherige System.
  Erneuert nach jeder Paketänderung über den Dienst und durch die
  Kernel-Hooks `60-niwoe-rollback`. Änderungen mit `xbps-install` im Terminal
  legen keinen Snapshot an, daran ändert sich nichts.
- **Eigenes `/boot` (verschlüsselt):** liegt nicht im Snapshot. Ein neuerer
  Kernel, dessen Module dem Snapshot fehlen, startet zwar, findet aber keine
  Treiber und bleibt in der Notfall-Shell stehen (in der VM gesehen). Der
  Befehl legt solche Kernel in `@vorher-DATUM/boot` und schreibt das
  Startmenü neu. Passt kein Kernel in `/boot`, lehnt er vorher ab.
- Vom Live-System aus läuft kein Programm des kaputten Systems.
- Geprüft am 22.12.2026 in zwei VMs mit echter Installation, Update 0.5.1 →
  0.5.3 über den Store und Kernel 6.18 → 7.4: aus dem laufenden System und
  vom Live-System (dort ohne `libc` und runit), je unverschlüsselt und
  verschlüsselt. Danach Start, `xbps-pkgdb -a` sauber, Dateien in `/home`
  unverändert. Nicht auf echter Hardware.
- Oberfläche und Startmenü (0.5.5), geprüft am 22.12.2026 in denselben VMs,
  unverschlüsselt und verschlüsselt: Rückkehr über die Einstellungen;
  Rückkehr über das Startmenü mit Kernel 7.4 → 6.18; System ohne `libc`, bash
  und runit (startet nachweislich nicht mehr) allein über das Startmenü
  gerettet; Eintrag ohne passenden Snapshot startet das alte System. Nicht
  auf echter Hardware.

## Bedrohungsmodell

| Wer / was | Was er kann | Was ihn begrenzt |
|---|---|---|
| Benutzer in der aktiven lokalen Sitzung | Updates suchen ohne Passwort; Updates, Installieren, Entfernen nur mit Admin-Passwort | polkit pro Aufruf, Subjekt = Busname; Entfernen fragt jedes Mal |
| Derselbe Prozess kurz nach einer Bestätigung | weitere Updates bzw. Installationen beliebiger Pakete ohne erneute Frage (`auth_admin_keep`, einige Minuten, je Prozess; in der VM belegt, siehe „Rechte“) | nur aus den eingerichteten, signierten Quellen; Schutzliste; nicht für Entfernen |
| Benutzer der aktiven Sitzung ohne Admin-Passwort | kann durch wiederholtes Suchen den einzigen Auftragsplatz belegen, so dass ein Update `busy` bekommt | Suchen ist zeitlich begrenzt (10 + 5 min); keine Änderung am System. Nicht weiter begrenzt (offen) |
| Böswilliger lokaler Benutzer ohne Admin-Passwort | `GetState`, `SnapshotSupport` aufrufen und die Rundsende-Signale mitlesen (Phase, Fortschritt, Protokollzeilen, Ergebnis mit Paketnamen und Snapshot-Name) | keine Änderung am System; ssh und inaktive Sitzungen dürfen nicht einmal suchen. Die Signale sind bewusst nicht geheim: Paketnamen und Versionen eines Systems gelten nicht als vertraulich |
| Lokaler Benutzer, der der Shell gefälschte Signale schickt (`Finished(true,…)`, `Phase("idle")`, riesige `Log`) | nichts | die Shell nimmt Signale nur vom eindeutigen Busnamen des Dienstes; Texte gekürzt (1024 bzw. 128 Zeichen, ohne Steuerzeichen), höchstens 4096 Namen, 200 Protokollzeilen |
| Zurückkehren über `Rollback` | nur auf einen vorhandenen, eigenen Snapshot, mit Admin-Passwort | eigene polkit-Aktion, fragt jedes Mal; der Name muss in der Liste stehen, bevor ihn das Skript bekommt |
| Manipulierte Paketnamen (`-y`, `--rootdir=…`, `a;b`, `../x`, Pfade, Dateinamen `*.xbps`, `foo-1.0_1`) | nichts | strenge Namensprüfung vor polkit, Namen nach `--`, keine Shell, feste Programme und Umgebung |
| Store, der Teile des Grundsystems entfernen oder ersetzen will (auch über `-R`, virtuelle Namen) | nichts | Schutzliste gegen den Plan, vor dem Snapshot |
| Fremder Prozess, der den Busnamen übernehmen will | nichts | Bus-Regel: nur root besitzt `org.niwoe.Packages1` (im Container geprüft) |
| Abbruch mitten im Update (Cancel, Absturz der Shell, Abmelden) | beim Synchronisieren, Planen, Snapshot und Laden: sauberer Abbruch, nichts geändert; ab der Transaktion wird nicht mehr abgebrochen | Transaktion ohne Abbruch und Zeitgrenze von Beginn an; Dienst unabhängig von der Shell |
| Absturz oder Ende des Dienstes während der Transaktion | xbps läuft zu Ende (Ausgabe in Dateien, kein SIGPIPE) | beim nächsten Auftrag zuerst `xbps-reconfigure -a`; bleibt etwas offen, `configure-failed` und keine Installation darauf; Suchen zeigt solche Pakete. Ohne neuen Auftrag bleibt der Zustand, bis jemand sucht oder installiert |
| Stromausfall während der Transaktion | halb entpackte oder unkonfigurierte Pakete | wie oben (nur `xbps-reconfigure -a`; halb entpackte Dateien repariert das nicht); Snapshot (Btrfs) als Rückweg |
| Volle Platte | Update bricht ab | Prüfung 1 GiB vor dem Snapshot; xbps prüft den Platz selbst (`disk-full`). Ist die Platte ganz voll, fehlt auch die Ausgabe in `/var/log/niwoe-pkgd` |
| Manipulierte Pakete oder Spiegel | nichts installieren | xbps prüft die RSA-Signatur jedes Pakets, auch aus dem Cache (`signature`); neue Schlüssel werden nie automatisch angenommen |
| Spiegel, der alte, gültig signierte Repo-Daten ausliefert (Einfrieren) | Updates bleiben aus, ohne Fehlermeldung | **offen:** xbps kennt kein Ablaufdatum der Repo-Daten. Vorschlag: Alter des Index anzeigen und ab z. B. 14 Tagen warnen |
| Riesige oder bösartige Ausgabe von xbps | nichts | Zeilen gekürzt, Steuerzeichen entfernt, Grenzen für Zeilen; Signal-Warteschlange begrenzt (1024, Fortschritt wird bei voller Schlange verworfen) |
| Symlink-Angriffe auf Marker, Snapshot-Ort, Ausgabe-Verzeichnis, Paket-Cache | nichts | `/run/niwoe`, `/.snapshots`, `/var/log/niwoe-pkgd`, `/var/cache/xbps` müssen root gehören und dürfen nicht fremd beschreibbar sein; `O_NOFOLLOW`, Prüfung auf dem geöffneten Verzeichnis |

### Härtung des Dienstes (offen)

Der Dienst behält alle Rechte von root. Capabilities abzulegen wurde
geprüft und verworfen, solange es nicht in der VM getestet ist: xbps und
die Skripte der Pakete brauchen u. a. `CAP_CHOWN`, `CAP_DAC_OVERRIDE`,
`CAP_FOWNER`, `CAP_FSETID`, `CAP_SETFCAP` (Datei-Capabilities wie bei
`iputils`), `CAP_MKNOD`, Kernel-Pakete rufen dracut und GRUB auf, der
Snapshot braucht `CAP_SYS_ADMIN`. `no_new_privs` brächte einem Prozess,
der schon root ist, kaum etwas. Kandidaten für später: `CAP_SYS_MODULE`,
`CAP_SYS_BOOT`, `CAP_NET_ADMIN`, `CAP_SYS_PTRACE` aus der Bounding-Menge
entfernen – erst nach einem vollen Update samt Kernel in der VM.

## Nachweise

- Unit-Tests (`cargo test -p niwoe-pkgd`, 67, dazu 2 nur auf Anforderung):
  Namensprüfung und Schutzliste, Parser mit aufgezeichneten xbps-Ausgaben
  (`crates/niwoe-pkgd/tests/fixtures/`, in der VM aufgenommen; drei aus den
  xbps-Quellen nachgebaut und als `*-constructed.txt` gekennzeichnet),
  Zustandsmaschine mit falschen xbps-Programmen (Abbruch beim Laden, Abbruch
  während der Transaktion wird abgelehnt – auch wenn xbps' Ausgabe erst am
  Ende kommt –, Entfernen nie abbrechbar, Cache, eigener `cachedir`,
  Reparatur unkonfigurierter Pakete vor dem Auftrag, Schutzliste gegen den
  Plan, Selbst-Update, Konfigurationsfehler, Sperre, Snapshot-Fehler,
  Snapshot-Name nach Fehler), Snapshot-Namen, Aufräumen und Rechte von
  `/.snapshots`, Runner (Umgebung, Zeitgrenze, Gruppen-Kill, Kürzen,
  xbps überlebt einen verschwundenen Leser), Ausgabe-Dateien (inotify und
  ohne), polkit-Details, Marker.
- Echtes xbps im Void-Container (`real_xbps_in_a_container`, als root im
  Wegwerf-Container mit Netz, 20.12.2026): Installieren mit Abbruch beim
  Laden (nichts installiert), Installieren mit Abbruch zu Beginn der
  Transaktion (abgelehnt, installiert, Paket und Signatur aus dem
  Ladeschritt im Cache), Entfernen mit Abbruch (abgelehnt, entfernt),
  geschütztes `niwoe-*`-Paket (abgelehnt). Ebenda gesehen: die
  Pufferung der xbps-Ausgabe an einer Pipe.
- Paket im Container (`packaging/verify.sh`): Dateien, Besitzer, Modi,
  Aktivierung als root, Ablehnungen ohne aktive Sitzung (siehe
  `docs/pakete.md`).
- Btrfs-Snapshots echt (ioctl, schreibgeschützt, Aufräumen auf 5,
  Zusatz `-2`, fremder Snapshot bleibt): **nur auf einem Loop-Image** in
  der VM (`real_btrfs_snapshots_on_a_scratch_file_system`, mit
  `NIWOE_PKGD_BTRFS_TEST`), weil `/` der VM ext4 ist. Ein Update mit
  Snapshot auf einem echten Btrfs-`/`: am 22.12.2026 in der VM geprüft.
- In der VM über den Systembus (vor der Sicherheitsprüfung, siehe
  `STAND.md`): Aktivierung, Suchen, Installieren und Entfernen von `sl`,
  echtes Update nur von `cairo`, Abbruch vor dem Entpacken, belegte Sperre,
  `busy`, Ablehnung über ssh, Ende nach 60 s Leerlauf.
- Die Änderungen der Sicherheitsprüfung in der VM (21.12.2026, Einzelheiten
  in `STAND.md`): Abbruch beim Laden über die Seite (nichts installiert),
  `Cancel` in `reconfiguring` und `unpacking` abgelehnt, `kill -9` des
  Dienstes während der Transaktion (xbps läuft zu Ende), Reparatur eines
  `uu`-Pakets vor dem nächsten Auftrag, Paketnamen im polkit-Dialog (dunkel
  und hell), `protected` für `base-system` und `niri`, gefälschte Signale
  ohne Wirkung, Ende nach 60 s, Rechte von `/var/log/niwoe-pkgd`, Laden vom
  Spiegel aus `/etc/xbps.d`, Paket `niwoe-pkgd` aus dem eigenen Repo über
  den Dienst installiert. Nicht geprüft: Btrfs-`/`, Proxy (die feste
  Umgebung lässt `HTTP_PROXY` u. ä. nicht durch).
