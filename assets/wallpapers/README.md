# Hintergründe

NIWOE liefert ein Motiv aus, einmal je Farbwelt (`niwoe_tokens::World`) in dunkel und
hell; es wechselt mit, auch im Login (Entscheidung des Nutzers, 21.12.2026: alle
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

Die Bilder der anderen Farbwelten (`themes/mocha-dark` …, JPEG in Güte 95) sind daraus
umgefärbt, nur der Farbton dreht sich (31.12.2026):
`cargo run --release -p niwoe-wallpaper --example recolour -- EIN.png AUS.jpg BLATT HAUPTTON SÄTTIGUNG`
mit 125 62 0.75 (Mokka), 190 292 1 (Tokyo Night), 100 158 0.75 (Wald) und 55 -12 0.85 (Abendrot).

Frühere Bilder (Quompass TwistGreen, Alpine Dawn, die helle invertierte
Fassung) stecken nur noch in der Git-Geschichte. Eine kleine Bilderserie
des Nutzers kann später dazukommen.
