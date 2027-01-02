# NIWOE Designregeln

Ursprünglich ein Auszug der zeitlosen Regeln aus `docs/niwoe_design_manifest.md`
in `niwoe-desktop` (Stand `9e5b035`). Räume, Loge, Mockup-Abläufe und die alte
Compositor-Dekoration sind gestrichen.

Am 18.12.2026 hat der Nutzer eine neue Richtung abgenommen: kaltes Blau statt
Dunkelgrün, zwei Modi (dunkel und hell), Glas über niri, Leiste als schwebende
Inseln. Grundlage ist die Vergleichsseite „NIWOE Farbvergleich: Leiste und Hub“
(Runde 2). Umgesetzt wird sie in Phase 4; bis dahin zeichnet der Code noch das
alte grüne Theme. Die Werte unten sind der abgenommene Entwurf und werden bei
der Umsetzung in `niwoe-tokens` übertragen und vom `contrast`-Test geprüft.

## Eine Designquelle

- Jede Farbe, jeder Alpha-Wert, jede Geometrie, jeder Radius und jeder Effekt
  kommt aus `niwoe-tokens` (`Palette`, `Interaction`, `Elevation`, `Radius`)
  oder `niwoe-config`.
- Lokale Werte im Zeichencode sind verboten. Ausnahmen nur in Assets oder Tests
  mit begründetem `guard:allow`.
- Der `design_guard` erzwingt das und bleibt grün.
- **Eine Stelle ändern, alles zieht nach** (Wunsch des Nutzers, 30.12.2026). Farben stehen nur in
  `niwoe-tokens/src/color.rs` (`Palette::DARK`, `LIGHT`), Schatten nur in `elevation.rs`, der Grund
  jedes Fensters nur in `window_bar.rs` (`WindowBar::ground`). `themes/*/theme.toml` nennt keine
  Farben mehr. Einen Schatten zeichnet nur `niwoe_ui::cast_shadow`. Die Dateien vor dem
  Start (GRUB, Plymouth, niri-Rückfall) können nicht fragen und wiederholen die Werte; der Test
  `one_source` meldet jede Abweichung, jeden eigenen Fenstergrund und jede feste Farbe im Programm.
- **Wo was steht.** In `niwoe-tokens/src`: Farben `color.rs`, Schatten `elevation.rs`, Glas und
  Unschärfe `glass.rs`, Fenstergrund `window_bar.rs`, Zustände der Schrift `ink.rs`, kleine
  Karten und Menüs `popup.rs`. Gezeichnet wird in den Programmen mit `niwoe-scene/src/kit.rs`
  (Karte, Linie, Seitengrund), `scroll.rs` (Rad und Rollbalken), `side.rs` (Zeile der linken
  Spalte), `format.rs` (Größe und Datum), in der Shell mit `glass_card.rs`. Der Kompositor
  nimmt dieselben Werte.
- **Ein Fenster für alle.** Verbindung, Fenster, Größenänderung, Ziehen, Doppelklick auf den Kopf,
  Tasten, Rad, Zwischenablage und Protokoll stehen einmal in `niwoe-client`. Ein Programm
  beantwortet nur `Program`; `other_button` hat dort keine Vorgabe, damit rechte Taste und
  Seitentasten in keinem Programm vergessen werden. Das Portal hat mehrere Fenster und führt sie
  selbst.
- `copies_guard` zählt Zeilen, die in zwei Programmen gleich sind, und lässt nicht mehr zu als bisher.

## Theme

- Eine Designsprache in zwei Modi: **dunkel** und **hell**. Beide sind
  gleichwertig und werden gleich gründlich geprüft.
- Keine weiteren Themes und keine aus dem Hintergrundbild abgeleiteten
  Paletten. Jede zusätzliche Variante vervielfacht die Prüfarbeit.
- Die alte grüne Palette und die alte helle Palette werden bei der Umsetzung
  durch die neuen Modi ersetzt.

## Farbe

- Grundton: kaltes Blau, fast schwarz. Blau gilt als neutraler als Grün und
  färbt die Inhalte anderer Programme nicht ein.
- Schrift im dunklen Modus abgedämpftes Weiß, kein reines `#ffffff` für
  Fließtext (Flimmern an den Kanten). Reines Weiß höchstens für große Titel.
- Genau ein Akzent: Blau. Er markiert die wesentliche Aktion, aktive Schalter,
  den aktiven Arbeitsbereich und den Fokusrahmen.
- Grün aus dem Wallpaper ist Statusfarbe für „verbunden“ und „aktiv“, kein
  zweiter Akzent. Einzige Ausnahme: der oberste Balken im Zeichen „OE“ und
  in der Wortmarke ist grün, als Teil der Marke (siehe „Marke“).
- Inaktive Icons und Konturen sind neutral.
- Status hat eigene semantische Farben und immer zusätzlich Text oder Icon,
  nie nur Farbe.

Entwurf der Werte (Kontrast gegen den jeweiligen Grund gerechnet):

| Rolle | Dunkel | Hell |
|---|---|---|
| Grund | `#0b0f17` | `#e6eaf0` |
| Glas-Tönung (RGB) | `16, 22, 36` | `217, 223, 232` |
| Text | `#e8ecf3` (16,2:1) | `#0f1524` (16,8:1) |
| Text, gedämpft | `#9aa5b8` (7,7:1) | `#364057` |
| Akzent | `#6ea8ff` (8,0:1) | `#1d57c2` |
| Schrift auf Akzent | `#0b0f17` | `#ffffff` |
| Status „verbunden“ | `#5fd4a0` | `#064f35` |

Der Grund liegt hinter den Fenstern (Login, Sperre, hinter dem Hintergrundbild). Jedes eigene Fenster
füllt mit der Fläche (`surface`), auch Vorschau und Medienspieler; schwarz ist es nur hinter Bild und Film.

Der helle Modus ist ein ruhiges Hellgrau, kein Weiß (Nutzer, 23.12.2026: „extrem
grell“); auch das helle Hintergrundbild endet bei 91 % Helligkeit.

## Ruhe und Auswahl

- Ruhig, flach, eindeutig. Großzügige Abstände, nichts gequetscht.
- Keine farbigen Aktivitäts- oder Auswahlstriche an Buttons, Tabs und
  Navigation.
- Auswahl: dezente neutrale Flächentönung, wo nötig ein Häkchen.
- Hover und Tastaturfokus sind getrennte Zustände.
- Nicht verfügbare Funktionen werden ausgeblendet, nicht als toter Eintrag
  gezeigt.

## Maße

- Abstandsleiter: 4 / 8 / 12 / 16 / 24 / 32 logische Pixel.
- Leiste 44, Knöpfe und Felder 28 bis 32, Suchfeld 40, Zeilen 52, Schalter
  36 × 20 (Nutzer, 23.12.2026: „wirkt nicht filigran“).
- Runde Ecken sind echte Kreisbögen, Kanten liegen als ganzer Pixel innen
  (`paint_edge`), sonst wirken sie weich.
- Beide Aufbauten sehen gleich aus (Nutzer, 31.12.2026): dieselben Rundungen, Knöpfe und Farben. „Schwebend“ und
  „Kompakt“ unterscheiden sich nur darin, wo die Leiste ist und was sie zeigt. Die eckige Fassung gibt es nicht mehr.
- Radien 8 / 12 / 14 / 20 / 24 und voll gerundet (Pille) für Inseln, Suchfeld
  und Schnellschalter. Entwurf, wird in Phase 4 festgelegt.
- Alle Maße sind zentrale Tokens.

## Typografie

