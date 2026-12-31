# Messwerte

Ziele aus `UEBERGABE.md` Abschnitt 10. Pro Phase eine neue Zeile.

## Codezeilen ohne Tests

Gezählt: `.rs`-Zeilen ohne Leer- und Kommentarzeilen, ohne `tests/`,
`examples/`, Dateien mit `tests` im Namen und `#[cfg(test)] mod …`-Blöcke.
Ziel: unter 45.000 für den gesamten Desktop.

| Crate | Phase 0 | Phase 2 | Phase 4 |
|---|---:|---:|---:|
| `niwoe-shell` | 38.678 | 27.819 | 30.199 |
| `niwoe-config` | 3.999 | 3.182 | 2.971 |
| `niwoe-ui` | 2.450 | 2.432 | 2.718 |
| `niwoe-polkit` | 1.605 | 1.431 | 1.431 |
| `niwoe-lock` | 1.309 | 1.120 | 1.735 |
| `niwoe-tokens` | 1.113 | 1.010 | 1.408 |
| `niwoe-ipc` | 920 | entfernt | entfernt |
| `niwoe-app-catalog` | 418 | 418 | 418 |
| `niwoe-freetype` | 218 | 217 | 217 |
| `niwoe-niri` | – | 134 | 297 |
| `niwoe-ctl` | – | 148 | 148 |
| `niwoe-guard` | – | – | 120 |
| `niwoe-wallpaper` | – | – | 165 |
| `niwoe-sysfs` | – | – | 154 |
| **Summe** | **50.710** | **37.911** | **41.981** |

Phase 2: Räume, Loge, BSD-Code, das alte Compositor-IPC und die
Fensterbilder sind entfernt. Gezählt mit einem kleinen Skript nach der
Regel oben; die Phase-0-Werte stammen aus einer anderen Zählung, kleine
Abweichungen sind möglich.

Phase 4 (19.12.2026, Stand `f3993bd`, gleiche Regel, eigenes Skript):
41.981 Zeilen, unter dem Ziel von 45.000. Dazugekommen sind vor allem
Hub, Einstellungen als Glaskarte, Statusmenü, Benachrichtigungen, Sperre
nach Runde 5 und die Seite „Arbeitsbereiche“; neu sind die kleinen Crates
`niwoe-guard`, `niwoe-wallpaper` und `niwoe-sysfs`.

## Crate-Abhängigkeiten

Externe Crates, gezählt mit `cargo tree --workspace` (eindeutige Name+Version).

| | Phase 0 | Phase 2 | Phase 4 |
|---|---:|---:|---:|
| normal | 158 | 158 | 158 |
| normal + build + dev | 176 | 165 | 165 |
| Pakete in `Cargo.lock` (inkl. eigene) | 234 (9 eigene) | 224 (10 eigene) | 227 (13 eigene) |

Phase 4: keine neue externe Abhängigkeit; die drei zusätzlichen Pakete in
`Cargo.lock` sind die eigenen Crates `niwoe-guard`, `niwoe-wallpaper` und
`niwoe-sysfs`. Für `wayland-protocols` ist das Feature `staging` an
(Hintergrund-Unschärfe), gleiches Crate wie vorher.

Phase 2: neu `niri-ipc` (freigegeben), weg `pam-sys` samt bindgen/clang
und die Dev-Abhängigkeiten des alten IPC.

## Speicher und CPU im Leerlauf

| | Ausgangswert | Phase 0 | Phase 1 | Phase 2 | Phase 3 | Phase 4 | Ziel |
|---|---|---|---|---|---|---|---|
| RSS der Shell | 82 MB (sway, headless, laut Übergabe) | nicht gemessen | 96 MB | 104 MB | 114 MB | 78 MB | unter 60 MB |
| CPU im Leerlauf | – | nicht gemessen | 0,8 % (0,5 s CPU in 60 s) | 0 (0 Ticks in 60 s) | 0 (0 Ticks in 60 s) | 1 Tick (10 ms) in 60 s | praktisch 0 % |
| Aufwachvorgänge im Leerlauf | – | – | – | 2 in 60 s | 2 in 60 s | 3 in 60 s | nur bei Ereignissen und Terminen |

Phase 1: niri 26.04 in der VM (virgl), Release-Build, Hub offen, gemessen
über `/proc/<pid>/status` (VmRSS) und `/proc/<pid>/stat` (utime+stime)
während 60 s ohne Eingabe. Die CPU-Last kommt vom Polling-Ersatz, solange
der alte IPC-Socket fehlt.

Phase 2: gleiche Messung (VM, Release-Build `2730578`, Hub offen, 60 s).
Die Shell wacht nur noch für Ereignisse von niri, `nmcli monitor`, den
Steuer-Socket und Termine auf (Minutengrenze der Uhr, OSD-Ende, Ablauf von
Benachrichtigungen). Verlauf der Aufwachvorgänge: vor dem Umbau 102 in 30 s,
nach dem Termin-Zeitgeber 17 in 30 s, nach `nmcli monitor` 2 in 60 s.
Der RSS ist gestiegen. Ein Teil ist gewollt: Die Zeichenpuffer werden jetzt
behalten statt pro Bild neu angelegt (bei 1280×800 rund 8 MB nach einem
Hub-Bild). Der Rest ist nicht untersucht; das Ziel unter 60 MB ist offen.

Phase 3: gleiche Messung (VM, Release-Build `07da6f9`, Hub offen, 60 s).
Rund 10 MB mehr durch das Hintergrundbild, das die Shell jetzt selbst als
fertigen Puffer hält (1280×800, plus das dekodierte Bild im Worker beim
Laden). swayidle läuft als eigener Prozess und ist nicht mitgezählt.

Phase 4: gleiche Messung, aber VM jetzt in 1920×1080, Release-Build
`f3993bd`, Sitzung über greetd, Hub offen, 60 s ohne Eingabe. Dazu der
Wächterprozess mit 5 MB und swayidle mit 2 MB. Der RSS ist trotz größerem
Bildschirm gesunken; woran genau, ist nicht untersucht (vermutlich der
neue Hub ohne Landschaftsbild und die entfernte Befehlspalette). Das Ziel
unter 60 MB bleibt offen und gehört in den Audit, Teil 2.

