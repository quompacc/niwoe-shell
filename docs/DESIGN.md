# NIWOE Designregeln

Auszug der zeitlosen Regeln aus `docs/niwoe_design_manifest.md` in
`niwoe-desktop` (Stand `9e5b035`). Räume, Loge, Mockup-Abläufe und die alte
Compositor-Dekoration sind gestrichen.

## Eine Designquelle

- Jede Farbe, jeder Alpha-Wert, jede Geometrie, jeder Radius und jeder Effekt
  kommt aus `niwoe-tokens` (`Palette`, `Interaction`, `Elevation`, `Radius`)
  oder `niwoe-config`.
- Lokale Werte im Zeichencode sind verboten. Ausnahmen nur in Assets oder Tests
  mit begründetem `guard:allow`.
- Der `design_guard` erzwingt das und bleibt grün.

## Theme

- Genau ein Produkt-Theme: dunkelgrün. Es prägt Leiste, Hub, Einstellungen und
  Ersteinrichtung.
- Keine Theme-Auswahl. Eine helle Variante bräuchte eine neue
  Produktentscheidung und eine eigene Abnahme.

## Farbe

- Tiefe, entsättigte Grünflächen, warmes Off-White, zurückhaltendes
  Messing/Gold.
- Gold markiert nur die wesentliche Aktion.
- Inaktive Icons und Konturen sind neutral.
- Status hat eigene semantische Farben und immer zusätzlich Text oder Icon,
  nie nur Farbe.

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
- Leiste 48, Controls mindestens 40, Formularfelder 44.
- Radien 4 / 8 / 12.
- Alle Maße sind zentrale Tokens.

## Typografie

- Sans-Größen 12 / 14 / 18 / 28.
- Serif nur für große Überschriften. Das UI muss auch ohne Serif vollständig
  lesbar sein.

## Kontrast und Fokus

- Text mindestens 4,5:1, große Schrift und wesentliche Grenzen mindestens 3:1,
  gemessen auf der zusammengesetzten Fläche.
- Dekorative Konturen und notwendige Controlgrenzen sind getrennte Rollen.
- Fokus: zusätzlicher Rahmen von 2 Pixeln mit 4 Pixeln Innenabstand. Auf
  gefülltem Akzent in der kontrastierenden Vordergrundfarbe.

## Material

- Glas und Unschärfe kommen vom Compositor (niri-Regel für die Ebenen
  `niwoe-*`), nicht aus einer eigenen Shell-Tönung.
- Hintergrundbild und Illustrationen sind keine pro Frame berechneten Effekte.
  Die UI bleibt auch ohne sie lesbar.

## Marke

- NIWOE-Wortmarke nur in Willkommen, Login und Über.
- Kein Kompass-Logo. Leiste und Hub-Schaltfläche verwenden neutrale
  funktionale Symbole.

## Leistung

- Statische Flächen zeichnen nur auf Ereignis neu.
- Icons, Schriften, Schatten und Assets werden nach Identität, Theme und
  Skalierung gecacht. Jede neue visuelle Funktion nennt Schlüssel,
  Invalidierung, Obergrenze und Lebensdauer.
- Neue Animationen oder Effekte brauchen eine Spezifikation und Belege auf
  echter Hardware.

## Prüfung

Darstellung im dunkelgrünen Theme prüfen: leere, volle, lange, fehlerhafte und
fokussierte Zustände, bei 1366×768 und 1920×1080 und den verfügbaren
Skalierungen.