- UI-Schrift ist **Inter** (Entscheidung vom 18.12.2026, wie in den
  Entwürfen). Sie kommt aus dem offiziellen Arch-Paket `inter-font` und wird
  nicht in die Shell eingebaut. Der Standardwert `"Inter 10"` in
  `niwoe-config` passt schon dazu.
- Ersatzschrift ist das eingebaute Adwaita Sans aus `niwoe-tokens`, falls
  Inter fehlt.
- Sperre und Login schreiben in Inter wie die Shell. Die große Uhr ist
  Inter Light (300) mit Ziffern gleicher Breite und Laufweite −0,02 em
  (`LockScreen::clock_family`, `clock_tracking`). Die Schrift wird in einem
  eigenen Faden geladen; braucht das länger als 500 ms oder fehlt Inter,
  zeichnen beide in Adwaita Sans, ohne zu warten.
- Terminal ist Ptyxis mit DejaVu Sans Mono (siehe „Terminal“).

**Zeiger** (Entscheidung des Nutzers vom 20.12.2026): KDE Breeze, der
klassische dunkle Satz `breeze_cursors`, in beiden Modi, Größe 24. Gilt
überall gleich: niri (`generated/cursor.kdl`, daraus `XCURSOR_THEME` für
alle Programme), Shell-Ebenen und Sperre (niri zeichnet den Zeiger), Login
(`greeter.kdl`), GTK (gsettings-Keyfile), Qt (`XCURSOR_*`). Die
Dateien bringt das eigene Paket `niwoe-cursors` unter den Namen
`NIWOE_Breeze` und `NIWOE_Breeze_Light`, damit KDEs `breeze-qt6` daneben
Platz hat. Fehlt das gewählte Thema, nimmt die Shell beim Schreiben erst
`NIWOE_Breeze`, dann Adwaita (`cursor::installed_or_fallback`). Die helle
Variante ist wählbar, wechselt aber nicht
von selbst mit dem Modus.
- Sans-Größen 11 / 13 / 16 / 21. Seitentitel und die Ziffern der
  Arbeitsbereiche in Inter SemiBold (`paint_strong`).
- Serif nur für große Überschriften. Das UI muss auch ohne Serif vollständig
  lesbar sein.

## Knöpfe

Was man drücken kann, sieht überall gleich aus (`Palette::control`,
`paint_button_ground`): heller als die Fläche darunter, mit feiner Kante,
volle Rundung (`Controls::pill`), für sich 36 hoch, in Zeilen und Karten 32. Flächen haben keine solche Kante. Die eine Hauptaktion liegt auf dem
Akzent, was gerade nicht geht, verliert die Kante. Segmente liegen in einer
Rille, das gewählte ist daraus gehoben.

## Kontrast und Fokus

- Text mindestens 4,5:1, große Schrift und wesentliche Grenzen mindestens 3:1,
  gemessen auf der zusammengesetzten Fläche.
- Dekorative Konturen und notwendige Controlgrenzen sind getrennte Rollen.
- Das Suchfeld hat immer den Fokus und trägt dafür nur eine feine
  Akzentlinie.
- Fokus: zusätzlicher Rahmen von 2 Pixeln mit 4 Pixeln Innenabstand. Auf
  gefülltem Akzent in der kontrastierenden Vordergrundfarbe.

## Barrierefreiheit

Einstellungen → Barrierefreiheit. Alles gilt sofort und bleibt erhalten
(`general.high_contrast`, `general.text_size` in der Konfiguration).

- **Hoher Kontrast** ist je Modus eine eigene Palette
  (`Palette::DARK_CONTRAST`, `LIGHT_CONTRAST`): Schwarz und Weiß, Text und
  Akzent mindestens 7:1 (`niwoe-tokens/tests/contrast.rs`), sichtbare
  Kanten, kein durchscheinendes Glas. Keine Ansicht hat dafür eigene Farben.
- **Größerer Text** (125 %, 150 %) vergrößert Text, Symbole und
  Klickflächen gemeinsam (`niwoe_ui::Zoom`). Gerechnet wird weiter in
  eigenen Pixeln, umgerechnet nur am Rand zum Compositor; gezeichnet wird
  in der echten Auflösung, also scharf. Reicht der kleinste Monitor nicht,
  bleibt die Shell bei der nächstkleineren Stufe; die Seite sagt das.
- **Programme** bekommen beides über ihre Wege: GTK `text-scaling-factor`,
  Qt/KDE die Schriftgröße, alle die Kontrastfarben. GNOMEs Schalter
  `high-contrast` bleibt aus: GTK 3 nähme dann sein eigenes Design, das auch
  im dunklen Modus weiß ist.
- **Lupe** (Super + Alt + Plus): vergrößert ein angehaltenes Bild. Der
  Compositor zieht es auf (`wp_viewport`), gezeichnet wird nur einmal. Eine
  mitlaufende Lupe geht erst, wenn niri selbst vergrößern kann.

## Material

- Die Unschärfe kommt vom Compositor (niri-Regel für die Ebenen `niwoe-*`).
  Die Shell zeichnet nur die halbtransparente Tönung, deren Deckung aus den
  Tokens kommt.
- Deckung je Modus: dunkel etwa 74 %, hell etwa 59 % mit mehr Sättigung und
  einer hellen Lichtkante oben. Die Deckung muss zusätzlich von der Helligkeit
  des Hintergrundbilds abhängen: Helles Glas über einem dunklen Bild braucht
  mehr Deckung, sonst fällt gedämpfter Text unter 4,5:1.
- Gemessen wird getrennt: hinter der Leiste nur ihr Streifen oben, für die
  Karten das ganze Bild (sie können überall aufgehen). Über dem hellen
  Bergsee deckt die Leiste so 78 %, die Karten 87 % (Entwurf Runde 5: 84 %).
- Gedämpfter Text auf Glas rückt 40 % zur vollen Textfarbe
  (`Palette::on_glass`). So bleibt er bei dünnerem Glas lesbar. GTK und Qt
  behalten die Palette unverändert.
- Ohne Unschärfe (schwache Hardware, VM, abgeschaltet) muss alles deckend
  genauso lesbar sein.
- Glas schwebt: ein weicher Schatten nach unten, nur außerhalb des Glases
  (`Elevation`). Inseln der Leiste `0 8px 24px`, Karten (Hub, Popups,
  Einstellungen, Sperrkarte) `0 24px 60px`; Deckkraft dunkel 18 % / 55 %,
  hell 12 % / 18 %. Der Schattenrand einer Fläche nimmt keine Klicks an.
  Im Verlauf liegt ein feines Korn (`Elevation::grain`): Auf dunklem Grund bleiben
  sonst so wenige Stufen, dass sie als Ringe zu sehen sind. Die Schatten, die niri
  zeichnet, haben es nicht.
- Fenster schweben auch (Entscheidung des Nutzers vom 20.12.2026, „die
  Fenster sind flach“): niri zeichnet einen weichen Schatten nach unten,
  nur außerhalb des Fensters (`draw-behind-window false`, sonst schiene er
  durch das Glas-Terminal). Gekachelte Fenster `Elevation::WINDOW`
  `0 10px 30px`, Deckkraft dunkel 45 %, hell 16 %, zwischen Insel und
  Karte, damit er bei 16 px Abstand das Nachbarfenster nicht verschmiert.
  Schwebende Fenster liegen höher und bekommen den Schatten der Karten
  (`0 24px 60px`, 55 % / 18 %). Inaktive Fenster werfen 60 % davon
  (`Elevation::WINDOW_INACTIVE`). Die Werte schreibt die Shell je Modus nach
  `generated/appearance.kdl`; die Ebenen `niwoe-*` behalten „Schatten aus“,
  die Shell zeichnet ihre eigenen.