## Sperrbildschirm

Gemessen in der VM (19.12.2026), gesperrt ohne Eingabe, 30 s, über
`/proc/<pid>`:

| | vor dem Umbau | nachher |
|---|---|---|
| Aufwachvorgänge des Sperrprozesses | alle 20 ms (Abfrage-Schleife) | 0 in 30 s |
| CPU | nicht gemessen | 0 Ticks in 30 s |
| RSS des Sperrprozesses | nicht gemessen | 23 MB |

Dazu kommt der Wächterprozess, der nur in `waitpid` schläft.

Nach dem Umbau zum Entwurf Runde 5 (19.12.2026, VM, 1280×800, 70 s
ohne Eingabe):

| | Wert |
|---|---|
| Aufwachvorgänge | 1 in 70 s (Minutentakt der Uhr) |
| CPU | 1 Tick (10 ms) in 70 s |
| RSS | 31 MB (weichgezeichneter Hintergrund und Bildpuffer) |
| Hintergrund berechnen | etwa 100 ms je Bildschirm, einmal pro Größe |

## Audit (19.12.2026, VM in 1920×1080, Release-Build)

Gemessen am Arbeitsprozess der Shell (nicht am Wächter), jeweils nach
frischem Start, `/proc/<pid>/status` und `smaps_rollup`. „Vorher“ ist der
Stand vor den Speicheränderungen (`361d790`), „nachher“ `7ff90b3`.

| Zustand | vorher RSS / PSS | nachher RSS / PSS |
|---|---|---|
| Hub geschlossen, 60 s Leerlauf | 80,0 / 60,6 MB | 30,1 / 19,3 MB |
| Hub offen | 80,3 / 60,9 MB | 42,3 / 27,5 MB |
| Hub wieder geschlossen | 80,3 / 60,9 MB | 30,2 / 19,4 MB |
| nach Wechseln des Hintergrundbilds | 176,1 / 141,9 MB (2 Wechsel) | 31,0 / 20,1 MB (8 Wechsel) |
| nach der ganzen Prüfrunde, 5 min Leerlauf | – | 35,4 / 21,4 MB |
| Sperre, gesperrt | 79,7 / 71,3 MB | 33,7 / 24,2 MB |
| polkit-Agent im Leerlauf | 8,3 / 5,6 MB | 8,2 / 5,6 MB |

Aufwachvorgänge der Shell im Leerlauf (freiwillige Kontextwechsel aller
Fäden, 60 s, entsperrt, dreimal): 2 / 2 / 2. Das Ziel unter 60 MB ist
erreicht.

Woher die Einsparung kommt: eigene shm-Pools für Hintergrund, Hub und
Desktop-Menü, die beim Schließen freigegeben werden; Zeichenpuffer über
1 MB werden beim Schließen freigegeben; nur noch ein Puffer für das
Hintergrundbild; Schriften nur noch über FreeType (fontdue belegte 9,3 MB
nur für Zeilenmaße); `M_MMAP_THRESHOLD` fest auf 1 MiB, damit große
Freigaben ans System zurückgehen (vorher blieb nach jedem Bildwechsel
Speicher im Heap eines Fadens liegen); die Sperre gibt das dekodierte
Originalbild nach dem ersten Bild frei.

Offen: Beim Verkleinern eines 4K-Bilds gibt es kurzzeitig eine Spitze von
rund 100 MB, die sofort wieder frei wird. Nur auf dem Host gemessen ist der
Test `wallpaper_changes_return_memory` (RssAnon nach acht Wechseln: vorher
56 MB, nachher 0 MB). Nicht auf echter Hardware gemessen.

## Build und Tests

| | Phase 0 (WSL Ubuntu) | Fedora-Host | Phase 2 (Fedora-Host) | Phase 3 (Fedora-Host) | Phase 4 (Fedora-Host) |
|---|---|---|---|---|---|
| Tests bestanden / fehlgeschlagen / ignoriert | 760 / 0 / – | 760 / 0 / 1 | 628 / 0 / 1 | 647 / 0 / 1 | 710 / 0 / 1 |
| `cargo clippy` (erster Lauf) | – | 11,5 s |
| `cargo test --workspace` (nach clippy) | – | 17,4 s |


Nach dem Audit (19.12.2026, `7ff90b3`): 835 bestanden, 0 fehlgeschlagen,
2 ignoriert. `cargo audit` ohne Lücken, `cargo deny check` grün, auch in der CI.

Nachlauf (20.12.2026, `a5a8070`): 848 bestanden, 0 fehlgeschlagen,
2 ignoriert.

Nacharbeit Boot/Login, Sperre, kitty (20.12.2026, `0c5b20a`): 980 bestanden,
0 fehlgeschlagen, 2 ignoriert.

Phase 2: weniger Tests, weil die Tests der entfernten Module (Räume, altes
IPC, Fensterbilder) wegfallen. CI im Void-Container grün bis `2730578`.

Phase 3: 647 Tests. Neu sind unter anderem die Tests für die
niri-Konfigurationsdateien, Eingabe, Anzeige und `mimeapps.list`;
die Tests des entfernten Tastenkürzel-Parsers fallen weg. CI für die
lokalen Commits ist nicht gelaufen (nicht gepusht).

## Stabilitätszyklen (19.12.2026, VM in 1920×1080)

`tools/vm/zyklen.sh 5`: 14 Zyklen × 5 Runden = 70 Durchläufe in 517 s,
0 mit Fehler. Geprüft je Durchlauf: niri entsperrt, Monitor an (DPMS),
Shell ohne Neustart, Bild mit Leiste, Log ohne Panik, Protokollfehler oder
verlorenes Entsperren. Die Gegenprobe (Shell während eines Zyklus mit
`kill -9` beendet) meldet der Test als Fehler. Nur in der VM; echte
Hardware und Suspend stehen aus.

