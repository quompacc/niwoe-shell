# Übergabe: Eigener Desktop auf niri und Void Linux

> Nur noch Verlauf: NIWOE läuft seit dem 31.12.2026 auf Arch mit systemd. Was
> jetzt gilt, steht in `docs/STAND.md` und `CLAUDE.md`.

Stand: 18.12.2026. Empfänger: Claude Code auf dem Entwicklungsrechner.
Quelle: `quompacc/niwoe-desktop`, Commit `9e3431c` (Branch `main`).
Übernommen wurde auf Entscheidung des Nutzers `9e5b035` (Branch `codex/niwoe-p00`),
siehe `docs/HERKUNFT.md`.

Diese Datei ersetzt für das neue Repo alle älteren NIWOE-Pläne. Bei Widersprüchen
gilt: ausdrückliche Anweisung des Nutzers, dann diese Datei, dann alte Dokumente.

## 1. Ziel

Ein schlanker, durchgestalteter Desktop aus einem Guss: Boot-Animation, Login,
Desktop, Einstellungen und Sperrbildschirm wirken wie ein Produkt. Später wird
daraus eine eigene Distribution auf Void-Basis mit grafischem Installer.

- **Compositor:** seit 29.12.2026 der eigene (Repo `niwoe-compositor`), niri aus den Void-Paketen bleibt als Rückfall.
  Diese Datei beschreibt sonst den Stand davor. Damals: niri, unverändert aus den Void-Paketen
- **Desktop-Shell:** aus NIWOE übernommen, in Rust
- **Unterbau:** Void Linux, glibc, x86_64, runit, elogind
- **Reihenfolge:** erst der Desktop auf normalem Void in einer VM, dann die Distribution

## 2. Feste Entscheidungen

| Thema | Entscheidung |
|---|---|
| Eigener Compositor | Überholt (28.12.2026: vom Nutzer bestellt). Damals: entfällt, niri ersetzt ihn. Kein niri-Fork ohne zwingenden Grund. |
| Raumkonzept (Räume, Loge) | Entfällt ersatzlos. Es gibt nur normale niri-Arbeitsbereiche. |
| BSD-Unterstützung | Entfällt. Nur Linux. |
| Noctalia, Ryoku, DMS | Keine Basis. Ansehen erlaubt, Code nur nach Rückfrage übernehmen. |
| Prozesse | Ein Repo, ein Design, eine Version, aber getrennte Prozesse. Ein Absturz der Shell darf keine Fenster schließen. |
| Schlankheit | Kein Pluginsystem, keine austauschbaren Leistenstile, kein zweiter Compositor. Optik wird dafür nicht geopfert. |
| Paketierung | Alles wird als XBPS-Paket gebaut, keine Installationsskripte. |
| Paketquellen | Nur offizielle Void-Repos und unser eigenes signiertes Repo. |
| Installer | Calamares, erst in der Distro-Phase. Nie selbst partitionieren. |

| Name | Produktname **NIWOE**. Das neue Repo heißt `niwoe-shell`. Alle Crates behalten das Präfix `niwoe-`. |
| Repos | `niwoe-desktop` bleibt unverändert als Archiv. ISO, Installer und Distribution (Phase 6) kommen später in ein eigenes Repo `niwoe-os`. |

Noch offen, beim Nutzer erfragen: **VM-Software**.

## 3. Geprüfte Fakten

- `niwoe-shell` und `niwoe-lock` bauen als Release ohne Compositor und ohne Smithay.
- `niwoe-shell` läuft in einem fremden Compositor (geprüft in sway, headless, mit
  Software-Rendering): Leiste und Hub erscheinen, der eigene IPC-Socket darf fehlen.
  **Unter niri wurde sie noch nicht gestartet.**
- Speicher dabei: rund 82 MB RSS kurz nach dem Start. Das ist der Ausgangswert.
- Die Tests von `niwoe-tokens`, `niwoe-ui`, `niwoe-config` und `niwoe-ipc` sind grün.
  Die Tests von Shell, Lock und Polkit wurden nicht ausgeführt.