- Schwebende Fenster haben eine feine Kante wie die Karten (Zustimmung des
  Nutzers vom 20.12.2026): niri-`border` 1 px, inaktiv dunkel ein heller
  Saum (Lichtfarbe der Karten mit `Elevation::EDGE_ALPHA_DARK`), hell die
  Konturfarbe `border` der Palette. Aktiv ist die Kante im Akzent und der
  Fokusring dafür 1 px schmaler: zusammen 2 px wie bei gekachelten
  Fenstern. Die Kante liegt außen; beim Wechsel zwischen schwebend und
  gekachelt springt nichts. Gekachelte Fenster bekommen keine Kante: Der
  Abstand von 16 px zeigt das Hintergrundbild und trennt sie genug, eine
  Kante würde sie nur verkleinern.
- Stapelung: niri legt schwebende Fenster immer über die gekachelten, auch
  wenn ein gekacheltes den Fokus hat; das ist nicht einstellbar. Innerhalb
  der schwebenden Ebene hebt der Fokus ein Fenster nach oben.
- Hintergrundbild und Illustrationen sind keine pro Frame berechneten Effekte.
  Die UI bleibt auch ohne sie lesbar.

## Terminal

Ptyxis, das Terminal von GNOME, ist das einzige von NIWOE (Nutzer, 31.12.2026; vorher kitty); `$TERMINAL` bleibt die
Wahl des Benutzers.

- Die Shell schreibt eine Palette „NIWOE“ mit heller und dunkler Seite (`theme_export/terminal.rs`) und trägt sie ins
  Profil ein. Wer in Ptyxis eine andere wählt, behält sie.
- Deckend wie jedes Fenster: Grund ist `WindowBar::ground`, auch für die Kopfleiste.
- Jede Textfarbe hält auf diesem Grund 4,5:1, die Graustufen 3:1. Wo nötig rückt eine Farbe zur Textfarbe.
- Schrift DejaVu Sans Mono 11 (GNOMEs `monospace-font-name`, gilt auch im Texteditor), Symbole aus
  `Symbols Nerd Font Mono`. Inter ist proportional und taugt nicht fürs Terminal.

GNOMEs Texteditor bekommt dieselbe Fläche, Schrift und Auswahl als Schema für jede Farbwelt (`theme_export/editor.rs`); die
Farben der Wörter bleiben die von GNOME. Wer dort ein anderes Schema wählt, behält es.

## Leiste

- Keine durchgehende Leiste, sondern drei schwebende Inseln mit Abstand zum
  Rand: links Hub-Schaltfläche, Arbeitsbereiche und Titel des aktiven
  Fensters; in der Mitte Uhrzeit und Datum; rechts Netz, Ton und Sitzung.
- Arbeitsbereiche als Reiter (Runde 7): nur die Nummer; der Name
  steht in den Einstellungen. Aktiv = auf
  dem Akzent, mit Fenstern = gedimmte Textfarbe, leer = noch blasser.
- Ein minimiertes Fenster steht neben den Arbeitsbereichen als Symbol seines Programms, wie in der Leiste unten; ein Klick
  holt es zurück (31.12.2026).
- Alle Knöpfe der Leiste verhalten sich gleich, immer als Pille: in Ruhe
  nichts, unter dem Zeiger ein Schleier in der Textfarbe, gedrückt ein
  stärkerer, und im Akzent, solange ihr Fenster offen ist (Hub, Kalender,
  Seitenleiste). Der Sitzungs-Knopf öffnet
  das Sitzungsmenü. Jedes offene Fenster der Leiste
  schließt mit Esc.
- Gibt es Updates, steht vor dem Status ein Zeichen (dasselbe wie auf der Seite
  „Aktualisierungen“), sonst nichts; keine Zahl. Ein Klick öffnet die Seite, ein
  zweiter schließt sie.
- Wetter (31.12.2026): Symbol und Temperatur, so hoch und groß wie die Uhr; unten am linken Ende, oben am Anfang der
  rechten Insel. Brauchen die Programme den Platz, weicht es. Die Karte zeigt jetzt, fünf Tage und die Quelle mit Link
  (Open-Meteo, CC BY 4.0, nur für nicht kommerzielle Nutzung). Von Haus aus aus; der Ort wird von Hand gewählt und auf
  einen Kilometer gerundet. Gefragt wird höchstens zweimal je Stunde, nach drei Stunden ohne Antwort verschwindet es.

## Texte in Dialogen

Wunsch des Nutzers (26.12.2026): weniger Hinweise auf Selbstverständliches.

- Der Titel sagt, was geschieht, die Knöpfe sagen, was man tun kann. Ein Satz
  darunter steht nur, wenn etwas schiefging, ein Grund fehlt oder die
  Entscheidung ihn braucht.
- Nicht erklärt werden Enter, Esc und Pfeiltasten, dass ein Passwort nötig ist,
  und was nach dem Klick ohnehin zu sehen ist.
- Zustände werden genannt, wenn sie nicht sind, wie sie sein sollen: „Nicht
  verbunden“ ja, „Verbunden“ nein.
- Fehler: ein kurzer Satz, ohne „Bitte“ und ohne Wiederholung.

## Frage nach dem Aufbau (allererste Anmeldung)

- Statt des Hubs erscheint einmal eine Karte in der Bildschirmmitte: „Schwebend“
  (vertraut vom Mac) oder „Kompakt“ (vertraut von Windows), je mit kleiner
  Zeichnung. Maße: `niwoe-tokens::Welcome`. NIWOE richtet sich an Umsteiger
  (Nutzer, 25.12.2026).
- Ein Klick oder ←/→ stellt den Schreibtisch dahinter sofort um, die Karte bleibt
  stehen. „Los geht's“, Enter oder Esc führen zum Hub.
- Gefragt wird, solange in der `config.toml` des Benutzers kein `layout` steht.
  Einmal gezeigt gilt als beantwortet. In der Live-Sitzung erscheint sie nicht.

## Aufbau „Kompakt“

Wahl unter „Schreibtisch“ neben dem Standard „Schwebend“.

- Leiste unten, eine Insel von Seite zu Seite, 6 px vom Rand, Radius 12 wie die Karten. Glas, Schatten, Höhe und Knöpfe
  sind die der Leiste oben; eigene Maße nur für die Programme (`niwoe-tokens::Taskbar`). Die Klickflächen reichen bis an
  den unteren Bildschirmrand, rechts auch in die Ecke.
- Zwei Arbeitsbereiche sind von Anfang an zu sehen: niri hält immer einen
  leeren bereit, sonst käme der zweite erst mit dem ersten Fenster.
- In der Mitte Hub und Programme (Nutzer, 31.12.2026), direkt unter der Karte des Hubs; rechts Arbeitsbereiche, Status
  und die Uhr: Datum klein davor, Uhrzeit 17 px (Nutzer, 31.12.2026), oben genauso. Wird es rechts eng, rückt die Mitte nach links. Programme nur als Symbol: erst die angehefteten,
  dann die übrigen offenen, ein Knopf je Programm.
- Strich unter dem Symbol: keiner = zu, Punkt = minimiert oder auf einer anderen
  Arbeitsfläche, kurz = offen, zwei = mehrere Fenster, lang im
  Akzent = aktiv. Fehlt Platz, gehen zuerst geschlossene Programme in „+N“.
- Linksklick startet oder holt nach vorn und geht durch die Fenster,
  Mittelklick öffnet ein neues, Rechtsklick zeigt Fenster, Anheften und
  Schließen.