Nach dem Audit (19.12.2026, Stand `1838ddb`): `tools/vm/zyklen.sh 2`,
28 Durchläufe in 204 s, 0 mit Fehler. Suspend ist in der VM abgeschaltet
(virtio-gpu hängt nach s2idle) und steht auf echter Hardware aus.

Nachlauf (20.12.2026, Stand `a5a8070`): `tools/vm/zyklen.sh 1`,
14 Durchläufe in 102 s, 0 mit Fehler.

Sperre in Inter (20.12.2026, Stand `19145f3`): `tools/vm/zyklen.sh 1`,
14 Durchläufe in 103 s, 0 mit Fehler.

## Sperre und Login im Vergleich (20.12.2026, VM 1920×1080)

Gleicher Benutzer, Modus und Hintergrund, Bild über QEMU-VNC. Hintergrund
außerhalb von Karte, Uhr, Datum, Wortmarke und Fußzeile, Abweichung je
Kanal (0–255):

| Fall | Mittel | 99 % | Kartenfarbe | Uhr / Datum / Karte |
|---|---|---|---|---|
| Standardbild, dunkel (Login als `--preview`) | 0,00 | 0 | gleich | gleiche Lage und Größe |
| Eigenes Bild, dunkel (Login aus der abgelegten Viertelgröße) | 0,05 | 1 (max. 2) | gleich | gleich |
| Standardbild, hell (echter Login nach Abmelden) | 0,01 | 0 | gleich | gleich |

## Boot und Ausschalten (20.12.2026, VM, UEFI/OVMF, nur in der VM gesehen)

Bildfolgen über QEMU-VNC alle 100 ms (Kontaktbögen außerhalb des Repos).
Zeiten ab dem Befehl bzw. ab dem Einschalten der VM; die Firmware-Zeiten
sind die von OVMF, nicht die echter Hardware. Bildschirm in Boot und Login
1280×800 (Vorgabe von OVMF), in der Sitzung 1920×1080.

| Abschnitt | vorher (GRUB-Menü 5 s, Thema spinner) | nachher (NIWOE) |
|---|---|---|
| Kaltstart: Firmware übergibt an GRUB | 1,8 s | 1,8 s |
| GRUB bis Splash | 6,2 s (Menü 5 s, Texte) | 2,3 s (1 s verdeckte Wartezeit) |
| Splash bis Login (tuigreet) | 2,6 s | 2,7 s |
| Kaltstart bis Login | 10,6 s | 6,8 s |
| Neustart aus der Sitzung bis Login | – | 9,8 s |
| Ausschalten aus der Sitzung: Splash sichtbar nach | – (runit-Text auf der Konsole, vom Login aus gesehen) | 2,0 s, aus nach 3,5 s |

## Login `niwoe-greeter` (20.12.2026, VM 1920×1080, Release-Build, nur in der VM gesehen)

Bildfolgen über QEMU-VNC alle 50 ms. Zeiten aus den Bildfolgen.

| Messung | Wert |
|---|---|
| Letztes Plymouth-Bild → erstes Bild des Logins (Wortmarke) | Plymouth-Bild bleibt stehen, dann ein Bild niri-Grundfarbe ohne Wortmarke mit Zeiger (unter 100 ms), dann das Boot-Bild des Logins; vorher (Plymouth sofort beendet) 200 ms schwarz |
| Deckung der Wortmarke Plymouth ↔ Login | senkrecht 0 px; W, O, E 0 px; N und I je 1 px nach rechts (Schwerpunkt aller Buchstaben 0,33 px) |
| Übergang Boot-Bild → Login | 0,7 s (wie entworfen) |
| Enter bis erstes Bild der Sitzung mit Hintergrund | etwa 0,85 s: 0,1 s keine Ausgabe (schwarz), 0,35 s Grundfarbe, 0,2 s Hub über Grundfarbe, dann Hintergrund |
| Abmelden bis Login (ohne Übergang) | etwa 1,0 s: 0,1 s schwarz, 0,5 s Grundfarbe, dann sofort das Login im Modus des Benutzers |
| Absturz des Logins (`kill -SEGV`) bis Login wieder da | 0,25 s (Grundfarbe), Neustart durch den Guard |
| Leerlauf `niwoe-greeter`, 60 s | 1 Tick CPU, 1 Aufwachvorgang (Minute); RSS 35,7 MB, PSS 26,7 MB |
| Leerlauf Guard-Prozess, 60 s | 0 Ticks, 0 Aufwachvorgänge; RSS 4,3 MB, PSS 1,3 MB |
| Leerlauf niri des Logins, 60 s | 4 Ticks, 189 Kontextwechsel; RSS 119,7 MB, PSS 109,3 MB |
| Unscharfe Kopie des eigenen Bildes | 480×270 PNG, 85 KB (bei 1920×1080); 320×200, 47 KB bei 1280×800 |

Aufwachvorgänge = freiwillige und unfreiwillige Kontextwechsel aller Fäden
aus `/proc/<pid>/task/*/status`, CPU = utime+stime aus `stat`.

## kitty als Glas (20.12.2026, VM 1920×1080, nur in der VM gesehen)

Zwei kitty-Fenster über dem Standardbild des Modus. Aktiv: Tönung und
Deckung der Karten; inaktiv: zusätzlich niris `opacity`. Kontrast am
Bildschirmfoto: kräftigster Bildpunkt der Schrift gegen den Hintergrund
direkt über und unter der Zeile (dieselbe Stelle, einmal aktiv, einmal
inaktiv).

| Modus, Zustand | Deckung | Text | Blau (ls) | Cyan (ls) |
|---|---|---|---|---|
| hell, aktiv | 0,59 | 14,3:1 | 7,6:1 | 9,0:1 |
| hell, inaktiv | 0,59 × 0,66 = 0,39 | 5,5:1 | 3,5:1 | 3,9:1 |
| dunkel, aktiv | 0,80 | 14,3:1 | 8,2:1 | 13,5:1 |
| dunkel, inaktiv | 0,80 × 0,72 = 0,58 | 8,0:1 | 4,8:1 | 7,8:1 |

