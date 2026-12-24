# niri-Konfiguration von NIWOE

Zwei Dateien für niri 26.04 aus den Void-Paketen:

| Datei | Wohin | Wofür |
|---|---|---|
| `config.kdl` | `/etc/niwoe/niri/config.kdl` | Vorlage für die Sitzung des Benutzers |
| `greeter.kdl` | `/etc/niwoe/niri/greeter.kdl` | niri für den Login unter greetd |

Ausliefern wird beides später `niwoe-os`. Der Sitzungsstart liegt in
`system/session/niwoe-session` (Ziel `/usr/bin/niwoe-session`).

## Sitzung: `config.kdl` (Vorschlag)

- `/etc/niwoe/niri/config.kdl` ist eine Vorlage. Beim ersten Start einer
  NIWOE-Sitzung kopiert `niwoe-session` sie nach
  `~/.config/niri/config.kdl`, aber nur, wenn dort weder Datei noch Link
  liegt. Eine vorhandene Benutzerdatei wird nie überschrieben, auch nicht
  bei einem Update der Vorlage.
- Was die Shell einstellt, steht nicht in dieser Datei, sondern in
  `~/.config/niri/generated/{appearance,outputs,input,cursor,environment,workspaces}.kdl`.
  Die Vorlage bindet sie am Ende mit `include optional=true` ein, damit
  sie gewinnen. Neue Namen in `generated/` (siehe
  `crates/niwoe-shell/src/niri_settings.rs`) brauchen hier eine weitere
  Zeile; die Shell warnt im Log, wenn ein Include fehlt.
- `local.kdl` neben der `config.kdl` ist für Besonderheiten eines Rechners
  (in der Test-VM der feste Modus 1920×1080). Sie wird nicht ausgeliefert.
- Folge der Kopie: Eine neue Vorlage erreicht bestehende Benutzer nicht von
  selbst. Offen ist, ob `niwoe-os` bei einem Update die alte Vorlage mit der
  Benutzerdatei vergleicht und nur eine unveränderte Datei ersetzt.

Inhalt in Kürze:

- Glas: Die Shell fordert die Unschärfe selbst an (`ext-background-effect-v1`,
  nur für ihre runden Flächen). Eine `background-effect`-Regel für die
  Ebenen `niwoe-*` wäre doppelt und würde das ganze Rechteck weichzeichnen;
  die Vorlage schaltet für diese Ebenen nur den Schatten ab.
- Schatten: Die Vorlage schaltet niris Fensterschatten ein (dunkle
  Rückfallwerte); Größe und Deckkraft je Modus, für schwebende Fenster den
  größeren der Karten, schreibt die Shell nach `generated/appearance.kdl`.
  Nur außerhalb des Fensters (`draw-behind-window false`). Schwebende
  Fenster bekommen dazu eine feine Kante (`border` 1 px, Farben je Modus
  ebenfalls in `generated/appearance.kdl`).
- Terminal als Glas: Eine Regel für `app-id="^kitty$"` schaltet die
  Unschärfe dahinter ein und `draw-border-with-background` aus; schwebend
  ohne xray, damit das Glas die Fenster darunter zeigt. Wie dünn
  inaktive kitty-Fenster werden (`opacity`, je Modus), schreibt die Shell
  nach `generated/appearance.kdl`.
- Fenster: Lücken 16, Ecken 12 (`Radius::lg`), Fokusrahmen 2 px im Akzent
  des aktiven Modus, kein Rand, kein Schatten, `prefer-no-csd`. Die Farbe
  schreibt die Shell beim Start und bei jedem Wechsel des Designs nach
  `generated/appearance.kdl` (nur `layout { focus-ring { active-color …;
  inactive-color … } }`, die Breite bleibt hier). niri mischt `layout` aus
  allen Dateien, spätere Werte gewinnen; der dunkle Akzent `#6ea8ff` in
  der Vorlage gilt nur, solange die Datei fehlt.
- Start: PipeWire, `niwoe-shell` und `niwoe-polkit-agent`. Ihre Ausgaben
  gehen nach `~/.local/state/niwoe/` (`shell.log`, `polkit.log`), das Log
  von niri selbst schreibt `niwoe-session` nach `niri.log` daneben.
- niris eigene Kürzel-Übersicht ist aus und hat kein Kürzel mehr.

## Tastenkürzel

Jedes Kürzel hat einen deutschen `hotkey-overlay-title`; den liest die
geplante Hub-Seite „Tastenkürzel“. Schema: `Super` wählt, `Super+Strg`
schiebt das Fenster, `Super+Umschalt` arbeitet mit Bildschirmen.

| Gruppe | Kürzel |
|---|---|
| Hub und Leiste | Super+Leertaste Hub, Alt+Leertaste Suche, Super+S oder Super+N Seitenleiste, Super+I Einstellungen |
| Programme | Super+Eingabe Terminal, Super+B Browser, Super+E Dateien (über `niwoe-ctl launch`, also die Standardprogramme) |
| Fenster | Super+Q schließen, Super+Pfeile wählen, Super+Strg+Pfeile schieben, Super+Pos1/Ende, Super+Komma/Punkt (Spalte), Super+W Reiter, Super+R Breite, Super+Minus/Plus, Super+F maximieren, Super+Umschalt+F Vollbild, Super+C zentrieren, Super+V schwebend, Alt+Tab und Alt+Umschalt+Tab Fensterwechsel |
| Arbeitsbereiche | Super+O Übersicht, Super+1…9, Super+Strg+1…9, Super+Bild auf/ab, Super+Mausrad |
| Bildschirme | Super+Umschalt+Pfeile, Super+Umschalt+Strg+Pfeile, Super+Umschalt+P aus |
| System | Super+L sperren, Druck (Bereich, mit Strg der Bildschirm, mit Alt das Fenster), Ton-, Helligkeits- und Medientasten, Super+Esc Kürzel freigeben, Strg+Alt+Entf Notausgang |