- Beim Zeigen steht der Programmname über dem Symbol, bei offenen Programmen
  stattdessen je Fenster Titel und kleines Live-Bild (nur im eigenen
  Kompositor). Klick holt das Fenster, das Kreuz oder die mittlere Taste
  schließt es. Angeheftete sortiert man durch Ziehen.
- Menüs und Meldungen sitzen 8 px über der Leiste an ihrem Knopf.
  Wo etwas hängt, entscheidet nur `bar_place.rs`.
- Minimieren: Klick auf das einzige, aktive Fenster eines Programms, der
  Eintrag im Rechtsklickmenü oder Super + M. Ein Klick auf das Symbol (Punkt
  darunter) holt es zurück, frei liegende an dieselbe Stelle.
- Fenster „Nebeneinander“ (Standard) oder „Frei“. Frei: Programme wählen ihre
  Größe selbst, neue rücken 32 px weiter, wenn sie genau auf einem anderen
  lägen. NIWOE zeichnet keine Titelleiste; Programme dürfen ihre zeigen.
  Maximiert heißt: so groß wie der Platz neben der Leiste, aber mit runden Ecken und dem Abstand der Leiste zum Rand
  (Nutzer, 31.12.2026), wie halbe Fenster. Nur Vollbild (Filme, Spiele) reicht bis an den Rand.

### Programme und Arbeitsflächen

Vom Nutzer bestellt am 28.12.2026: „ein normaler Starter“ wie in KDE.

- Die Leiste startet Programme und zeigt offene. Kein Programm gehört zu einer
  Arbeitsfläche; es öffnet dort, wo man ist.
- Ein Klick führt nie auf eine andere Arbeitsfläche. Liegt das Fenster eines
  angehefteten Programms dort, öffnet er hier ein neues; das andere steht im
  Rechtsklickmenü. Fenster, die auf dem zweiten Bildschirm zu sehen sind, holt er.
- Arbeitsflächen stehen rechts mit ihrer Nummer. Unter Einstellungen ›
  Arbeitsflächen lassen sich welche benennen und ordnen, die auch leer bleiben.

## Benachrichtigungen

Abgenommen am 18.12.2026 (Vergleichsseite, Runde 3).

- Die Glocke sitzt mit Netz und Ton in einem Knopf, der die Seitenleiste
  öffnet. Ungelesene Meldungen als kleine Zahl im Akzent. Neu gezeichnet wird nur, wenn eine
  Meldung kommt oder gelesen wird.
- Toast: Glaskarte rechts unter der Leiste, im Stil des Hubs. Verschwindet nach
  einigen Sekunden, ein dünner Balken zeigt die Restzeit; wichtige Meldungen
  bleiben stehen. Ältere Toasts rutschen darunter und werden kleiner.
- Verlauf: unten in der Seitenleiste, mit „Alle löschen“; jeder Eintrag lässt
  sich einzeln entfernen. „Nicht stören“ ist dort eine Kachel.
- Nicht stören: Glocke durchgestrichen, keine Toasts, Meldungen landen
  trotzdem im Verlauf.
- Bild und Knöpfe (Entwurf „NIWOE Bildschirmfoto“, Bild „Danach“): Ein
  Bild aus `image-data`/`image-path` steht unter dem Titel, so breit wie
  der Karteninhalt und höchstens 198 px hoch, Radius 12. Knöpfe
  (`actions`, höchstens drei) so hoch wie in Dialogen (32 px) unter dem Text, der
  erste im Akzent. Ein `default`-Knopf macht den Toast selbst klickbar.
  Ein Toast mit Knöpfen bleibt nach seiner Zeit im Verlauf offen, dort
  mit Knöpfen; Super+N öffnet die Seitenleiste, Tab und die Pfeile wandern
  über die Knöpfe, Enter drückt. Werte in `niwoe_tokens::Notifications`.

## Bildschirmfoto

Abgenommen am 20.12.2026 (Entwurf „NIWOE Bildschirmfoto“), eigener Prozess
`niwoe-screenshot`.

- Eingefrorenes Bild unter einem Schleier in der Grundfarbe des dunklen
  Modus (Deckkraft dunkel 160, hell 128); die Auswahl zeigt das Bild ohne
  Schleier.
- Glas-Pille 60 px hoch, 32 px über dem unteren Rand, mittig: Segmente
  Bereich/Bildschirm/Fenster, Foto/Video, Schalter Zeiger (und Ton bei
  Video), Kopieren (nur Foto), Auslöser im Akzent (bei Video Fehlerrot),
  Abbrechen. Alle Knöpfe sind 44 px hoch, gleich gebaut und liegen auf
  demselben ruhigen Grund (28.12.2026). Reicht der Platz nicht, fallen erst
  die Beschriftungen der Segmente und Schalter weg, dann alle außer der des
  Auslösers.
- Name und Taste (B, S, F, V, Z, T, K, Enter, Esc) stehen über dem Knopf,
  auf den der Zeiger zeigt. Sonst steht dort nur, was niemand sehen kann:
  wie ein Video endet, und dass ein Programm um Freigabe bittet.
- Kopieren (Knopf, K, Strg+C oder Rechtsklick ins Bild): nur in die
  Zwischenablage, keine Datei. Beim Fenster nimmt der Rechtsklick das unter
  dem Zeiger. Der Auslöser speichert und kopiert wie bisher.
- Auswahl mit 2-px-Akzentrahmen und acht Griffen (14 px, weiß mit
  Akzentring), daneben die Größe. Fensterrahmen 4 px um das Fenster,
  Radius 12, mit Name und Größe. Video kennt nur Bereich und Bildschirm.
- Aufnahme-Marke in der Leiste statt der Kamera: Fehlerrot weich mit
  Punkt, Zeit und Stopp-Quadrat; Druck oder Klick beendet.
- Dieselbe Marke mit „Freigegeben“, solange ein Programm den Bildschirm oder
  ein Fenster anderen zeigt; Klick beendet die Freigabe.
- Freigeben (`--share`, vom Portal gestartet): dieselbe Leiste, nur mit
  Bildschirm/Fenster, Auslöser „Freigeben“ im Akzent und Abbrechen. Voreingestellt
  ist das Fenster, es zeigt am wenigsten.
- Videos: mit NVIDIA-Treiber 60 Bilder/s über den Encoder der Karte, sonst
  30 über den Prozessor. Startet der Encoder nicht, beginnt die Aufnahme
  von selbst neu auf dem Prozessor.
- Danach ein Toast mit Bild, „In die Zwischenablage kopiert“ und
  den Knöpfen „Öffnen“ und „Ordner zeigen“ (Video ohne Bild). Nach dem
  Kopieren nur „In die Zwischenablage kopiert“ und die Größe.
- Alle Werte in `niwoe_tokens::Screenshot`.

## Sperrbildschirm

Abgenommen am 19.12.2026 (Vergleichsseite, Runde 5). Maße in
`niwoe_tokens::LockScreen`.

- Das eigene Hintergrundbild, stark weichgezeichnet (die Sperre rechnet das
  selbst, niri zeichnet hinter ihr nichts weich), mit 45 % Schleier in der
  Hintergrundfarbe des Modus.
- Große Uhr und Datum, darunter eine Glaskarte wie im Hub: Profil
  (Initiale, Name), Passwort als Pille mit Entsperr-Knopf.
- Meldungen stehen unter dem Namen, sonst nichts: Fehler vor Feststelltaste.
  Eine zu lange von PAM steht unter der Karte.