Gerechnet (Test in `theme_export/kitty.rs`), ungünstigste Stelle des
Bilds: normaler Text inaktiv dunkel 4,63:1, hell 4,75:1 über dem eigenen
Standardbild; über dem Bild des anderen Modus dunkel 4,37:1, hell 4,52:1.
Farben aktiv mindestens 4,5:1, inaktiv mindestens 3,0:1.

## Fensterschatten (20.12.2026, VM 1920×1080, nur in der VM gesehen)

Leerlauf niri, 60 s, Arbeitsbereich mit zwei gekachelten Fenstern (kitty,
foot) und einem schwebenden kitty, dunkler Modus. CPU = utime+stime aus
`/proc/<pid>/stat`, Kontextwechsel aller Fäden.

| Messung | Ticks | Kontextwechsel |
|---|---|---|
| Schatten aus, Lauf 1 / 2 | 15 / 15 | 315 / 315 |
| Schatten an, Lauf 1 / 2 | 5 / 5 | 189 / 188 |

Im Leerlauf zeichnet niri nicht neu, der Schatten kostet dann nichts
Messbares; die Unterschiede sind Streuung (der Nutzer war angemeldet). Bei
bewegten Inhalten zeichnet niri den Schatten mit, das ist nicht gemessen.
Maximiert und im Vollbild sauber (im Vollbild kein Schatten sichtbar).

## Übergabe Boot → Login nach den Token-Bildern (20.12.2026, VM 1920×1080, nur in der VM gesehen)

Neustart aus der Sitzung (`sudo reboot`), Bildfolge über VNC, je 50 ms
ein Bild (gespeichert wird nur ein geändertes Bild). Zeiten ab Start der
Aufnahme.

| Abschnitt | Zeit |
|---|---|
| Splash mit Inter-Wortmarke und Balken | 9,68 s bis 12,33 s |
| Plymouth: nur noch Wortmarke (Status `niwoe-login`) | ab 12,38 s |
| erstes Bild des Logins (Boot-Bild, Wortmarke) | 12,78 s |
| Übergang zum Login | 13,03 s bis 13,69 s (≈ 0,65 s) |

- Wortmarke Plymouth ↔ Boot-Bild des Logins: Lage der Tinte gleich
  (859–1059 × 524–555), größter Unterschied je Pixel 1 Graustufe (vorher
  mit `generate.sh`: N und I je 1 px versetzt, Ende des E 1 px).
- Das Bild in reiner niri-Grundfarbe zwischen Plymouth und Login war in
  dieser Folge nicht zu sehen (kürzer als der Abstand der Aufnahme oder
  diesmal ausgeblieben); früher gemessen: unter 100 ms.
- Abmelden → heller Login: nicht gemessen (in der VM haben beide Benutzer
  den dunklen Modus, und abmelden durfte ich nicht).

## Bildschirmfoto-Werkzeug (20.12.2026, VM 1920×1080, Release-Build, nur in der VM gesehen)

| Wert | Messung |
|---|---|
| Speicher bei offenem Werkzeug (RSS / Spitze) | 68 MB / 69 MB |
| Speicher danach, solange die Zwischenablage angeboten wird | 12 MB |
| CPU für Start, Einfrieren, Auswahl ziehen (utime+stime) | 0,15 s |
| Aufwachen des offenen Werkzeugs ohne Eingabe (10 s) | 0 |
| Aufwachen der Shell ohne Aufnahme (30 s) | 2 (Minute der Uhr) |
| Video 1920×1080 mit Ton, 1,8 s | 51 Bilder (30 fps), AAC 2 Kanäle |

Der Speicher bei offenem Werkzeug sind vor allem die eingefrorenen Bilder
(ohne und mit Zeiger, beide mit Schleier, das verwischte Bild für das Glas)
zu je 8 MB. Renderzeiten pro Bild sind nicht gemessen.

## Abnahme mit echten Programmen (20.12.2026, VM 1920×1080, Release-Build, nur in der VM gesehen)

| Wert | Messung |
|---|---|
| Shell-CPU im Leerlauf, 60 s, 7 Programme offen (Firefox, Thunar mit 2 Fenstern, Papers, Loupe, FeatherPad, qBittorrent, kitty) | 1 Tick (10 ms) = 0,02 % |
| Shell-Speicher dabei (RSS / davon anonym), Hauptprozess | 32,7 MB / 5,5 MB |
| Shell-Speicher Aufpasserprozess (RSS) | 7,4 MB |
| niri dabei, 60 s | 59 Ticks ≈ 1 % (Software-Zeichnung der VM) |
| Shell-CPU bei mpv im Vollbild mit Video, 30 s | 0 Ticks |
| Shell-CPU bei Firefox-Video im Vollbild, 20 s | 0 Ticks |
| Leerlaufsperre (`swayidle` Probe, 8 s) bei laufendem Video im Vollbild (mpv 30 s, Firefox 20 s) | nicht ausgelöst |
| dieselbe Probe bei angehaltenem mpv | nach 8 s ausgelöst |
| Fenster nach `kill -9` der Shell | 8 von 8 bleiben; Neustart der Shell: qBittorrent-Symbol meldet sich in 0,01 s neu an |

Der Speicher des Hauptprozesses ist vor allem geteilter Speicher
(Schrift, Bibliotheken, Puffer der Flächen); anonym sind 5,5 MB.

## Update-Dienst `niwoe-pkgd` (20.12.2026, VM 1920×1080, Release-Build)

| Wert | Messung |
|---|---|
| Codezeilen Dienst (`crates/niwoe-pkgd/src`, mit Tests) | 3646, davon Tests 740 in eigenen Dateien |
| Codezeilen Shell (Client, Texte, Seite, Bausteine, Seitentests) | 1593 |
| Programmgröße (Release, Void) | 6,1 MB |
| Direkte Abhängigkeiten | `libc`, `tokio`, `tracing`, `tracing-subscriber`, `zbus` – alle schon im Workspace |
| Crates im Baum (normal) | 82 |
| Speicher während Suchen, Installieren, Update (RSS / Spitze) | 6,3 MB / 6,3 MB |
| Speicher im Leerlauf | 0 – der Dienst beendet sich nach 60 s |
| Suchen (`CheckUpdates`, Quellen aktuell) | 0,8 s |