Gegenüber der Konfiguration, die in der VM gewachsen war (niri-Vorlage):

- Weg sind die Vim-Kürzel (H/J/K/L, U/I), damit Super+L sperren und
  Super+I die Einstellungen öffnen kann, sowie Kürzel für Programme, die
  NIWOE nicht hat (fuzzel, swaylock, orca), und Super+Umschalt+/ (niris
  Kürzel-Übersicht).
- Super+Umschalt+E (Abmelden mit niris englischer Rückfrage) ist weg;
  Abmelden geht über das Startmenü oder das Sitzungsmenü. Strg+Alt+Entf bleibt als Notausgang,
  falls die Shell nicht mehr antwortet; dann fragt niri auf Englisch.
- Helligkeit braucht `brightnessctl`, Medientasten `playerctl`
  (Laufzeitabhängigkeiten, beide aus den Void-Repos; `niwoe-os` muss sie
  mitinstallieren). Ohne die Pakete tun die Tasten nichts. In der VM
  installiert (20.12.2026); dort gibt es aber weder Hintergrundbeleuchtung
  noch einen Player, die Wirkung der Tasten zeigt erst echte Hardware.
  Ob `brightnessctl` als Benutzer schreiben darf (über elogind oder die
  Gruppe `video`), ist ebenfalls dort zu prüfen.
- Super+Enter startet das Terminal: `$TERMINAL`, sonst `kitty`. kitty ist
  das Standard-Terminal (Nutzer, 20.12.2026); foot gehört nicht mehr dazu.
  Fehlt kitty (und ist `$TERMINAL` nicht gesetzt), zeigt die Shell eine
  Meldung „Kein Terminal“ statt still nichts zu tun. kitty (0.48) und `nerd-fonts-symbols-ttf` (Symbole im Prompt)
  sind Laufzeitabhängigkeiten der Sitzung; die Schrift ist DejaVu Sans
  Mono (`dejavu-fonts-ttf`). Die Vorlage `system/kitty/kitty.conf` gehört nach
  `/etc/niwoe/kitty/kitty.conf`; `niwoe-session` kopiert sie nur, wenn der
  Benutzer keine `~/.config/kitty/kitty.conf` hat. Die Farben schreibt die
  Shell nach `~/.config/kitty/niwoe-theme.conf` (nur wenn die Datei fehlt
  oder von NIWOE ist), dazu Tönung und Deckung der Karten als Hintergrund
  (neu bei jedem Wechsel von Bild oder Modus), und schickt
  laufenden kitty-Fenstern `SIGUSR1`.

## Portale: `system/xdg-desktop-portal/niri-portals.conf`

Ziel `/etc/xdg-desktop-portal/niri-portals.conf`; sie gewinnt über niris
eigene Datei in `/usr/share/xdg-desktop-portal/`. Die Sitzung heißt
`XDG_CURRENT_DESKTOP=NIWOE:niri` (`generated/environment.kdl`, von der
Shell geschrieben); das Frontend sucht zuerst `niwoe-portals.conf`, die es
nicht gibt, und nimmt dann diese Datei. Wie bei niri kommen
Bildschirmfreigabe, Bildschirmfotos und Einstellungen aus
`xdg-desktop-portal-gnome`, das Übrige aus `xdg-desktop-portal-gtk`. Anders
als bei niri kommt der Dateidialog aus dem GTK-Backend: Das GNOME-Backend
reicht Dateidialoge an Nautilus weiter, das NIWOE nicht mitbringt; ohne
Nautilus erscheinen „Öffnen“ und „Speichern“ in GTK-4-Programmen (Papers,
Loupe) gar nicht (in der VM am 20.12.2026 gesehen). Laufzeitpakete:
`xdg-desktop-portal`, `xdg-desktop-portal-gnome`, `xdg-desktop-portal-gtk`.

## Login: `greeter.kdl`

Minimal-niri für den eigenen Login (`niwoe-greeter`) unter greetd, siehe
`docs/login-und-boot.md`, Abschnitt „Login unter niri“. Keine Kürzel, kein
Programmstart außer dem Greeter. greetd startet es als `_greeter` über
`niwoe-greeter-session` (`system/session/`), das die Datei vorher mit
`niri validate` prüft: Bei einem Lesefehler liefe niri sonst mit seiner
eingebauten Vorgabe weiter, und die hat Kürzel, die Programme starten.
Die Tastaturbelegung schreibt der Installer nach
`/etc/niwoe/niri/keyboard.kdl`.

## Prüfen

```sh
niri validate -c /etc/niwoe/niri/config.kdl
niri validate -c /etc/niwoe/niri/greeter.kdl
```

Beide sind in der VM mit niri 26.04 gültig (20.12.2026).
