# Programme aus Flathub

Stand: 30.12.2026. Vorgabe des Nutzers: Flatpak ergänzt, was Arch nicht hat.
Arch bleibt die erste Wahl; Flathub gibt es nur nach Zustimmung im Store und
gekennzeichnet (CLAUDE.md, Regel 7).

## Entscheidungen

- **Aus, bis man es einschaltet** (Store → Flathub). Eingeschaltet heißt: Die
  Quelle `flathub` steht im flatpak des Benutzers. Eine eigene Einstellung
  gibt es nicht.
- **Je Benutzer, ohne root.** Die Shell startet `flatpak --user` selbst;
  `niwoe-pkgd` bleibt allein für pacman da. Kein Passwort, kein Eingriff ins
  System, kein Snapshot. Programme liegen in `~/.local/share/flatpak`, ihre
  Daten in `~/.var/app`. Ein zurückgesetzter Snapshot ändert daran nichts.
- **Adresse und Schlüssel** kommen aus unserem Paket
  (`/usr/share/niwoe/flathub.flatpakrepo`), nicht aus dem Netz. Der
  Schlüssel (6E5C 05D9 79C7 6DAF 93C0 8135 4184 DD4D 907A 7CAE) läuft am
  14.06.2027 ab; vorher die Datei erneuern.
- **Arch zuerst:** Hat der Store ein Programm von Arch, fehlt das von Flathub.
  In Kategorien und Suche stehen Flathubs Programme dahinter, mit „Flathub ·“
  vor der Beschreibung. Hat Arch nur ein Paket gleichen Namens außerhalb des
  Katalogs, nennt es die Seite („Auch in Arch“).
- **Rechte vor dem Installieren:** Listen und Hub bieten nur „Ansehen“. Die
  Seite nennt, worauf das Programm zugreifen darf, und sagt es, wenn die
  Abschottung kaum etwas bringt. Solange das nicht bekannt ist, lässt es sich
  nicht installieren.
- **Updates** stehen auf derselben Seite; „Alle aktualisieren“ macht erst Arch,
  dann Flathub.
- Ausschalten geht erst, wenn nichts mehr aus Flathub installiert ist, sonst
  blieben Programme ohne Updates zurück.

## Aufbau

- `niwoe-catalog::flathub` liest Flathubs AppStream-Katalog (54 MB XML) als
  Strom, 3479 Programme in 0,13 s; im Speicher bleibt nur, was die Listen
  brauchen. `niwoe-catalog::flatpak` liest Fortschritt, Größen und Rechte.
- `niwoe-shell::flathub` startet flatpak in Threads; Läufe (`flathub/run.rs`)
  an einem eigenen Pseudoterminal, weil flatpak seinen Fortschritt nur dort
  meldet. Anzeige über dieselbe `updates::View` wie der Paketdienst.
- `niwoe-session` nimmt die Export-Ordner von flatpak in `XDG_DATA_DIRS` auf.