Gemessen über `/proc/<pid>/status` alle 0,25 s während der Aufträge.


## Volles Systemupdate über die Seite „Updates“ (20.12.2026, VM 1920×1080, Release-Build, nur in der VM gesehen)

Ein Lauf: `glib` 2.88.3_2 → 2.88.3_3 und `linux6.18` 6.18.68_1 →
6.18.69_1 (178 MB Download, 195 MB auf der Platte). Zeiten aus den
D-Bus-Signalen (`dbus-monitor` als root), Speicher und CPU aus
`/proc/<pid>/stat` und `status` einmal pro Sekunde.

| Wert | Messung |
|---|---|
| Klick „Alle aktualisieren“ → polkit-Dialog | unter 1 s |
| Passwort bestätigt → `Finished` | 12,3 s |
| davon Quellen + Plan | 0,3 s |
| davon Download (178 MB, 58 MB/s) | 3,4 s |
| davon Entpacken, Konfigurieren, dracut, GRUB | 8,5 s (dracut allein 7,5 s) |
| `niwoe-pkgd` während des Laufs | 0,1 % CPU, 6,2 MiB RSS |
| `xbps-install` (Spitze) | 76 MiB RSS |
| Shell (Hauptprozess) während des Laufs | 7,3 % CPU eines Kerns, 71 MiB RSS (Protokoll offen, Balken) |
| niri während des Laufs | 4,6 % CPU |
| Klick „Bestätigen“ (Neu starten) → Login sichtbar | etwa 11 s (Splash, Firmware 2 s, Plymouth 3 s) |

## Sicherheitsfixes des Update-Dienstes in der VM (21.12.2026, VM 1920×1080, Release-Build, nur in der VM gesehen)

Gemessen mit Zeitstempeln aus Skripten über ssh (`date +%T.%N`) und den
D-Bus-Signalen (`dbus-monitor` als root). Download während des
Abbruch-Tests absichtlich gedrosselt (`tc`-Policer 20 Mbit/s am Eingang,
danach entfernt).

| Wert | Messung |
|---|---|
| `kill -9` des Dienstes während der Transaktion (`ngtcp2`) → Ende von `xbps-install` | 0,16 s; `xbps.out` wuchs danach von 0 auf 765 Byte, Paket `ii`, `xbps-pkgdb -a` ohne Befund |
| letzter Aufruf → Busname frei und Prozess beendet (Leerlauf) | 60,15 s (Abtastung 0,2 s) |
| neuer Aufruf nach dem Ende → Antwort aus neuer Instanz | 0,02 s |
| Beginn der Reparatur (`xbps-reconfigure -a`, ein `uu`-Paket) → Beginn der Transaktion (Pakete schon im Cache) | 0,4 s |
| Programmgröße `niwoe-pkgd` (Paket, Voids Rust mit `cargo-auditable`) | 4,2 MB (Handbau mit rustup: 6,2 MB) |

## Neue Marke und Hintergrundbilder (21.12.2026, offscreen, nicht in der VM gesehen)

**Zeichnung gegen die SVG-Originale** (`assets/brand`,
`cargo test -p niwoe-shell --test brand_svg -- --nocapture`): Wortmarke,
Zeichen und 16-px-Zeichen in beiden Modi, je drei bis vier Breiten (16 bis
636 px), gegen resvg 0.45: größte Abweichung 0/255 in jedem Kanal, also
pixelgleich (der Kreis wird wie in usvg aus vier kubischen Bögen gebaut;
mit tiny-skias eigenem Kreis waren es bis 64/255 am Ring). Gegen librsvg
2.63 (Cairo, unabhängiger Renderer): RMSE 0,8–1,9 %, nur an den
geglätteten Kanten.

**Hintergrundbilder**: `NIWOE_Wallpaper_{hell,dunkel}.svg` aus dem Ordner
und aus dem Zip (`1_Wallpaper_aktuell`) ergeben dieselben Pixel (RMSE 0);
gegen die Vorschau mit Ring 1,5 % (hell) bzw. 1,9 % (dunkel) RMSE, gegen
die alte Fassung mit Chip 3,5 % bzw. 4,4 %. PNG 3840 × 2400 RGB: hell
5,0 MB, dunkel 3,1 MB (vorher Quompass 7,1 / 6,3 MB).

**Kontrast über den neuen Standardbildern**
(`cargo test --release -p niwoe-scene --test default_wallpapers --
--ignored --nocapture`; Glas mit `glass_alpha`, kleinster Wert über alle
Tönungen in Ruhe, unter dem Zeiger und gedrückt und über das dunkelste und
hellste Graufeld; Sperre und Login über dem weichgezeichneten Bild mit
Schleier). 1920 × 1080, in Klammern 1366 × 768 wo anders:

| Fläche | dunkel | hell |
|---|---|---|
| Leiste: Graufelder / Deckung | 9–33 / 199 | 185–226 / 150 |
| Leiste: Text / gedämpft | 10,95 / 7,88 | 10,62 / 7,35 |
| Karten (ganzes Bild): Graufelder | 8–174 (8–144) | 113–247 (122–246) |
| Karten: Text / gedämpft | 6,80 / 4,89 (7,50 / 5,39) | 7,63 / 5,28 (7,99 / 5,53) |
| Sperre/Login: Uhr und Datum | 9,17 (10,66) | 12,41 (13,80) |
| Sperr-/Login-Karte: gedämpft (Deckung) | 7,13 (199) | 8,14 (150) |
| Fußzeilen-Pillen: Text | 10,53 | 11,42 |
| Login: Buchstaben der Wortmarke | 16,06 | 11,08 |
| Login: Ring / grüner Balken (Markenfarben) | 8,86 / 9,95 | 2,43 / 1,90 |
| Hub-Schaltfläche: Buchstabenfarbe / Ring / grüner Balken | 14,72 / 8,13 / 9,12 | 9,23 / 2,03 / 1,59 |
| Hub-Schaltfläche offen (einfarbig in Buchstabenfarbe auf dem Akzentkissen) | 9,88 | 7,08 |
| zum Vergleich offen in Markenfarben: Ring / grüner Balken | 5,45 / 6,12 | 1,56 / 1,22 |

