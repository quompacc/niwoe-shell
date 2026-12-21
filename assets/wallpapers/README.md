# Hintergründe

NIWOE liefert genau zwei Hintergrundbilder aus, eines je Modus; es wechselt
mit dem Modus, auch im Login (Entscheidung des Nutzers, 21.12.2026: alle
übrigen Bilder sind entfernt; wer ein anderes Bild will, wählt es selbst in
Einstellungen › Hintergrund):

- `themes/dark/assets/wallpaper.png`: NIWOE dunkel, 3840 × 2400.
- `themes/light/assets/wallpaper.png`: NIWOE hell, 3840 × 2400.

Motiv: Kompass mit Ring in der Mitte, Leiterbahnen, Ranke, Wortmarke und die
Beschriftungen SHELL, COMPOSITOR und KERNEL (vom Nutzer am 20.12.2026
gewählt).

Herkunft: Entwürfe des Nutzers, `NIWOE_Wallpaper_hell.svg` und
`NIWOE_Wallpaper_dunkel.svg` (3840 × 2400, ohne Skripte und ohne Verweise
nach außen), mit librsvg 2.63 (ImageMagick 7.1, `magick RSVG:…`) in voller
Größe gerendert und verlustfrei als RGB-PNG gespeichert (`-alpha off`,
Kompressionsstufe 9). Bildschirme in 16:9 schneiden beim Füllen oben und
unten je 5 % ab; Wortmarke und Beschriftungen bleiben im Bild. Lizenz wie
das Repo: GPL-3.0-or-later.

Frühere Bilder (Quompass TwistGreen, Alpine Dawn, die helle invertierte
Fassung) stecken nur noch in der Git-Geschichte. Eine kleine Bilderserie
des Nutzers kann später dazukommen.