- Unten rechts nur „Nicht verbunden“ und der Akku, falls es einen gibt.
- Unten links der Name der Tastaturbelegung.
- Die Uhr weckt die Sperre einmal pro Minute; sonst schläft sie.
- Kürzel mit Strg, Alt oder Super tippen nichts ins Feld; AltGr schon.
- Login und Sperre teilen Hintergrund, Glas, Karte, Uhr und Datum
  (`niwoe-scene`). In der VM am 20.12.2026 verglichen: außerhalb von Karte,
  Uhr, Wortmarke und Fußzeile höchstens 2 von 255 Abweichung, Kartenfarbe,
  Lage und Größe von Uhr, Datum und Karte gleich. Absichtlich verschieden:
  Wortmarke oben, Benutzerwahl,
  Neustart/Ausschalten statt Netz und Akku unten rechts.

## Passwortdialog (polkit)

Seit 20.12.2026 in der Sprache der Sperrkarte (`niwoe-scene`), Maße in
`niwoe_tokens::AuthDialog` und `LockScreen`.

- Glaskarte mit feiner Kante, Radius und Schatten der Karten
  (`Elevation::CARD`); der Schattenrand nimmt keine Klicks an.
- Kopf wie die Benutzerzeile der Sperre: Schloss im Akzentkissen, Titel,
  darunter der Name, an dessen Stelle „Falsches Passwort“ tritt. Der Titel nennt die Aktion in wenigen Worten
  (21.12.2026, statt „Authentifizierung erforderlich“): „Minen
  installieren“, „Minen entfernen“ (ein Paket, mit dem deutschen Namen aus
  dem Store-Katalog, sonst dem Paketnamen), „3 Programme installieren“,
  „Aktualisierungen installieren“, „Nach Aktualisierungen suchen“. Der
  Agent baut ihn aus der Aktion und den Paketnamen, die polkit in die
  Meldung der `.policy` einsetzt (polkitd reicht die Details von
  `niwoe-pkgd` nicht an den Agenten weiter; `wording.rs`, ein Test hält
  die Sätze gleich mit der Datei). In den Titel kommt nur ein geprüfter
  Paketname, sonst „Programme installieren“. Darunter ein Satz („Zum Installieren ist das
  Passwort eines Administrators nötig.“) und „Paket: gnome-mines“ bzw.
  „Pakete: a, b, c“: die Paketnamen bleiben sichtbar (Befund M4), jeder
  Absatz höchstens drei Zeilen. Fremde Aktionen (z. B. pkexec): Titel
  „Passwort erforderlich“, darunter die Meldung von polkit; fehlt sie,
  „Für diese Änderung am System ist das Passwort eines Administrators
  nötig.“ Die Meldungen der `.policy` nennen die Pakete ohne Zählung
  („Zum Installieren von $(packages) ist …“), weil polkit keine
  Pluralformen kennt; so lesen sie sich auch in anderen Agenten richtig.
- Kein „Befehl“ und keine „Aktion“ (Nutzer, 21.12.2026: „Das sind Infos, die
  die meisten Nutzer nicht sehen wollen. Es soll nur die Passwortabfrage
  kommen.“). Meldung und Paketnamen werden weiter von Steuer- und
  Richtungszeichen befreit sichtbar gemacht (`details::sanitize`).
- Passwort als dieselbe Pille wie auf der Sperre (Schloss, Punkte,
  Fokusring, runder Akzentknopf). „Wird geprüft …“ und Fehler stehen an der
  Stelle des Namens.
- **Deckendes Glas, keine Unschärfe:** Die Karte deckt ganz
  (`AuthDialog::cover_alpha`, seit 21.12.2026), der Dialog bittet den
  Compositor um keinen Weichzeichner. Bei einer Passwortabfrage soll nichts
  hinter dem Dialog durchscheinen, das sich als Teil von ihm ausgeben
  könnte. Mit der gemeinsamen Deckung ohne Unschärfe (235 von 255) schien
  Text dahinter mit etwa 1,2:1 durch, im hellen Modus lesbar. Das Glas
  bleibt in Kante, Radius und Schatten.
- Enter oder ein Klick auf den Pfeil bestätigt, Esc bricht ab. Auch der Klick
  zählt erst 0,4 s nach dem Erscheinen.

## Boot und Login

Abgenommen am 20.12.2026 (Entwurf „NIWOE Boot und Login“). Boot, Login,
Sperre und Desktop wirken wie aus einem Guss; noch nicht gebaut.

- Boot (Plymouth): Grundfarbe des dunklen Modus, die Wortmarke NIWOE in der
  Mitte (seit 21.12.2026 die Marke des Nutzers, 40 px hoch, in den Farben
  für dunklen Grund), darunter ein schmaler Laufbalken im Akzent. Der Boot ist immer
  dunkel: Plymouth kennt den Modus des Benutzers nicht, und ein heller Boot
  blitzt nach der schwarzen Firmware.
- Verschlüsselter Datenträger: dieselbe Passwort-Pille wie auf der Sperre,
  unter der Wortmarke. Ausschalten: Wortmarke, Laufbalken, eine Zeile Text.
- Übergabe: Der Login zeichnet als erstes Bild genau das letzte Boot-Bild
  (Plymouth lässt es mit `--retain-splash` stehen). Dann blendet das
  weichgezeichnete Hintergrundbild ein, und die Wortmarke wandert klein
  nach oben.
- Login: Aufbau und Maße des Sperrbildschirms (`LockScreen`): große Uhr,
  Datum, Glaskarte mit Initiale, Name und Passwort-Pille; bei mehreren
  Benutzern ein Knopf zum Wechseln. Unten links die Tastaturbelegung,
  unten rechts Neustart und Ausschalten. Der Login sieht aus wie die
  Sitzung, in die man gleich kommt: Er folgt dem Modus und dem
  (weichgezeichneten) Hintergrundbild des Benutzers auf der Karte
  (Entscheidung des Nutzers, 21.12.2026).
- Anmeldung: Die Karte geht, das Bild wird scharf, die Leiste erscheint.
  Im Entwurf geschönt: Der Login-Prozess endet und niri startet neu; wie
  nahtlos das wird, zeigt erst der Bau.
- Einblenden und Wandern der Wortmarke sind einmalige, kurze Übergänge.
  Sie brauchen eine Spezifikation und Belege auf echter Hardware
  (Abschnitt „Leistung“).
- Bootmanager wie bei Fedora: kein Menü, keine Texte von GRUB, keine
  Ausgaben von Kernel, udev und systemd, kein Umschalten der Auflösung. Das
  Menü bleibt erreichbar (Taste halten, und von selbst nach einem
  fehlgeschlagenen Start), weil die Rückkehr zu einem Snapshot darüber
  läuft.

## Seitenleiste