Alle Texte halten 4,5:1. Ring und grüner Balken sind die Markenfarben des
Nutzers und im hellen Modus schwach (Logo, keine Schrift; die dunklen
Balken tragen das Zeichen).

Bei dieser Messung gefunden und behoben: `niwoe_scene::backdrop::grey_level`
nahm die Luma 0..255 von `relative_luminance` als WCAG-Luminanz, jede
Fläche hinter Sperre, Login und Bildschirmfoto-Werkzeug galt als Grau 255.
Vorher deckte die Sperrkarte im dunklen Modus mit 226 statt 199, im hellen
Modus über dunklen Stellen eines eigenen Bilds zu dünn.

## Store „Programme“ (21.12.2026, VM 1920×1080, Release-Build, nur in der VM gesehen)

| Wert | Messung |
|---|---|
| Shell-CPU im Leerlauf, 60 s, Store offen (Entdecken, Zeiger still) | 0 Ticks |
| Shell-CPU im Leerlauf, 60 s, Store und Hub zu | 0 Ticks |
| Shell-Speicher Store offen (RSS / anonym), Hauptprozess | 58,0 MB / 15,7 MB |
| Shell-Speicher Store zu, Katalog und Paketliste geladen | 31,6 MB / 5,5 MB (vorher ohne Store 32,7 / 5,5) |
| gnome-mines installieren (612 kB, 2 Abhängigkeiten), Passwort → „Installiert“ | ≈ 1,5 s |
| Katalog | 115 Programme, 8 Kategorien |
| Paketlesen ohne Root (aus dem Plan) | `-Rs` mit Filter 0,14 s, `-o *.desktop` 0,6 s, Detail 0,1 + 0,12 s |

### Zweite Runde: Katalog mit Symbolen und Texten (21.12.2026, VM, Release-Build)

| Wert | Messung |
|---|---|
| Katalogdaten in der VM | `details.tsv` 97 Zeilen, 113 Symbole (83 SVG, 30 PNG), 3,1 MB |
| Shell-CPU im Leerlauf, 60 s, Store offen (Grafik, 13 Symbole), Zeiger still | 0 Ticks (zweimal gemessen) |
| Shell-Speicher Store offen, Hauptprozess (RSS / PSS anonym) | 75,9 MB / 15,4 MB |
| Shell-CPU im Leerlauf, 60 s, Store und Hub zu | 1 Tick (10 ms) |
| Shell-Speicher Store zu (RSS / PSS anonym) | 34,2 MB / 5,3 MB |

RSS bei offenem Store höher als in der ersten Runde (58,0 MB): größerer
Puffer der Programmseite und die gerasterten Symbole; der anonyme Anteil
ist gleich geblieben, der Rest ist geteilter Speicher (Puffer). Nicht
gemessen: Symbole beim ersten Rastern (Dauer je Symbol).

Offscreen-Bilder aller Store-Seiten in beiden Modi und zwei Größen:
`NIWOE_STORE_PREVIEW=dir cargo test -p niwoe-shell store_view`.

## Dateidialog-Portal `xdg-desktop-portal-niwoe` (21.12.2026, VM 1920×1080, Release-Build, nur in der VM gesehen)

Schritt 3: Fenster mit Platzhalter-Inhalt.

| Wert | Messung |
|---|---|
| RSS frisch aktiviert, noch kein Dialog | 7,0 MB |
| RSS mit offenem Dialog (1200×820, zwei Puffer) | 24,1 MB |
| RSS nach dem Schließen (Wayland-Verbindung und Schrift bleiben) | 16,4 MB |
| CPU im Leerlauf, Dialog offen, Zeiger still, 5 s | 0 Ticks |
| Leerlauf-Ende nach dem letzten Aufruf | 60 s (Log: „idle, exiting“) |
| Threads | 3 |

Nicht gemessen: Zeit bis zum ersten Bild, CPU-Leerlauf über 60 s.

Schritt 4: Ansicht „Öffnen“ (Liste, Raster, Orte, Filter).

| Wert | Messung |
|---|---|
| RSS, Ordner `/usr/share/icons/Papirus/64x64/apps` (8321 SVG) im Raster offen | 33,8 MB |
| dasselbe als Liste, ans Ende gesprungen | 35,0 MB |
| RSS nach dem Schließen | 24,9 MB (Spitze 34,3 MB) |
| RSS bei einem kleinen Ordner, nach dem Schließen | 20,5 MB |
| CPU im Leerlauf, großer Ordner offen, Zeiger still, 30 s | 0 Ticks |
| Leerlauf-Ende nach dem letzten Aufruf | weiterhin 60 s |
| Threads | 4 (dazu der Arbeitsfaden `portal-files`) |

Nicht gemessen: Zeit bis zur ersten Zeile beim großen Ordner (sichtbar
sofort, Zahlen der Unterordner kommen nach).

Schritt 5: Speichern, Rückfrage, Ordner wählen.

| Wert | Messung |
|---|---|
| RSS mit offenem Speichern-Dialog nach rund 15 Dialogen (Firefox, Papers, FeatherPad, Proben) | 29,7 MB |
| RSS nach dem Schließen | 22,1 MB (Spitze 29,7 MB) |
| CPU im Leerlauf, Speichern-Dialog offen, Zeiger still, 10 s | 0 Ticks |
| Threads | 4 |
| Abfrage bei niri beim Öffnen | eine (`Windows`), danach keine |

Schritte 6 und 7: Vorschau, Miniaturen, Suche.