- Die Beispielkonfiguration in Abschnitt 7 wird vom Parser aus niri 26.04 akzeptiert.
- Ohne Compositor fehlt das **Hintergrundbild**, denn bisher zeichnet es der Compositor.
- Beim Bauen werden unter anderem libclang, wayland, xkbcommon, freetype und PAM benötigt.

## 4. Was ins neue Repo kommt

### Übernehmen

| Crate | Zeilen | Aufgabe im neuen Repo |
|---|---|---|
| `niwoe-shell` | 42.200 | Leiste, Hub, Einstellungen, Schnelleinstellungen, Benachrichtigungen, Tray |
| `niwoe-config` | 4.900 | Konfiguration lesen und schreiben |
| `niwoe-ui` | 3.200 | gemeinsame UI-Bausteine |
| `niwoe-polkit` | 1.800 | Passwortabfrage |
| `niwoe-lock` | 1.800 | Sperrbildschirm |
| `niwoe-ipc` | 1.600 | nur die weiterhin nötigen Datentypen |
| `niwoe-tokens` | 1.300 | einzige Quelle für Farben, Radien, Abstände |
| `niwoe-app-catalog` | 500 | installierte Programme |
| `niwoe-freetype` | 200 | Schriftdarstellung |

Zeilen ohne Leer- und Kommentarzeilen, gerundet. Dazu kommen `LICENSE` (GPL-3),
`rust-toolchain.toml`, `themes/dark`, `assets/wallpapers`, benötigte Schriften samt
Lizenzen und die Guard-Tests.

### Nicht übernehmen

- `niwoe-compositor`, `niwoe-wm`, `niwoe-xwayland-drm-bridge`, das Root-Programm in `src/`
- `third_party/smithay`
- `niwoe-login`, `niwoe-boot-common`, `niwoe-compass-render`: Der Login übergibt die
  Grafikkarte direkt an den alten Compositor. Das kann niri nicht.
- `niwoe-portal`: hängt am Screenshot-Weg des alten Compositors
- `themes/light`, alle BSD-Dateien, `docs/phase-reports`, Logs, alte Pläne und Audits
- Hostnamen, IP-Adressen und Benutzernamen aus alten Dokumenten

### Räume ausbauen

In diesen Bereichen der Shell steckt das Raumkonzept:

- **Löschen:** `room_editor*`, `room_management_view/` (vorher die Seitenleiste des
  Control Centers herauslösen, siehe unten), `panel_view/rooms.rs`,
  `wayland/state/rooms.rs`, `wayland/state/room_form.rs`, `wayland/layout_restore*`,
  `wayland/handlers/keyboard/room_navigation.rs`, `hub_view/rooms.rs`
- **Löschen in Config und IPC:** `rooms*`, `layouts*`, `room_preferences.rs`
- **Umbauen:** `hub_view*`, `hub_state*`, `wayland/hub.rs`, `workspaces*`,
  `panel_view/layout.rs`, `wayland/render/launcher.rs`,
  `wayland/handlers/pointer/launcher.rs`, `wayland/state/ipc_events.rs`
- **Ersteinrichtung (`first_run*`):** zunächst entfernen, später ohne Räume neu

Vorsicht: Die Oberfläche der Einstellungen teilt sich Rahmen und Seitenleiste mit der
Raumverwaltung. Erst den gemeinsamen Teil in ein neutrales Modul verschieben, testen
und committen, danach löschen. Die Einstellungs-App ist dem Nutzer am wichtigsten und
darf dabei nicht kaputtgehen.

## 5. Zielarchitektur

```text
greetd ─ Login-Oberfläche
   └─ niri --session
        ├─ niwoe-shell   Leiste, Hub, Einstellungen, Hintergrund, Benachrichtigungen
        ├─ niwoe-polkit  Passwortabfrage
        ├─ niwoe-lock    nur bei Bedarf
        └─ Programme
```