Entwurf angenommen am 24.12.2026
(https://claude.ai/artifact/AkuE5eR6LP8bsqeg4d7ZXv). Ersetzt Statusmenü,
WLAN-Karte und Verlauf der Glocke. Maße: `niwoe-tokens::SidePanel`.

- 380 px breit am rechten Rand, über die ganze Höhe neben der Leiste.
  Abstand zum Rand, Glas und Unschärfe wie alle Karten, in beiden Aufbauten.
- Ein Knopf in der Leiste (Netz, Ton, Glocke), Super + S oder Super + N.
- Oben Datum und Zahnrad, dann Kacheln, zwei pro Reihe: Netzwerk, Bluetooth,
  Dunkles Design, Nicht stören, Bildschirmfoto, Leistung. Was der Rechner nicht
  hat, fehlt.
- TON: Regler, darunter die Ausgabe als Auswahlliste mit Akkustand. Die Liste
  schiebt die Meldungen nach unten und verdeckt nichts.
- Netzwerk und der Pfeil bei Bluetooth öffnen eine Seite in derselben Fläche.
  Esc geht erst zurück, dann zu.
- Darunter die Benachrichtigungen; das Mausrad blättert, unten steht, wie viele
  noch folgen.

## Sitzungsmenü

Nur im Aufbau „Schwebend“: eigene Karte am Ein/Aus-Knopf (Nutzer, 23.12.2026:
vorher öffneten beide Knöpfe dieselbe). „Kompakt“ hat keinen Ein/Aus-Knopf in
der Leiste, weil der Hub die Sitzung hat; wartet ein Neustart, sitzt der
Punkt am Hub-Knopf, und im Hub steht der Grund neben dem gefärbten
Symbol. Sie teilt sich die Fläche mit der Seitenleiste; ein Klick auf
den anderen Knopf wechselt.

- SITZUNG zeigt alle fünf Aktionen (Nutzer, 20.12.2026), als gleichwertige
  Kacheln mit Symbol über kurzem Text in zwei Reihen: Sperren, Bereitschaft,
  Abmelden; darunter Neu starten, Ausschalten. Jede Reihe teilt die Breite
  gleich. Fünf in einer Reihe ließen etwa 62 px je Kachel, zu schmal für
  „Bereitschaft“. Das Symbol von „Ausschalten“ steht in der Warnfarbe
  (`error`), wie im abgenommenen Entwurf (Entscheidung des Nutzers,
  20.12.2026); die anderen Symbole in der Textfarbe. Auf der Seite
  „Energie“ ebenso.
- Dieselben Aktionen, dieselbe Reihenfolge und dieselbe Ausführung wie auf
  der Seite „Energie“. Sperren wirkt sofort; die anderen wollen zweimal
  gewählt werden, die Kachel heißt dazwischen „Bestätigen“.
- Bereitschaft erscheint nur, wenn logind sie anbietet (`CanSuspend` „yes“
  oder „challenge“); abgefragt beim Start der Shell und beim Öffnen.
- Wartet ein Neustart auf ein Update, ist „Neu starten“ im Akzent gerahmt,
  sein Symbol im Akzent, und unter den Kacheln steht „Ein Neustart schließt
  ein Update ab.“ (oder der Grund aus der Markierung). Auf der Seite
  „Energie“ trägt die Zeile den Untertitel „Schließt ein Update ab“. Quellen:
  ein neuerer installierter Kernel als der laufende (`/usr/lib/modules` mit
  `/boot/vmlinuz-<version>`) und die Markierung
  `/run/niwoe/restart-required` des späteren Updaters. Gelesen beim Start
  und beim Öffnen, nie im Takt.
- Solange der Neustart wartet und das Sitzungsmenü zu ist, trägt der
  Sitzungs-Knopf der Leiste oben rechts einen kleinen Punkt im Akzent (wie
  die Zahl an der Glocke); die Erklärung in Worten steht im Menü. Zur
  Beurteilung durch den Nutzer, eigener Commit.

## Hub

Seit 31.12.2026 gibt es nur noch einen, in beiden Aufbauten (Nutzer): Er ist aus dem Startmenü von „Kompakt“ entstanden.

- Glaskarte 720 × 684, waagrecht in der Mitte. Sie klappt von der Leiste her auf, also von oben oder von unten, und liegt
  über allem, auch über einem Vollbild. Öffnet mit dem Hub-Knopf, Super + Leertaste oder Alt + Leertaste. Maße:
  `niwoe-tokens::StartMenu`, die Teile darin `Hub`.
- Das Suchfeld hat immer den Fokus; Tippen sucht.
- In Ruhe links alle Programme nach Buchstaben, rechts die angehefteten, zuletzt verwendete Dateien und der Store, unten
  Name, Einstellungen und Sitzung. Abmelden, Bereitschaft, Neustart und Ausschalten fragen mit einem zweiten Klick nach.
- Prozessor, Grafik, Speicher und Festplatte stehen unter Einstellungen › Über dieses Gerät.
- Beim Tippen ersetzt die Trefferliste alles unter dem Suchfeld, gruppiert
  nach Programmen, Fenstern und Einstellungen. Der erste Treffer ist
  gewählt, der passende Teil steht im Akzent.
- Rechtsklick oder Menütaste auf ein Programm (Kachel, Treffer, Liste) öffnet ein Menü: Starten,
  anheften oder lösen.
- Einstellungen und Store sind seit 28.12.2026 ein eigenes Fenster (siehe unten).
  Bis dahin Seiten des Hubs (Runde 6, abgenommen am 19.12.2026):
  Die Karte wird breiter (höchstens 1200 × 820), links die Bereiche in
  Gruppen, rechts die Seite. Kopf: „‹ Hub“, Suchpille, Ortszeile, Titel.
  Esc führt zurück zur Startseite. Bedienelemente nutzen das Glas des Hubs;
  Hover und Auswahl machen sie deckender.
- Einstellungsseiten bestehen aus Karten mit Zeilen (Entwurf abgenommen am
  23.12.2026, ersetzt die immer gleich große Karte mit Blättern): links
  Titel und kurzer Hinweis, rechts genau ein Bedienelement, immer an der
  rechten Kante und in fester Größe (`crates/niwoe-tokens/src/form.rs`).
  Schalter für An/Aus, Segmente für zwei bis vier Möglichkeiten, eine
  aufklappende Liste für mehr, ein Regler für Werte, ein Knopf für
  Handlungen. Lange Seiten rollen, geblättert wird nirgends. Eine Änderung
  gilt sofort; nur bei Monitoren folgt „Behalten“.
- Die Leiste hat keine eigene Seite. Ihre Bausteine stehen unter
  „Schreibtisch“: Schalter zeigt oder versteckt, der Griff ordnet durch
  Ziehen oder mit Links/Rechts. „Sprache“ ist eine eigene Seite, das
  Hintergrundbild gehört zu „Aussehen“.
- Seite „Tastenkürzel“ (abgenommen am 20.12.2026), unter „Eingabe“: zeigt
  die Kürzel nur an, nichts wird bearbeitet. Quelle ist im eigenen
  Kompositor dessen `keys.rs` (`NiwoeKeys`), unter niri die geltende
  niri-Konfiguration mit ihren Einbindungen, gelesen beim Öffnen und nach
  jedem Neuladen durch niri. Titel aus `hotkey-overlay-title`, Tasten als
  kleine Kappen in deutscher Beschriftung, in Gruppen. niris eigene
  Übersicht bleibt aus. Die Hub-Suche findet Kürzel nach Titel in einer
  eigenen Gruppe.
- Nicht im Hub: Räume, Bilder mit Überschrift, Aufgaben, Schnellschalter.

## Fensterknöpfe

Alle eigenen Programme (Dateimanager, Musik, Vorschau, Bildbetrachter, Medienspieler, Einstellungen, Store) haben oben
rechts Minimieren, Vergrößern und Schließen, an derselben Stelle und mit denselben Zeichen. Auswahl, Platz und Zeichen
stehen in `niwoe_ui::window`, die Maße in `WindowBar`; der eigene Kompositor nutzt dieselbe Quelle für fremde Fenster.

- Rund wie in GNOME (Nutzer, 31.12.2026): eine Scheibe von 26 px, schon in Ruhe zu sehen; getroffen wird die ganze Fläche
  von 34 px. GNOME-Programme zeigen dieselben drei Knöpfe (`button-layout`).
- Ein Knopf erscheint nur, wenn der Kompositor ihn anbietet (`wm_capabilities`). niri kann nicht minimieren, dort fehlt er.
- Doppelklick auf den freien Kopf vergrößert und verkleinert. Im Medienspieler gilt er dem ganzen Bildschirm.
- Sie sind immer zu sehen, auch wenn der Zeiger nicht im Fenster ist.
- Dialoge haben nur Schließen.

## Fenster der Einstellungen und des Stores

Beide sind je ein Fenster wie jedes andere (`wayland/page_window.rs`), die Shell zeichnet sie selbst. Sie können
zugleich offen sein. Der Inhalt liegt direkt auf dem Grund des Fensters, ohne Karte um die ganze Seite.

- Grund: `WindowBar::ground`, dieselbe Fläche wie Musik und Passwörter. Seitenleiste: Breite 216, Zeilen 32, Symbole in Textfarbe.
- Kopf: `WindowBar`, 52 hoch. Links der Weg zur Seite, der letzte Schritt fett; rechts Suche und die Fensterknöpfe. Die Suche hat
  erst einen Rahmen, wenn etwas darin steht.
- Jeder Schritt des Weges ist anklickbar und führt auf eine Übersicht (alle Seiten, oder die eines Bereichs). Zurück und Vor
  stehen daneben und liegen auch auf den Seitentasten der Maus.
- Bewegt wird es am Kopf und an der Seitenleiste, die Größe ändert sich an den Rändern. Esc leert die Suche und schließt
  Offenes auf der Seite, nie das Fenster.
- Erste Größe 1200 × 820, mindestens 1040 × 700. Auf kleineren Bildschirmen wird die Seite im gleichen Verhältnis kleiner.

## Store „Programme“

Entwurf „NIWOE Store im Hub“ (21.12.2026), gebaut am 21.12.2026.

- Seit 28.12.2026 ein eigenes Fenster (siehe „Fenster der Einstellungen und
  des Stores“), vorher ein zweiter Bereich der breiten Hub-Karte mit derselben Kopfzeile
  („‹ Hub“, Suchpille „Programme suchen“, Ortszeile, Titel) und eigener
  Seitenleiste.
- Maße nur aus `niwoe_tokens::Store` (Spalten, Höhen, Abstände); Farben aus
  der Palette: Flächen `surface`, Buchstaben-Kachel im Akzent mit
  `Hub.accent_alpha`, Zweitpillen in Text mit `Hub.selected_alpha`,
  Hauptpille Akzent mit `on_accent`, „Installiert“ und „signiert“ in
  `success`, „nicht signiert“ in `warning`. Text-Verweise im Akzent ohne
  Pille, unter dem Zeiger mit leichter Akzentfläche.
- Symbole: installierte Programme mit dem Symbol des Icon-Themes, sonst
  das Symbol aus den Katalogdaten (`/usr/share/niwoe/catalog/icons`), sonst
  der Anfangsbuchstabe. Gerastert im Hintergrund beim ersten Zeigen und
  begrenzt gemerkt; bis dahin der Buchstabe. Es werden keine Bilder aus
  dem Netz geladen.
- Detailseite (21.12.2026): Kopf mit Symbol, Name, deutscher
  Kurzbeschreibung, Quelle („signiert“) und dem Hauptknopf
  (`Store.main_action_height`, wie im Entwurf). Darunter links die lange
  Beschreibung aus den Katalogdaten (Absätze, Aufzählungen) und „Mehr aus
  <Kategorie>“ mit weiteren Programmen derselben Kategorie, so viele wie
  passen; rechts die Fakten in einer ruhigen Fläche (Version, Größe,
  Lizenz, Kategorie, Paket, nachgezogene Pakete) und „Webseite des
  Projekts ›“. Die Beschreibung hat Vorrang; sie wird nur gekürzt, wenn
  sie höher als die ganze Spalte ist. **Nur deutsche Texte:** Gibt es
  keine deutsche Langbeschreibung, steht keine da (kein englischer Text,
  auch nicht die Kurzbeschreibung des Pakets), nichts doppelt.
- Nichts Unbekanntes wird erfunden: fehlt ein Wert, steht „–“, beim Laden
  „…“. Keine Bildschirmfotos, solange es keine Daten dafür gibt.
- Namen stehen in der normalen Stärke: Die Shell hat nur eine Schriftstärke
  (offener Punkt „Zweite Inter-Stärke“); der Entwurf zeigt halbfett.
- „Aktualisierungen“ (Tafel „Updates“ des Entwurfs, 21.12.2026): Kopf mit
  Zahl und „Zuletzt geprüft“, rechts „Jetzt prüfen“ und „Alle
  aktualisieren“ (beim Lauf nur „Abbrechen“); darunter die Snapshot-Zeile.
  Läuft etwas, steht oben „Wird aktualisiert“ (bzw. „Wird installiert“,
  „Wird entfernt“ bei Aufträgen aus dem Store) mit dem Paket, an dem der
  Dienst gerade arbeitet, Phase und Balken; der Prozentwert ist der des
  ganzen Laufs (der Dienst meldet keinen Fortschritt je Paket). Die übrigen
  Pakete stehen unter „Warten“, ohne Lauf unter „Verfügbar“, mit „Neustart
  nötig“/„Abmelden nötig“ in `warning`. Danach das Ergebnis in einer
  ruhigen Fläche; „Jetzt prüfen“ nimmt das alte Ergebnis weg. Unten die
  Neustart-Notiz und „Protokoll anzeigen ›“.
- Ein laufender Auftrag sperrt alle anderen „Installieren“/„Entfernen“
  (ohne Kennung, gedämpft); auf der Detailseite stehen Phase und Balken.

## Musiksammlung

Maße in `niwoe-tokens/src/music.rs`, Maße wie „Öffnen mit“; niri malt dem
Fenster keinen Grund unter (`draw-border-with-background false`), sonst färbt
der Fokusring das Glas. Linke Spalte und Spielerleiste liegen eine Stufe über
der Mitte. Der laufende Titel steht in Akzentfarbe mit Abspielzeichen, sonst
trägt nur der große Abspielknopf den Akzent. Alben ohne Bild zeigen die Note auf
Kartengrund. Bis ein Strom beginnt, steht „Lädt …“ statt des Künstlers.

## Vorschau

Maße in `niwoe-tokens/src/preview.rs`. Das Fenster ist das Blatt, deckend und ohne
Titelleiste; es behält die Linie schwebender Fenster, sonst verschwindet dunkles
Blatt auf dunklem Fenster. Die Leiste schwebt darüber, nur solange die Maus im
Fenster ist. Quelltext hat vier Töne: Text, gedämpft (Kommentare), Akzent
(Schlüsselwörter), Grün (Werte). Der Punkt hinter dem Namen heißt: nicht gespeichert.

PDF-Seiten sind weiß, auch im dunklen Design; Markierungen darauf sind kräftiger
(`paper_mark`). Was man mit markiertem Text tun kann, steht als kleine Leiste darunter.

## GTK- und Qt-Programme

Fremde Programme bekommen dieselben Farben, Breeze und Inter. Alles wird aus
dem Theme erzeugt (`niwoe-shell/src/theme_export`), Mischfaktoren stehen in
`niwoe_tokens::Toolkit`.

- GTK3 und reine GTK4-Programme: GTKs eingebautes Theme (Adwaita, Default),
  mit der Palette neu eingefärbt. Je Modus ein Theme, `Yaru-NIWOE-Dark` und
  `Yaru-NIWOE-Light`, dazu je ein zweiter Name für neue Farben im selben Modus: GTK lädt nur bei einem neuen Namen neu.
  Am Anfang des Namens erkennt Firefox, dass hinter die Fensterknöpfe ein Kreis gehört.
- Fensterknöpfe fremder Programme zeigen unsere Zeichen (`theme_export/signs.rs`), aus derselben Zeichnung wie die eigenen.
- Offene Programme mit libadwaita (Dateien) nehmen eine neue Farbwelt erst nach dem nächsten Start an; hell und dunkel sofort.
- libadwaita: Farbvariablen für beide Modi in `~/.config/gtk-4.0/gtk.css`,
  Auswahl über `prefers-color-scheme`. Die Datei teilen sich alle Desktops,
  deshalb schreibt NIWOE sie nur, solange sie fehlt oder von NIWOE stammt.
- Qt5 und Qt6: qt5ct und qt6ct mit Farbschema `NIWOE`, Stil Fusion.
- KDE-Programme: `kdeglobals` aus dem NIWOE-Ordner.
- Die Einstellungen gelten nur in der NIWOE-Sitzung: GSettings über das
  Keyfile-Backend statt dconf, Qt über `QT_QPA_PLATFORMTHEME=qt6ct`.

## Ruhe statt Live-Werte

- Keine Live-Anzeigen von CPU, RAM, Temperatur oder Netzlast, weder in der
  Leiste noch im Hub. Das zeigt das Programm Ressourcen.
- Leiste und Hub zeigen nur Werte, die sich durch Ereignisse ändern (Netz,
  Ton, Akku). Neu gezeichnet wird nur bei einer Änderung.
- Hardware-Angaben (Prozessor, Grafik, Speicher, Datenträger) stehen statisch
  im Hub und werden beim Öffnen einmal gelesen.

## Marke

Vom Nutzer am 20.12.2026 vorgelegt und abgenommen; Originale als SVG in
`assets/brand/`, Maße und Farben in `niwoe_tokens::brand`, gezeichnet
von `niwoe_ui::brand` (pixelgleich zu den SVG, Test `brand_svg`).

- **Wortmarke** NIW + OE: N, I und W als Striche mit runden Enden, das O
  als blauer Ring, das E als drei Balken, der oberste grün, der mittlere
  kürzer. Keine Schrift, sie wird gezeichnet. Farben je Grund: auf dunkel
  `#E6F6FF`, Ring `#4FC3F7`, Balken oben `#3DDC84`; auf hell `#12304F`,
  Ring `#2E9FDC`, Balken oben `#2FC274`; einfarbig, wo der Grund es
  verlangt (auf dem Akzentkissen der offenen Hub-Schaltfläche).
- Die Wortmarke steht nur in Boot, Willkommen, Login, Über (Seite
  „Übersicht“) und im Standard-Hintergrundbild (Entscheidung des Nutzers
  vom 20.12.2026: Wortmarke und die Beschriftungen SHELL, COMPOSITOR,
  KERNEL bleiben im Bild).
- **Zeichen „OE“** (Ring und drei Balken) ist das Logo. Es ist die
  Hub-Schaltfläche der Leiste: in den Markenfarben des Modus; offen liegt
  es auf dem Akzentkissen und ist dann ganz in der Buchstabenfarbe der
  Marke (die einfarbige Fassung), weil Ring und grüner Balken dort im
  hellen Modus auf 1,6:1 und 1,2:1 fielen. Ruhe, Zeiger, gedrückt und offen
  wie bei allen Knöpfen der Leiste. Bis 20 px Kantenlänge gilt die eigene
  16-px-Zeichnung (ganze Pixel, Balken als Rechtecke), darüber die große.
- Der Kompass ist Bildmotiv des Hintergrunds, kein Logo. Sonst verwenden
  die Leiste und ihre Knöpfe neutrale funktionale Symbole.
- Grün ist im Zeichen erlaubt, sonst nur Statusfarbe (siehe „Farbe“).
  Ring und grüner Balken erreichen auf hellem Grund nur 2:1 bis 2,4:1
  (Markenfarben, keine Schrift; Messwerte in `docs/messwerte.md`).

## Skalierung und mehrere Monitore

- Layout, Eingabe und alle Maße der Tokens sind logische Pixel. Gezeichnet
  wird in physischen Pixeln: `niwoe_ui::scale` hält den Maßstab des
  laufenden Zeichnens (Schritte von 1/120), die Grundfunktionen lesen ihn
  und rastern Schrift, Symbole, Radien und Schatten in dieser Größe. Nichts
  wird aus einem kleineren Bild vergrößert. Bei 100 % ist jede Umrechnung
  die Identität.
- Den Maßstab liefert `niwoe_sys::hidpi` je Fläche: `wp_fractional_scale_v1`
  mit `wp_viewporter`, ohne diese Protokolle der ganzzahlige
  `buffer_scale`. Jedes Zeichnen betritt zuerst den Maßstab seiner Fläche
  (`enter()`); `LayerSlot::show` prüft das in Debug-Builds.
- Leiste und Hintergrundbild gibt es auf jedem Monitor, jeweils in dessen
  Maßstab (`wayland/screens.rs`). Die Leiste zeigt die Arbeitsbereiche ihres
  Monitors.
- Alles andere gibt es einmal. Per Klick öffnet es sich auf dem Monitor der
  geklickten Leiste, per Tastatur auf dem fokussierten. Benachrichtigungen
  und Einblendungen erscheinen auf dem aktiven Monitor.
- Sperre und Login decken jeden Monitor in dessen Maßstab ab; das
  Eingabefeld des Logins steht nur auf einem.
- Die Helligkeit des eingebauten Bildschirms hat einen Regler unter Einstellungen → Anzeige und bei ihren Tasten
  dieselbe Einblendung wie die Lautstärke. Ohne regelbaren Bildschirm fehlt der Regler.
- Einstellungen → Anzeige zeigt ab zwei Monitoren ihr Bild im Kleinen:
  Klick wählt, Ziehen ordnet an, vier Knöpfe tun dasselbe ohne Maus.
  Zwischen Monitoren gibt es nie eine Lücke oder Überlappung
  (`output_layout.rs`); neue Skalierung, Auflösung oder Drehung rückt die
  Nachbarn nach. Auch die Anordnung gilt erst nach „Behalten“.

## Fertige Symbole

Vom Nutzer bestellt am 28.12.2026: nichts selbst bauen, was es fertig gibt.
Seit 31.12.2026 Breeze statt Papirus; nur unsere eigenen Programme haben
eigene Symbole (`assets/icons`): abgerundete Kachel mit Verlauf, weißes
Zeichen, je Programm eine Farbe. Lesbar ab 22 px.

- Programme, Ordner und Dateitypen kommen aus dem Icon-Theme (Breeze), in der
  Leiste und in „Öffnen mit“ (`niwoe-portal/src/icons.rs`).
- Kein Kasten dahinter. Bis ein Symbol geladen ist, bleibt der Platz leer; ein
  Liniensymbol steht nur dort, wo das Theme keines hat.
- Die einfarbigen Liniensymbole der Bedienelemente (`effect::Symbol`) bleiben.

## Leistung

- Statische Flächen zeichnen nur auf Ereignis neu.
- Icons, Schriften, Schatten und Assets werden nach Identität, Theme und
  Skalierung gecacht. Jede neue visuelle Funktion nennt Schlüssel,
  Invalidierung, Obergrenze und Lebensdauer.
- Neue Animationen oder Effekte brauchen eine Spezifikation und Belege auf
  echter Hardware.

## Prüfung

Darstellung in beiden Modi prüfen, jeweils mit hellem und dunklem
Hintergrundbild: leere, volle, lange, fehlerhafte und
fokussierte Zustände, bei 1366×768 und 1920×1080 und den verfügbaren
Skalierungen.
