# Medienspieler (`niwoe-player`)

Wunsch des Nutzers (23.12.2026): Filme und Musik im Stil der Bildvorschau, mit
einer Verträglichkeit wie VLC und so wenig Reibung wie möglich. Abgespielt wird
mit **mpv**; VLC-Oberflächen hängen an X11.

## Aufbau

- `niwoe-player` liest Thema, Aufbau, Schrift, Barrierefreiheit und Sprache und
  wird dann selbst zu `mpv` (`exec`). mpv allein bleibt, wie es ist, ebenso die
  Einstellungen des Nutzers in `~/.config/mpv`.
- Die Oberfläche ist `system/player/niwoe.lua`: Farben und Maße kommen als
  Optionen aus den Tokens (`Viewer`), nichts davon steht fest im Skript. Ein
  Test hält die Optionen von Starter und Skript gleich.
- **Ohne Netz:** Werden nur Dateien gespielt, läuft mpv in `bwrap` ohne Netz. Was
  „lied.mp3“ heißt, kann eine Liste von Adressen sein; der Absender einer Mail
  erführe sonst, wann sie geöffnet wird. Netz gibt es für Adressen und für
  Dateien, die sich als Liste ausweisen (`m3u`, `pls`, `xspf` …, Webradio).
  Wer in einen solchen Film eine Adresse zieht, bekommt sie darum nicht geladen;
  der Player ist dafür neu zu öffnen. Der Film läuft weiter, wenn das Programm
  endet, aus dem er geöffnet wurde.
- **Farbwelt:** Das Skript lässt `niwoe-player --other-colors` warten, bis der
  Nutzer andere Farben wählt, und nimmt sie im laufenden Film an.
- Argumente sind immer Dateien oder Adressen (`--`), nie mpv-Optionen.
- Fensterregel wie die Bildvorschau (`PICTURE_WINDOWS`), Kennung
  `org.niwoe.Player`.
- Gezeichnet wird nur, wenn sich etwas ändert; bei ausgeblendeter Leiste löst
  die laufende Zeit nichts aus.

## Verhalten

- Das Fenster ist das Bild. Ziehen verschiebt, Ecken ändern die Größe,
  Doppelklick und `F` schalten den ganzen Bildschirm, `Q` und Super + Q
  schließen, das Mausrad regelt die Lautstärke. Sonst gelten mpvs Tasten.
- Leiste: Zurück/Weiter (bei mehreren Dateien), Wiedergabe, Zeit mit Kapiteln,
  Lautstärke, Untertitel, Tonspur/Untertitel/Tempo, ganzer Bildschirm. Untertitel
  rücken über die Leiste.
- Untertitel sind anfangs immer aus (Wunsch des Nutzers, 30.12.2026), auch wenn welche
  daneben liegen oder im Film stecken. Der Knopf (und `V`) schaltet sie ein und aus und
  ist nur da, wenn es welche gibt; er nimmt zuerst die Sprache des Systems, das Menü
  wählt genau. Eingeschaltet bleiben sie es für die nächste Datei, und ein
  angefangener Film merkt es sich. Musik hat nie welche, auch wenn ein Text gleichen Namens daneben liegt.
- Dateien daneben bilden die Liste. Ein Film bleibt am Ende stehen, Musik
  spielt weiter. Filme gehen beim nächsten Öffnen dort weiter, wo sie aufhörten.
- Medientasten und Shell sehen den Spieler über `mpv-mpris`.

## Virtuelle Maschinen

Mit virtio-Grafik lässt mpvs neue Ausgabe `gpu-next` je Bild eine Datei offen
(`sync_file`) und hängt nach rund 40 Sekunden an der Grenze von 1024. Gemessen
mit mpv 0.42 und Mesa 26.2.8, auch mit `mpv --no-config`. Der Starter nimmt dort
`--vo=gpu`: konstant. Auf NVIDIA tritt es nicht auf (109 offene Dateien,
konstant); AMD und Intel sind nicht gemessen.

## Formate

mpv bringt über ffmpeg alle üblichen mit (H.264, HEVC, AV1, VP9, MPEG-2, WMV,
ProRes, AAC, MP3, FLAC, Opus, AC3, DTS, TrueHD, …) und liest DVDs. Es fehlen
H.266 und Schlüssel für Blu-ray.