Neue Crates:

- **`niwoe-niri`**: einzige Stelle, die niri kennt. Nutzt `niri-ipc` mit exakter
  Version passend zum Void-Paket (`=26.4.0` für niri 26.04), weil die Schnittstelle
  nicht stabil ist.
- **`niwoe-ctl`**: kleines Kommandozeilenprogramm. niri-Tastenkürzel rufen es auf, es
  spricht mit der Shell über `$XDG_RUNTIME_DIR/niwoe/shell.sock`.

### Ersatz für die alten Compositor-Befehle

| Bisher | Neu |
|---|---|
| `SwitchWorkspace`, `FocusWindow` | `niwoe-niri` sendet niri-Aktionen |
| `WindowSnapshot`, `WorkspaceChanged` usw. | niri-Ereignisstrom, einmal abonniert |
| `LaunchApp` | Shell startet selbst, mit sauberem Aufräumen beendeter Prozesse |
| `LockSession` | Shell startet `niwoe-lock` |
| `ToggleLauncher`, `ToggleQuickSettings`, `OpenSystemSettings` | `niwoe-ctl`, ausgelöst durch niri-Tastenkürzel |
| Lautstärketasten | niri-Tastenkürzel ruft `niwoe-ctl volume` auf |
| Helligkeitstasten | `niwoe-ctl brightness` stellt selbst (`brightnessctl`) und meldet es der Shell |
| `AppearanceWallpaperSet`, `ReloadConfig` | direkt in der Shell, kein Umweg |
| Hintergrundbild | Shell zeichnet es auf der Ebene `Background` |
| Leerlauf, Bildschirm aus | vorerst `swayidle`, später eigene Lösung |
| Monitore | Vorschau über niri-IPC, dauerhaft in `outputs.kdl` |
| Glaseffekt | niri-Regel für die Ebenen `niwoe-*` |
| Bildschirmfotos | die eingebaute Funktion von niri |
| Fenstervorschauen | zunächst ohne, später prüfen |
| `RequestRoomSnapshot`, `MutateRoom`, `Layout`, `FirstRun` | entfällt |

## 6. Regeln für die Arbeit

1. **Design kommt nur aus `niwoe-tokens` und `niwoe-config`.** Keine festen Farben,
   Radien oder Transparenzen im Zeichencode. Der `design_guard` bleibt grün.
   Jedes Programm holt sein ganzes Aussehen aus dieser einen Quelle, und kein
   Programm baut nach, was es schon gibt (Nutzer, 30.12.2026). `one_source` und
   `copies_guard` bleiben grün. Wo was liegt: `docs/DESIGN.md`, „Eine Designquelle“.
2. **Design laut `docs/DESIGN.md`.** Ursprünglich war das dunkelgrüne Design
   verbindlich; am 18.12.2026 hat der Nutzer stattdessen kaltes Blau in zwei Modi
   (dunkel und hell) mit Glas abgenommen. Aus `niwoe_design_manifest.md` gelten nur
   die zeitlosen Regeln: Typografie, Abstände, Kontrast, Fokus, Material. Alles zu
   Räumen, Loge und alten Mockup-Abläufen streichen.
3. **Keine Rust-Datei über 600 Zeilen.**
4. **Die Shell läuft ohne Sonderrechte.** Privilegierte Aktionen nur über polkit oder
   kleine, eng begrenzte Helfer.
5. **Ereignisgesteuert, kein Polling.** Im Leerlauf zeichnet die Shell nichts neu.
6. **Neue Abhängigkeiten** nur mit Begründung und nach Rückfrage.
7. **Kleine Commits.** Nach jeder Rust-Änderung: `cargo fmt --all -- --check`,
   `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`.
