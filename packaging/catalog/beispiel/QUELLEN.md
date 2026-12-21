# Quellen des Store-Katalogs

Erzeugt von `packaging/catalog/generate.py` (NIWOE) aus den Paketen der
offiziellen Void-Paketquellen. Jedes Paket wurde vor dem Lesen gegen die
SHA256-Summe im Index und seine Signatur (`.sig2`, von xbps vertrauter
Schlüssel) geprüft. Beschreibungen stammen aus der AppStream-Metainfo des
Programms und stehen unter deren Metadaten-Lizenz; Symbole stammen aus dem
Paket und stehen unter der Lizenz des Programms.

Stand: 2026-12-21. 5 Pakete; Beschreibung deutsch 3, englisch 1, ohne 1; mit Symbol 5, ohne 0.

`details.tsv`: Paket, Webseite, Metadaten-Lizenz, Beschreibung (Absätze
durch `\n` getrennt, Aufzählung mit „• “), Sprache (`de`/`en`). Pakete
ohne Beschreibung fehlen dort.

| Paket | Version | Lizenz des Programms | Metadaten-Lizenz | Beschreibung | Symbol | Webseite | Hinweise |
|---|---|---|---|---|---|---|---|
| gimp | gimp-3.2.8_3 | GPL-3.0-only | CC0-1.0 | `/usr/share/metainfo/org.gimp.GIMP.appdata.xml` (en) | `/usr/share/icons/hicolor/scalable/apps/gimp.svg` | Metainfo |  |
| calibre | calibre-9.14.0_2 | GPL-3.0-only | CC0-1.0 | `/usr/share/metainfo/calibre-gui.metainfo.xml` (de) | `/usr/share/icons/hicolor/256x256/apps/calibre-gui.png` | Metainfo | Metainfo calibre-gui.desktop statt calibre-ebook-edit.desktop, calibre-ebook-viewer.desktop |
| kdenlive | kdenlive-26.12.0_1 | GPL-3.0-or-later | CC0-1.0 | `/usr/share/metainfo/org.kde.kdenlive.appdata.xml` (de) | `/usr/share/icons/hicolor/scalable/apps/kdenlive.svg` | Metainfo |  |
| geany | geany-2.1_1 | GPL-2.0-or-later | – | – | `/usr/share/icons/hicolor/scalable/apps/geany.svg` | Void-Vorlage | keine Metainfo |
| gnome-mines | gnome-mines-48.1_1 | GPL-3.0-or-later | CC0-1.0 | `/usr/share/metainfo/org.gnome.Mines.metainfo.xml` (de) | `/usr/share/icons/hicolor/scalable/apps/org.gnome.Mines.svg` | Metainfo |  |
