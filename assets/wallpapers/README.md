# Hintergründe

Die Standardhintergründe sind die NIWOE-Bilder mit Kompass, Leiterbahnen,
Ranke, Wortmarke und den Beschriftungen SHELL, COMPOSITOR und KERNEL, die
Fassung mit Ring in der Mitte (vom Nutzer am 20.12.2026 gewählt; es ist das
bisherige Quompass-Bild, jetzt mit Schrift). Jeder Modus hat sein Bild, es
wechselt mit dem Modus:

- `themes/dark/assets/wallpaper.png`: NIWOE dunkel, 3840 × 2400.
- `themes/light/assets/wallpaper.png`: NIWOE hell, 3840 × 2400.
- `quompass-hell-invertiert.png` (hier): helle, invertierte Fassung des
  früheren Quompass-Bilds, 3840 × 2160, als zusätzliche Auswahl.
  Installiert nach `/usr/share/wallpapers/niwoe/`, damit Einstellungen ›
  Hintergrund es findet.

Herkunft: Entwürfe des Nutzers, `NIWOE_Wallpaper_hell.svg` und
`NIWOE_Wallpaper_dunkel.svg` (3840 × 2400, ohne Skripte und ohne Verweise
nach außen), mit librsvg 2.63 (ImageMagick 7.1, `magick RSVG:…`) in voller
Größe gerendert und verlustfrei als RGB-PNG gespeichert (`-alpha off`,
Kompressionsstufe 9). Die SVG im Zip-Ordner `1_Wallpaper_aktuell` ergeben
dieselben Pixel. Bildschirme in 16:9 schneiden beim Füllen oben und unten
je 5 % ab; Wortmarke und Beschriftungen bleiben im Bild. Lizenz wie das
Repo: GPL-3.0-or-later.

Die früheren Standardbilder (Quompass TwistGreen, dunkel 3840 × 2160 und
hell 3840 × 2400, gewählt am 19.12.2026) stecken in der Git-Geschichte.

Die PNGs sind verlustfrei gespeichert.

# Alpine Dawn

`niwoe-alpine-dawn.png`: generated with the built-in image_gen tool on
2026-09-23, copied into the project and selected on the Fedora test desktop
at the user's request. No UI, branding or text is baked into the wallpaper.
Cloud structure reaches the top edge so panel transparency/blur can be judged.

Final generation prompt:

> Create one production desktop wallpaper, landscape 16:9, ideally 2560x1440.
> Stylized cinematic natural landscape: dark desaturated forest-green mountain
> ridges, layered rocky silhouettes and a quiet lake, soft warm ivory/gold dawn
> light in textured clouds. NIWOE desktop visual direction: near-black greens,
> muted olive, restrained warm gold. Detailed but calm, no oversaturation.
> Essential for judging translucent glass desktop UI: preserve visible
> medium-scale cloud contours and alternating light/dark structure ALL THE WAY
> to the TOP EDGE (a 48px top panel will overlay this), also on the upper right.
> Do not leave the top as an empty flat gradient. Mountains should have crisp
> silhouettes, distant ridges soft with atmospheric depth, subtle water
> reflections. No text, no logos, no compass, no border, no UI, no icons,
> no mockup frame. Deliver only the wallpaper artwork.