8. **Gebaut und getestet wird unter Linux.** Ein Build unter Windows ist kein Nachweis.
9. **Ehrlich berichten:** klar trennen zwischen gebaut, in der VM gesehen und auf
   echter Hardware geprüft.
10. **Das alte Repo nur lesen**, nie verändern.

## 7. niri-Konfiguration

Die Datei des Nutzers wird nie von uns umgeschrieben. Die Einstellungs-App schreibt nur
eigene Dateien im Ordner `generated/`, und zwar atomar. Vorher prüft
`niri validate -c` eine Kopie der gesamten Konfiguration.

```kdl
input {
    keyboard {
        xkb {
            layout "de"
        }
        numlock
    }
}

prefer-no-csd

spawn-at-startup "niwoe-shell"

layer-rule {
    match namespace="^niwoe-(panel|launcher|.*-popup|notification)$"
    background-effect {
        blur true
    }
}

binds {
    Mod+Space { spawn "niwoe-ctl" "hub" "toggle"; }
    Mod+Return { spawn "niwoe-ctl" "launch" "terminal"; }
    Mod+W { close-window; }
    Mod+F { fullscreen-window; }
    Mod+Left { focus-column-left; }
    Mod+Right { focus-column-right; }
    Mod+1 { focus-workspace 1; }
    Mod+Shift+1 { move-column-to-workspace 1; }
    Mod+Ctrl+L { spawn "niwoe-lock"; }
    XF86AudioRaiseVolume allow-when-locked=true { spawn "niwoe-ctl" "volume" "+5"; }
    Print { screenshot; }
}

include optional=true "generated/outputs.kdl"
include optional=true "generated/input.kdl"
```

Das ist ein Ausgangspunkt, keine vollständige Belegung. Monitorwerte und das deutsche
Layout dürfen später nicht fest in der Distribution stehen. Sie kommen dann aus der
automatischen Erkennung und dem Installer.

## 8. Phasen

Nach jeder Phase anhalten, Ergebnis zeigen und auf Freigabe warten.

### Phase 0: Neues Repo
- Neues Repo mit den Crates aus Abschnitt 4 anlegen, Herkunftscommit notieren
- Neue, kurze `README.md` und `CLAUDE.md` schreiben; diese Datei nach `docs/` legen
- CI mit Format, Clippy, Tests und Guards

**Fertig, wenn** der Workspace ohne Compositor und Smithay baut und alle Tests grün sind.

### Phase 1: Läuft in der VM
- Void (glibc, Basis-Image) installieren, 3D-Beschleunigung ist für niri Pflicht
- niri, dbus, elogind, Grafiktreiber, PipeWire, NetworkManager und Terminal einrichten;
  Paketnamen vorher mit `xbps-query -Rs` prüfen
- niri mit `niri --session` starten. Das Skript `niri-session` erwartet systemd oder
  dinit und funktioniert mit runit nicht.
- Shell unverändert starten, Probleme notieren

**Fertig, wenn** Leiste und Hub in der VM unter niri erscheinen. VM-Snapshot anlegen.

### Phase 2: Räume raus, niri rein
- Gemeinsamen Rahmen der Einstellungen herauslösen, dann Räume entfernen
- `niwoe-niri` und `niwoe-ctl` bauen, alte Befehle laut Tabelle ersetzen
- BSD-Code entfernen

**Fertig, wenn** Arbeitsbereiche, Fensterliste, Programmstart und Tastenkürzel gehen,
die Suche nach Raum-Begriffen im Code leer ist und die Shell einen Neustart von sich
selbst ohne Verlust von Fenstern übersteht.

### Phase 3: Einstellungs-App
- Hintergrundbild in der Shell zeichnen
- Seiten nacheinander fertigstellen: Anzeige, Hintergrund, Ton, Netzwerk, Bluetooth,
  Tastatur und Maus, Energie, Standardprogramme, Benutzer, Updates