| Wert | Messung |
|---|---|
| RSS, Raster mit 86 Bildern (56 kleine PNG/SVG, 30 Bildschirmfotos bis 1920×1080), bis zum Ende geblättert | 49,8 MB (Spitze 49,8 MB) |
| dasselbe nach dem Öffnen der großen Vorschau | 49,6 MB |
| CPU im Leerlauf, Raster mit Miniaturen offen, Zeiger still, 10 s | 0 Ticks |
| Namenssuche ohne Treffer in `/usr/share` (130 969 Einträge), Cache warm | 44–49 ms |
| dasselbe nach `drop_caches` (kalt) | 176 ms |
| Suche „notiz“ im persönlichen Ordner (144 Einträge ohne versteckte Ordner) | unter 1 ms |
| Threads | 5 (dazu `portal-preview`) |

Zeiten aus dem Log des Portals (`search done … ms=`). Nicht gemessen:
Zeit bis zur ersten Miniatur, RSS über mehrere Stunden.

Schritte 8 und 9: „Öffnen mit“ und Standard-Apps.

| Wert | Messung |
|---|---|
| Vom Öffnen des Fensters bis zur fertigen Programmliste (Log) | 15–34 ms |
| RSS mit offenem „Öffnen mit“ (PDF, Symbole geladen) | 28,1 MB (Spitze 28,1 MB) |
| RSS nach dem Schließen | 22,0 MB |
| CPU im Leerlauf, „Öffnen mit“ offen, Zeiger still, 10 s | 0 Ticks |
| Threads | 5 |
| Installieren aus dem Dialog (Xarchiver, 1 Paket) bis zur Liste mit dem neuen Programm, mit Passworteingabe per QMP | 9,1 s |

Nicht gemessen: Installation größerer Programme, RSS über mehrere Stunden.

Schritt 10: Abnahme (nach dem Wechsel auf `NIWOE:niri`).

| Wert | Messung |
|---|---|
| RSS mit offenem „Öffnen mit“ (XCF, drei Katalogsymbole) | 28,5 MB (Spitze seit Start 34,2 MB nach Dialogen in fünf Programmen) |
| RSS nach dem Schließen | 24,8 MB |
| CPU im Leerlauf, „Öffnen mit“ offen, Zeiger still, 10 s | 0 Ticks |
| Threads | 5 |
| Fenster „Öffnen mit“ bei 1366×768 (niris Grenze 714 px hoch) | 600×682, ganz sichtbar |

## Skalierung und zwei Monitore (22.12.2026, Wegwerf-VM, niri, zwei Ausgänge 3840×2160, Release-Build, nur in der VM gesehen)

„Vorher“ ist `a09002e`: Leiste und Hintergrund nur auf einem Monitor, alles
bei 100 % gezeichnet und vom Compositor vergrößert. Das virtio-Bild sagt
nichts über NVIDIA oder echte Monitore.

Gesehen:

| Fall | Ergebnis |
|---|---|
| 100 %, 3840×2160 und 1920×1080, Pixelvergleich vorher/nachher | Shell (nur bei 3840×2160 verglichen), Dateidialog, Passwortdialog, Login, Sperre gleich bis auf wenige Pixel am blinkenden Textcursor des Terminals; ein Rest von 15 (AE) auf der Einstellungsseite in einem von zwei Vergleichen ist nicht untersucht |
| Startbild des Logins | bei 1920×1080 gleich; ab 1800 px Höhe absichtlich doppelt so groß, damit die Wortmarke zu Plymouths `@2x`-Bild passt |
| 125, 150, 200 % | Leiste, Hub, Dateidialog, Passwortdialog, Login, Sperre; Shell-Flächen dazu bei 125 und 200 % |
| Gemischt 200/150 % und 125/200 % | beide Leisten und Hintergründe scharf, Arbeitsbereiche je Monitor, Hub auf dem geklickten, Einstellungen und Statusmenü per Tastatur auf dem fokussierten, Benachrichtigung und Lautstärke auf dem aktiven Monitor, Sperre und Login auf beiden |
| Monitor aus und wieder an, Maßstab im Betrieb gewechselt | derselbe Shell-Prozess, Leiste und Hintergrund kommen wieder |

Der Lautstärke-Test lief mit einem nachgebauten `wpctl`, ohne echten Ton.

Shell, beide Ausgänge mit gleichem Maßstab:

| Wert | vorher 100 % | nachher 100 % | vorher 200 % | nachher 200 % |
|---|---|---|---|---|
| RSS nach dem Start | 56,1 MB | 89,2 MB | 30,6 MB | 96,9 MB |
| davon eigener Speicher (RssAnon) | 3,2 MB | 3,1 MB | 3,7 MB | 4,2 MB |
| davon geteilte Bildpuffer (RssShmem) | 35,0 MB | 68,7 MB | 9,4 MB | 75,1 MB |
| RSS nach je zehnmal Hub, Statusmenü, Verlauf | 64,1 MB | 94,5 MB | 37,4 MB | 117,5 MB |
| CPU des Hauptthreads je Öffnen und Schließen: Hub | 48 ms | 39 ms | 38 ms | 64 ms |
| ebenso Statusmenü | 32 ms | 10 ms | 21 ms | 35 ms |
| ebenso Verlauf | 10 ms | 4 ms | 3 ms | 20 ms |

- Der Zuwachs sind Bildpuffer: Ein Hintergrundbild in 3840×2160 braucht
  32 MB, jetzt je Monitor eines; bei 200 % war es vorher ein Viertel davon.
- Die CPU-Zeiten sind Einzelläufe und streuen stark (derselbe Stand bei
  100 %: Statusmenü 10 und 26 ms, Verlauf 4 und 16 ms). Belastbar ist nur
  die Größenordnung. Zeit je Bild auf dem Monitor ist nicht gemessen.
- Leerlauf, zwei Monitore, 25 s und 15 s: nachher 0 CPU-Ticks und 0
  Kontextwechsel. Ohne `wpctl` in der VM waren es vorher wie nachher 2 bis 4
  Ticks und 50 Kontextwechsel in 25 s; vorher mit `wpctl` nicht gemessen.