- Monitoränderungen nach 15 Sekunden zurücknehmen, wenn sie nicht bestätigt werden
- Nicht verfügbare Funktionen ausblenden, nicht als toten Eintrag zeigen

**Fertig, wenn** jede sichtbare Einstellung wirkt und einen Neustart übersteht.

### Phase 4: Roter Faden
- Leiste und Hub ohne Räume neu gestalten: Suche, Programme, offene Fenster
- Sperrbildschirm testen: falsches Passwort, Monitorwechsel, Absturz. Die Sitzung muss
  in jedem Fall gesperrt bleiben.
- Login mit greetd: vorerst `tuigreet`, danach eigene Oberfläche aus `niwoe-ui`.
  `tuigreet` bleibt als Notlösung installiert.
- Einheitliche Farben, Symbole und Schriften für GTK- und Qt-Programme
- Boot-Animation, voraussichtlich mit Plymouth. Zusammenspiel mit runit erst prüfen.

### Phase 5: Pakete und echte Hardware
- XBPS-Vorlagen für alle Teile und ein Metapaket für den ganzen Desktop
- Eigenes signiertes Repo; der private Schlüssel liegt nie im Git
- **Früh auf echter Hardware mit Nvidia testen.** Void bietet `nvidia` ab Turing und
  `nvidia580` für ältere Karten. Mit zwei Monitoren, Standby und Steam prüfen.

### Phase 6: Distribution
- Findet im eigenen Repo `niwoe-os` statt, nicht in `niwoe-shell`
- ISO mit `void-mklive`, Calamares als Installer
- Btrfs-Snapshot vor jedem Update, Rückkehr über das Bootmenü
- Void-Stand als geprüften Snapshot ausliefern, nicht direkt das Rolling-Repo
- Sicherheitsupdates bekommen einen Eilweg: Unser Snapshot wird automatisch mit
  bekannten CVEs abgeglichen. Ziel für kritische Lücken: Freigabe innerhalb von
  48 Stunden, nachdem der Fix in Void erschienen ist.
- Drucken (CUPS, Ghostscript) ist ein optionales Paket, nicht Teil der
  Grundinstallation. Die Druckerfreigabe ist ausgeschaltet.
- Erst veröffentlichen, wenn der Nutzer das System einige Monate selbst benutzt hat

## 9. Hinweise zu Void

- runit kennt keine Abhängigkeiten. Dienste müssen selbst auf dbus und elogind warten.
- greetd läuft dort unter dem Benutzer `_greeter`. `agetty-tty1` muss aus sein, wenn
  greetd VT 1 nutzt. `seatd` bleibt aus, weil elogind den Seat verwaltet.
- Anpassen: `systemctl` in `niwoe-shell/src/main.rs` und `apt` in
  `niwoe-shell/src/updates.rs`.
- Die Update-Seite soll Updates zunächst nur anzeigen. Installiert wird später über
  einen kleinen Helfer mit polkit, der vorher einen Snapshot anlegt.

## 10. Messwerte für „schlank“

Pro Phase messen und im Bericht nennen:

- Codezeilen ohne Tests. Ziel: unter 45.000 für den gesamten Desktop.
- Speicher der Shell im Leerlauf. Ausgangswert 82 MB, Ziel unter 60 MB.
- CPU im Leerlauf. Ziel: praktisch 0 %, kein Neuzeichnen ohne Anlass.
- Anzahl der Crate-Abhängigkeiten. Sie darf nicht unbemerkt wachsen.

Die Ziele sind Vorschläge. Sind sie unrealistisch, mit Messwerten begründen.

## 11. Erste Aufgabe

1. Diese Datei vollständig lesen, dann das alte Repo nur lesend ansehen.
2. Abschnitt 4 gegen den tatsächlichen Code prüfen und Abweichungen nennen.
3. Den Nutzer nach Projektname und VM-Software fragen.
4. Einen kurzen Plan nur für Phase 0 vorlegen und auf Freigabe warten.