- 125/200 %, ein Monitor aus: 86 MB, wieder an: 114 MB.

## Dateimanager, Schritt 1 (25.12.2026, Test-VM, 3840×2160 bei 200 %)

- Leerlauf, 8 s, Ordner mit 7 Dateien offen: 0 CPU-Ticks. RSS 105 MB, mit sechs
  Fotos (je 6000×4000) als Kacheln 125 MB.

## Dateimanager, Schritte 2 bis 6 (25.12.2026, Test-VM, 3840×2160 bei 200 %)

- Leerlauf, 10 s, Ordner mit 13 Einträgen offen: 0 CPU-Ticks. RSS 89 MB, davon
  eigener Speicher 29 MB, geteilte Bildpuffer 46 MB.
- Netzsuche auf dem Rechner des Nutzers: NAS nach 2,6 s gefunden.

## Shell in 0.21.0 (25.12.2026, Test-VM, veröffentlichte Pakete)

Aufbau „Kompakt“, sieben Fenster offen: Dateimanager, Bildvorschau, Musik,
Medienspieler (angehalten), Firefox, zweimal kitty. In 4K statt des Players ein
zweites Fenster des Dateimanagers, dort lief schon die Korrektur der Arbeitsflächen.

| | 1920×1080 | 3840×2160 bei 200 % |
|---|---|---|
| CPU im Leerlauf, 60 s | 0 Ticks | 0 Ticks |
| Kontextwechsel dabei | 132, ein einmaliger Schub; danach 0 in 7 s | 2 |
| RSS | 35,4 MB | 67,7 MB |
| davon eigener Speicher / Bildpuffer | 8,0 / 10,1 MB | 7,3 / 43,3 MB |

- `kill -9` auf Shell und Wächter: 7 von 7 Fenstern bleiben.
- Kaltstart, Platte verschlüsselt, 8 Kerne: Passwortfeld der Platte nach 3,0 und
  3,2 s, danach bis zur Anmeldung 5,5 s; zusammen 8,7 s ohne das Tippen. Bilder etwa
  alle 0,2 s. Die 6,8 s vom 20.12.2026 galten ohne Verschlüsselung.

## Vorschau, Text und Markdown (25.12.2026, Test-VM, 1280×800)

| | Fenster da nach | PSS | CPU bis bereit | Leerlauf, 5 s |
|---|---|---|---|---|
| Markdown mit Bild, 444 Bytes | 22 ms | 13,9 MB | 1 Tick | 0 Ticks |
| Rust, 531 Zeilen | 22 ms | 12,2 MB | 1 Tick | 0 Ticks |
| Text, 600.000 Zeilen, 40 MB | 23 ms | 89,8 MB | 7 Ticks | 0 Ticks |

Fenster da: vom Start, bis niri es nennt, in Schritten von 10 ms abgefragt; der
Inhalt einer großen Datei kommt danach. Je eine Messung.

## Vorschau, PDF (25.12.2026, Test-VM, 1280×800)

Je eine Messung; Fenster gefragt mit `niri msg windows`, Speicher als PSS nach 4 s.

| Datei | Fenster nach | PSS | Takte bis bereit | Takte in 5 s Ruhe |
|---|---|---|---|---|
| 2 Seiten, 1,3 kB | 25 ms | 16,1 MB | 2 | 0 |
| 300 Seiten, 1,4 MB | 24 ms | 27,8 MB | 11 | 0 |
| 1 leere Seite | 26 ms | 14,9 MB | 1 | 0 |

Takte ohne die Hilfsprogramme von Poppler; nach 4 s läuft keines mehr.

## Vorschau, 3D (26.12.2026, Rechner des Nutzers, 16 von 32 Threads)

Nur das Zeichnen des Körpers, ohne Fenster: `NIWOE_PREVIEW_SPEED=1 cargo test --release
-p niwoe-preview speed -- --nocapture`. Mittlerer Wert aus neun Bildern.

| Dreiecke | aufbereitet in | 1440×1320, bewegt | 1440×1320, geglättet | 3840×2160, bewegt |
|---|---|---|---|---|
| 40.000 | 9 ms | 5 ms | 31 ms | 15 ms |
| 1.000.000 | 144 ms | 15 ms | 44 ms | 33 ms |
| 1.960.000 | 290 ms | 19 ms | 50 ms | 32 ms |
| 4.840.000 | 770 ms | 30 ms | 74 ms | 54 ms |

Dauert ein bewegtes Bild länger als 22 ms, wird es mit weniger Punkten gezeichnet.

## Fenster ohne Unschärfe (31.12.2026, Rechner des Nutzers, Probemodus des Kompositors)

Je drei Läufe vor und nach dem Entfernen, mit einem Terminal.

| | vorher | nachher |
|---|---|---|
| CPU, Terminal schreibt durchgehend | 10,3 % | 8,5 % |
| CPU, Fenster ziehen | 4,9 % | 4,4 % |
| CPU, Ruhe | 0,2 bis 0,5 % | 0,2 bis 0,5 % |
| Speicher | 443 MB | 440 MB |

Die Last der Grafikkarte schwankte stärker als der Unterschied; dazu lässt sich nichts sagen.

## 0.35.1 auf Arch (31.12.2026, Test-VM, 3840×2160 bei 250 %, 8 Kerne, 6 GB)

- Speicher des ganzen Systems nach der Anmeldung, ohne offene Programme (`free -m`, „used“): 732 MB.
- Leerlauf, 60 s, sieben Fenster offen: Shell 1 Tick (10 ms), Kompositor 1 Tick. RSS 118 und 229 MB.
- `kill -9` auf Shell und Wächter: 7 von 7 Fenstern bleiben.
- Start laut `systemd-analyze`: 4,8 s (Kernel 0,5, initrd 1,2, Dienste 3,1), ohne Firmware und Startmenü, Platte
  unverschlüsselt. Nicht mit den 8,7 s vom 25.12.2026 vergleichbar, die verschlüsselt und nach Bildern gemessen sind.
