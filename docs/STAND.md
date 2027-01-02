# Aktueller Stand

Stand: 02.01.2027. Diese Datei hält fest, wo die Arbeit steht und was als
Nächstes kommt. Nach jedem größeren Schritt aktualisieren.

**Dieser Zweig ist Arch.** Die Fassung für Void ist eingefroren; was unten von Void, xbps und runit handelt, ist Verlauf.
Es gelten [pakete.md](pakete.md), [update-dienst.md](update-dienst.md), [login-und-boot.md](login-und-boot.md) und
[pflege.md](pflege.md).


## 0.41.2 (noch nicht veröffentlicht)

Erste Rückmeldung von einem echten Laptop (Acer, 15 Zoll, Full HD; 02.01.2027): Installation, WLAN und Akkuanzeige gehen.

- **Größe:** Bildschirme bis Full HD (längere Seite höchstens 1920 Punkte) bleiben bei 100 %. Vorher zählte nur die
  Punktdichte, ein Laptop mit Full HD bekam 125 %. Was in den Einstellungen gewählt ist, gilt weiter.
- **Helligkeit:** Regler auf der Seite „Anzeige“ für den eingebauten Bildschirm und eine Einblendung bei den Tasten, wie
  bei der Lautstärke. Beides geht durch `niwoe_ctl::backlight`; `niwoe-ctl brightness ±N` stellt selbst, damit die Tasten
  auch ohne Shell gehen. Die Anmeldung (niri mit eigener Vorlage) kannte und kennt diese Tasten nicht. Nie dunkler als 5 %. Bildschirme am Kabel haben keinen Regler (das wäre DDC/CI).

## 0.41.1 (veröffentlicht am 01.01.2027)

- Zed: Der Schalter „Light/Dark/System“ auf der Willkommensseite ersetzte unser Farbschema durch Zeds eigenes.
- Zed: Der leere Platzhalter von rustup galt als installierter `rust-analyzer`.
- Zed: Ein laufendes Zed übernahm Textgröße und Schrift nur beim ersten Wechsel; es verliert eine Datei, die ersetzt
  wird. Die Vorgaben werden deshalb überschrieben.

## 0.41.0 (veröffentlicht am 01.01.2027)

**Zed gehört zum System** (Wunsch des Nutzers, 01.01.2027): unverändert aus `extra`, wir bauen und patchen nichts. Die
Shell schreibt Farben und Vorgaben (`theme_export/zed.rs`): keine Nutzungsdaten, keine ungefragt geladenen
Sprachhilfen, unsere Fensterknöpfe. Erweiterungen gehen wie ab Werk. Claude liefern wir nicht mit, das entscheidet
jeder selbst. `tools/zed/check.py` meldet täglich, wenn eine neue Fassung von Zed Neues mitbringt ([zed.md](zed.md)).
`vulkan-swrast` kommt mit, sonst zöge Zed auf Rechnern ohne Vulkan-Treiber den von NVIDIA. Textdateien öffnet weiter
die Vorschau.

## 0.40.0 (veröffentlicht am 01.01.2027)

Erstes Audit über das Ganze (01.01.2027, Auftrag des Nutzers: gründlich, Sicherheit zuerst, auch Kleinigkeiten der
Optik). Fünf Prüfungen: Rechte und root, fremde Inhalte, Daten, Kompositor, Einheitlichkeit. Kein Weg zu root ohne
Zustimmung, keine Umgehung der Sperre und kein Ausführen von Code durch fremde Dateien gefunden. Behoben:

- **Kompositor:** Ein Programm konnte mit endlos verschachtelten Flächen die Sitzung beenden; stirbt der Sperrbildschirm,
  kommt immer ein neuer; offene Rechte-Dialoge schließen beim Sperren.
- **Rechte:** Der Dialog nimmt Berührung und Tasten erst an, wenn er zu sehen ist. Nach der Rückkehr zu einem Snapshot
  gelten die YubiKeys von heute. Root-Helfer enden mit dem Dialog. Kein Passwort in Speicherabbildern.
- **Daten:** Passwortmanager verliert und überschreibt nichts Ungespeichertes; Entwürfe überleben das Entfernen eines
  Kontos; eine unlesbare `config.toml` wird nicht ersetzt; die Datensicherung sagt, was fehlt, und liest monatlich zurück.
- **Fremde Inhalte:** Mails und Büro-Dateien, die das Programm lahmlegen oder den Speicher füllen sollten, tun es nicht
  mehr. Der Medienspieler spielt Dateien ohne Netz ([medienspieler.md](medienspieler.md)). Kein Passwort an
  Nachbarserver für Kontaktbilder, keine Makros und keine Adresslisten aus Mails. Abschottung ohne eigene Namensräume.
- **Aussehen:** Knöpfe überall volle Rundung in zwei Höhen (36, in Zeilen 32), ein Suchfeld, Namen der Farbwelten mittig,
  gleich breite Knopfreihen, lesbare Ziffern leerer Arbeitsflächen. Bildbetrachter und Medienspieler folgen der Farbwelt.
- **Neue Fenster nehmen niemandem die Tastatur weg** (Wunsch des Nutzers, eigener Kompositor, `acts.rs`): Die Tasten
  bekommt nur ein Fenster, das auf Klick, Eingabetaste, Leiste oder Tastenkürzel folgt oder zum selben Programm gehört.
  Sonst öffnet es sich hinter dem aktiven, und sein Strich in der Leiste wird gelb; ein Klick holt es nach vorn. Mit
  GTK-Fenstern im Probemodus gesehen: beim Tippen, nach der Eingabetaste, sieben Sekunden später und mit `present()`.
- **Nachprüfung der Korrekturen** (Frage des Nutzers nach Nebenwirkungen), davon behoben: Verschwand das Ziel beim
  monatlichen Lesen, galt die Sicherung als beschädigt; ein wegen Speichermangel beendetes restic startete jede Minute
  neu; Tastatur- und Arbeitsflächen-Einstellungen ersetzten eine unlesbare `config.toml` doch; beiseitegelegte Passwörter
  kommen beim Entsperren zurück oder werden jedes Mal genannt. Der Medienspieler ohne Netz griff nicht, wenn ein
  Programm die Datei als `file://` übergab (so machen es Mail und Dateien), und hätte den Film mit ihm beendet.
- **Code:** eine Stelle für versteckte Zeichen, Paketnamen und Speicherabbilder (`niwoe-sys`).

In der VM gesehen (Pakete 0.40.0 eingespielt): Anmeldung mit beiden Kompositoren ohne Warnungen, Ab- und Anmelden,
Rechte-Dialog mit nachgebildetem Stick, Sperre bei offenem Dialog (Dialog weg, Anfrage abgelehnt), Anfrage während der
Sperre (wartet bis zum Entsperren), Film ohne Netz samt Medientasten, Farbwechsel in Player und Bildbetrachter, PDF, Word
und gestaltete Mail in der neuen Abschottung, Rückkehr zu einem Snapshot mit inzwischen entferntem Stick (bleibt
entfernt). Die Angriffe auf den Kompositor wurden im Probemodus wiederholt. Nach der
Nachprüfung noch einmal eingespielt: Mail öffnet sich beim Tippen hinter dem Terminal (gelber Strich, Klick holt sie vor),
Firefox aus der Leiste und der Player aus dem Terminal bekommen die Tasten, der Film läuft ohne Netz und überlebt das
Terminal. Auf Hardware noch nicht geprüft.

Offen: Startbild und Protokoll des Paketdiensts sind nur deutsch; Fensterwahl und Arbeitsflächen-Karte im alten Stil;
Eingaben in den Einstellungen ohne Feldrahmen; Regler und Auswahllisten in mehreren Fassungen.

## 0.39.0 (veröffentlicht am 01.01.2027)

- **YubiKeys in den Einstellungen** (Wunsch des Nutzers, [yubikey.md](yubikey.md)): Benutzer → YubiKey, Sticks mit Namen
  hinzufügen und einzeln entfernen, je ein Schalter für sudo und den Rechte-Dialog. Ein neuer Stick verlangt immer das
  Passwort. Das Skript `niwoe-yubikey` ist jetzt ein kleines Rust-Programm (`crates/niwoe-yubikey`) mit denselben
  Befehlen; PAM und FIDO liegen nur noch einmal in `niwoe-sys`, für Sperre und Passwortmanager mit. In der VM mit einem
  nachgebildeten FIDO2-Stick gesehen: hinzufügen, derselbe noch einmal, falsches Passwort, falscher Stick, ohne
  Berührung, Schalter, Entfernen bis zum letzten (Dateien danach wie vorher), Aufruf von außerhalb der Sitzung
  abgelehnt. Mit einem echten YubiKey noch nicht geprüft.

## 0.38.3 (veröffentlicht am 01.01.2027)

- **Nach Ab- und Anmelden gilt unsere Portal-Zuordnung:** Ein auslaufendes Programm rief `xdg-desktop-portal` nach dem
  Abmelden zurück; ohne `XDG_CURRENT_DESKTOP` gestartet, las es `niwoe-portals.conf` nicht und blieb so bis in die nächste
  Sitzung: GTK-3-Dateiauswahl (bei 150 % unscharf) statt GNOMEs, und `Inhibit=none` aus 0.38.2 wirkte nicht. Jetzt beenden
  `start.sh` (eigener Kompositor) und `niwoe-session` (niri) übrig gebliebene Portale. In der VM mit eigenem Kompositor
  nachgestellt: vorher GTK, danach Nautilus; mit niri nur danach gesehen. Auf Hardware noch nicht geprüft.
- **Fett ist wieder fett:** Arch liefert Inter als Sammeldatei (`Inter.ttc`), gelesen wurde daraus immer der erste Schnitt.
  Seit dem Umzug auf Arch waren darum Titel nicht halbfett, die Uhr der Sperre nicht dünn und in der Vorschau weder Fett
  noch Kursiv zu sehen. Jetzt löst `niwoe-freetype/src/collection.rs` den gewählten Schnitt heraus; ein Test vergleicht
  Inter normal und fett. In der VM vorher und nachher gesehen: Vorschau, Einstellungen, Seitenleiste, Sperre (dort nur
  nachher). Anmeldung und Startbild nicht angesehen.

## 0.38.2 (veröffentlicht am 01.01.2027)

- **Videos halten den Bildschirm wach:** Firefox fragte beim Portal an, das die Bitte annahm und nichts tat
  (`Inhibit` über GTK braucht GNOMEs Sitzungsdienst). Jetzt `Inhibit=none` in beiden `*-portals.conf`, Firefox nimmt dann
  den Wayland-Weg. In der VM gesehen (Firefox 162, Sperre nach 20 s): vorher gesperrt trotz Video, danach nicht; ohne
  Video weiter gesperrt. Gilt nur, solange das Fenster zu sehen ist. Auf Hardware noch nicht geprüft.
- **Mail übernimmt die Farbwelt sofort:** Ein offenes Fenster blieb bei den alten Farben. Jetzt `look::follow` in
  `niwoe-client`, ein Test verlangt es von jedem Programm mit Fenster. In der VM gesehen.

## 0.38.1 (veröffentlicht am 01.01.2027)

- **Die Karte eines Kontakts hat Spalten** (Wunsch des Nutzers): links, was es ist, rechts die Angabe, je Art eine
  Fläche mit Symbol, größeres Bild. In Vorschaubildern gesehen, hell, dunkel, breit und schmal.
- **Zerteilte Nummern und doppelte Firmen werden beim Anzeigen geradegezogen** (Meldung des Nutzers, `cal/tidy.rs`):
  Manche Programme haben deutsche Nummern nach amerikanischem Muster gespeichert („017-000-00000“). Auf dem Server
  ändert sich nichts. Festnetznummern bleiben danach ohne Trennung, weil die Vorwahl sich nicht sicher erkennen lässt.
- **0.38.0 beim Nutzer:** Termine aus iCloud und alle Ansichten laufen, gestaltete Mails wachsen mit. Anlegen mit
  iCloud hat er noch nicht probiert.
  Die Lautstärkeanzeige stört nach Sprachaufnahmen nicht mehr (vom Nutzer bestätigt).

## 0.38.0 (veröffentlicht am 01.01.2027)

- **Termine anlegen, ändern und löschen** (Wunsch des Nutzers), auch ganztägig und mit Wiederholung; Einzelheiten und
  Grenzen in [mail.md](mail.md). Gegen einen eigenen Server mit erfundenen Terminen geprüft und in der VM gesehen, mit iCloud noch nicht.
- **Verschobene Termine einer Serie stehen nicht mehr doppelt da**, wenn das andere Programm ihnen eine eigene
  Versionsnummer gab (Fehler in `calcard`, beim Schreiben der Tests gefunden).
- **„Wiederholt sich“ steht nur noch bei Serien.** Bisher stand es bei jedem Termin, der seine Zeitzone beschreibt: auch
  die Uhrumstellung wiederholt sich. In der VM gefunden.
- **Die Lautstärkeanzeige kommt nur noch, wenn jemand dreht** (Meldung des Nutzers, 31.12.2026). Bluetooth-Kopfhörer
  wechseln beim Aufnehmen in den Headset-Modus mit eigener Lautstärke; der Ausgang kommt mit derselben Nummer zurück,
  und die Shell hielt das für eine Änderung von Hand. Zwei Sekunden nach dem Kommen oder Gehen eines Geräts oder Stroms
  zeigt sie jetzt nichts. Im Probemodus mit nachgestellten Ausgängen gesehen, mit echten Kopfhörern noch nicht.
  Die Tasten nahm die Anzeige nie weg, Klicks auf ihre Stelle fängt sie ab (ihr Regler lässt sich ziehen).
- **`zbus` 5.19.3** (RUSTSEC-2026-0752, 31.12.2026): ein Dienst konnte sich verklemmen. `niwoe-pkgd` war nicht
  betroffen (legt Objekte nur beim Start an), `niwoe-portal` schon, aber nur aus der eigenen Sitzung.

## 0.37.1 (veröffentlicht am 31.12.2026)

- **Fotos der Kontakte** (Wunsch des Nutzers; in der VM gesehen, auch der Umstieg von 0.37.0), dazu Chat- und Netzwerknamen, Jahrestage, Angehörige und Spitzname, die die
  Karte bisher wegließ. Gegen einen eigenen Server geprüft, der Bilder wie iCloud nur mit Passwort herausgibt; mit iCloud
  selbst noch nicht. Beim ersten Start werden die Kontakte einmal neu geholt.
- Das Öffnen, Zuschneiden und runde Zeichnen kleiner Bilder liegt jetzt einmal in `niwoe-scene::picture` (Musik und Mail).

## 0.37.0 (veröffentlicht am 31.12.2026)

- **Mail, Kalender und Kontakte getrennt** (Wunsch des Nutzers): schmale Leiste mit Symbolen, jeder Bereich mit eigener
  Spalte. Der Kalender hat Tag, Woche, Monat und Jahr, Kalenderwochen und einen kleinen Monat zum Springen.
- **Kontakte ansehen:** Liste mit Suche, Karte, von dort eine Mail beginnen, Nummern kopieren. In der VM mit erfundenen
  Kontakten gegen einen echten Server gesehen, auch die Umstellung der Datenbank von 0.36.0. Mit iCloud vom Nutzer verbunden, alle Kontakte sind da.
- **Bekannt:** `chrono-tz` (Begleiter von `calcard`) wird nicht mehr gepflegt, keine Lücke. Ausnahme in `deny.toml`; die
  Prüfung auf GitHub schlug deshalb bei 0.36.0 fehl. Neue Regeln eines Landes zur Sommerzeit kommen darüber nicht mehr an.

## 0.36.0 (veröffentlicht am 31.12.2026)

- **Kalender im Mailprogramm, erster Teil: ansehen.** Monatsblatt, Tag daneben, Kalender ein- und ausblenden, verbinden
  und trennen. Neue Abhängigkeit `calcard` mit Begleitern (Nutzer, 31.12.2026), GNOME Kalender/Kontakte nicht: eigener
  Datendienst und zweite Anmeldung. In der VM gegen einen echten Kalenderserver mit erfundenen Terminen gesehen, auch eine
  Änderung und den Ausfall des Servers. Mit iCloud am 31.12.2026 vom Nutzer verbunden, seine Termine sind da.

## 0.35.3 (veröffentlicht am 31.12.2026)

- **Kompositor:** Ein GNOME-Fenster, das man aus einer Bildschirmhälfte zieht, bleibt unter der Maus; vorher sprang es
  nach unten weg. Im Probemodus mit sieben Programmen nach links, rechts und oben gezogen. Nicht auf Hardware.

## 0.35.2 (veröffentlicht am 31.12.2026)

- **Mail:** Gestaltete Mails wachsen mit dem Fenster, bis zum Anderthalbfachen; vorher blieb das Bild bei 760 Punkten
  Breite stehen. Geschriebener Text behält seine lesbare Zeilenlänge. Tests und echte WebKit-Bilder, noch kein Fenster.

## 0.35.1 (veröffentlicht am 31.12.2026)

- **Scharfe Bildschirme:** Auf den Fensterknöpfen von GNOME-Programmen standen ab 150 % Breezes Pfeile statt unserer
  Zeichen (`theme_export/signs.rs`, Ordner `@2x` und `@3x`). Die Farbfelder unter „Aussehen“ zeigten nur eine Ecke.
- **Kompositor:** Wünscht ein Programm beim Öffnen maximiert oder Vollbild, gilt das jetzt; vorher ging der Wunsch verloren.
- **Prüfung auf Lücken:** kennt `vte3` unter Debians Namen.
- In der Test-VM bei 250 % gesehen. Nicht auf dem Rechner des Nutzers.

## 0.35.0 (veröffentlicht am 31.12.2026)

- **Wetter in der Leiste** (Wunsch des Nutzers): unten links, mit Karte für fünf Tage. Open-Meteo, von Haus aus aus, Ort
  von Hand unter „Zeit und Wetter“. Die Ton-Karte, die kein Knopf mehr öffnete, ist dafür weg.
- **Terminal:** Ptyxis statt kitty, mit einer Palette aus unseren Farbwelten. Der alte Pin „Terminal“ öffnet es.
- **Leiste umschalten:** Die Seite „Schreibtisch“ zeigte danach noch die vorige Wahl.
- **Von GNOME dazu:** Texteditor (statt FeatherPad), Taschenrechner, Ressourcen; alle über `niwoe-desktop`.
- **Farben:** GNOME-Programme bekommen unsere auch unter ihren älteren Namen (Ressourcen und Taschenrechner blieben weiß).
- In der Test-VM gesehen: Update von 0.34.1 mit altem kitty-Pin, Terminal und Texteditor in hell, dunkel und beim Wechsel,
  Wetter suchen, Karte, Link und aus, beide Leisten. Nicht auf dem Rechner des Nutzers.

## 0.34.1 (veröffentlicht am 31.12.2026)

- **Farbwelt in laufenden Programmen:** Firefox und andere GTK3-Programme blieben bei den alten Farben, wenn nur die
  Farbwelt wechselte (Nutzer). In der VM nachgestellt und behoben. Offene libadwaita-Programme erst nach dem nächsten Start.
- **Leiste unten:** Hub und Programme in der Mitte, unter der Karte des Hubs. Die Uhr wieder wie in 0.32.1, in beiden Leisten.
- **Maximiert:** Fenster behalten Abstand, runde Ecken und Schatten.
- **Fensterknöpfe:** in Firefox und GNOME-Programmen unsere Zeichen, aus derselben Zeichnung.

## 0.34.0 (veröffentlicht am 31.12.2026)

- **Dateidialoge:** GNOMEs eigene aus `nautilus` (Entscheidung des Nutzers), weitergereicht von
  `niwoe-portal`, ohne GNOMEs Portal. Dort bleibt sonst nur „Öffnen mit“ mit den Programmen aus dem Store. `niwoe-folder` ist aufgelöst.
- **GNOME-Programme:** Strich und Quadrat auf den Fensterknöpfen wie in unseren Fenstern, statt der Pfeile von Breeze.
- In der Test-VM gesehen (0.34.0-4): Update aus der laufenden Sitzung, Öffnen, Speichern, Zurückziehen, „Öffnen mit“,
  Sperre und Passwortfrage per Maus. Nicht auf dem Rechner des Nutzers.

## 0.33.0 (veröffentlicht am 31.12.2026)

- **Dateimanager:** GNOMEs `nautilus` statt `niwoe-files` (Entscheidung des Nutzers).
- **Bereitschaft:** Mit eingehängter Netzfreigabe brach das Einschlafen ab, wenn NetworkManager das Netz trennte, während
  eine Anfrage unterwegs war. Bei Rechnern mit Freigabe und Kabel bleibt das Netz nun an, bis alles steht
  (`system/network/niwoe-shares`, setzt Wake-on-LAN nur für „Magic Packet“). In der VM nachgestellt: vorher jeder Versuch
  gescheitert, danach keiner. Vor dem Schlafen zeichnet der Kompositor nichts mehr, damit NVIDIAs Treiber kein Programm
  hängen lässt; das ist auf echter Hardware noch nicht geprüft.
- **Drucker:** werden dauerhaft eingerichtet (CUPS „everywhere“ über cups-pk-helper). Vorher waren gefundene nur geliehen,
  und „Standard“ kam aus einer übernommenen Datei.
- **Store:** sagt vor der Passwortfrage, welches Programm ein anderes noch braucht.
- **Farbwelten:** NIWOE, Mokka, Tokyo Night, Wald, Abendrot, je dunkel und hell (`crates/niwoe-tokens/src/world.rs`), mit
  passendem Hintergrund. Eigene Themes gibt es nicht.
- **Ein Aussehen (Nutzer, 31.12.2026):** Fenster sind deckend, ohne Unschärfe. Die eckige Fassung ist weg, `corners` und die
  `square`-Zweige sind gelöscht. Es gibt einen Hub statt dreier (Hub, Startmenü, Suche in der Mitte). Die Leiste unten ist
  eine schwebende Insel aus den Teilen der oberen. Fensterknöpfe rund wie in GNOME, dort jetzt auch Minimieren und
  Vergrößern. Minimierte Fenster stehen auch in der oberen Leiste. In der Test-VM
  gesehen (0.33.0-3), das Symbol eines minimierten Fensters oben nur im Probemodus; noch nichts auf dem Rechner des Nutzers.
  Messung: `messwerte.md`.
- **Hub:** ohne Technik-Einträge (`NON_LAUNCHER_DESKTOP_IDS`).

## Pflege und Überwachung (30.12.2026)

Der Nutzer will keine großen neuen Funktionen mehr; wichtig sind Aktualität und bekannte Lücken binnen 72 Stunden, soweit
es an uns liegt. Pakete von Void flicken wir nicht selbst. Die tägliche Prüfung umfasst jetzt Shell, Kompositor, Stralar und
Installer (`SECURITY.md`). Ein roter Lauf wird am selben Tag angesehen, sonst gehen neue Funde darin unter. Regel zu WebKit:
[mail.md](mail.md). Die Basis zieht auf Arch um, der Nutzer bereitet es vor ([VORHABEN.md](VORHABEN.md)).

## Passwortmanager (begonnen 29.12.2026)

Entwurf angenommen. Der Kern `niwoe-vault` öffnet, ändert und speichert KeePass-Dateien, auch wenn ein anderes Gerät
inzwischen geschrieben hat ([passwoerter.md](passwoerter.md)). Das Fenster
`niwoe-passwords` zeigt und ändert sie: Baum, Suche, Einmalcode, Kopieren, Bearbeiten, Papierkorb, Generator. In der VM
unter niri geprüft, auch mit KeePassXC als zweitem Gerät; auf dem Rechner des Nutzers und unter dem eigenen Kompositor
nicht. Es legt auch neue Datenbanken an („Empfohlen“ oder „Manuell“) und erneuert alte. Paket `niwoe-passwords` im Metapaket, damit in jeder
Installation (0.29.0, veröffentlicht am 29.12.2026); `.kdbx` öffnet damit. In der VM
geprüft: Aktualisierung von 0.28.0 und verschlüsselte Neuinstallation von der ISO. Beide
Kompositoren zeigen das Fenster in Bildschirmaufnahmen schwarz.

Ebenfalls 0.29.0 (29.12.2026): Schatten ohne Ringe im dunklen Modus (`docs/DESIGN.md`),
wählbare Spalten in der Listenansicht (`docs/dateimanager.md`).

0.30.0 (veröffentlicht am 30.12.2026): Die Passwortdatenbank sperrt sich mit dem
Bildschirm (`docs/passwoerter.md`), in der VM geprüft. Hauptpasswort
ändern und Schlüsseldatei anlegen, Ordner umbenennen, löschen und zurückholen, Ablaufdatum
setzen, ebenfalls in der VM geprüft. Danach nach Wunsch des Nutzers: YubiKey.
Eigene Sicherheitsprüfung erledigt, Funde behoben. Die ISO dazu liegt nur lokal (`niwoe-os/out`).

Mail begonnen (30.12.2026, [mail.md](mail.md), [VORHABEN.md](VORHABEN.md)): `niwoe-mail` hat ein Fenster und richtet
Konten ein: findet die Server zu einer Adresse, prüft beide mit dem Passwort und legt es in den Schlüsselbund. In der
Probe mit echter Anbietersuche gesehen; in der VM an einem eigenen Testserver angemeldet. Der Nutzer hat am 30.12.2026 sein iCloud-Konto
auf dem eigenen Rechner eingebunden, das geht; andere Anbieter sind noch nicht mit echtem Konto geprüft. Paket
`niwoe-mail`, noch nicht im Metapaket, `mailto:` bleibt so lange bei Firefox.
Es holt die Mails ab und speichert sie verschlüsselt (Voids SQLCipher, Schlüssel im Schlüsselbund), hält sich mit IDLE
aktuell. Gelesen, markieren, verschieben und löschen gehen über Aufträge in der Datenbank zum Server. Das Fenster zeigt
Ordner, Liste und Mail; gestaltete Mails zeichnet WebKit in einer Sandbox ohne Netz und Bildschirm. Es schreibt,
beantwortet und sendet Mails, nie von selbst doppelt; Entwürfe liegen verschlüsselt auf dem Rechner. Anhänge
lassen sich öffnen und speichern (in der VM gesehen). Bilder aus dem Netz kommen auf Knopfdruck, in der VM gesehen
(`pictures.rs`). Die Suche findet beim Tippen, was hier liegt, und auf Wunsch, was nur beim Anbieter ist
(`store/search.rs`, `sync/find.rs`), ebenfalls in der VM gesehen, auch ohne WebKit. Verweise in Textmails führen weiter, Text lässt
sich markieren und kopieren. Der Nutzer probiert es und wartet
sonst auf den Umzug nach Arch Linux, den eine andere Sitzung macht. Was danach kommt, steht in
[VORHABEN.md](VORHABEN.md) („Nach dem Umzug auf Arch“). Nicht
ausliefern, solange WebKit so alt ist ([mail.md](mail.md)). Dateien startet für Dateimanager und Mail
`niwoe-client/src/launch.rs`. Text über viele Zeilen zeichnet `niwoe-scene/src/area.rs` für
Passwörter und Mail, Kopieren von Text macht `niwoe-client/src/clip.rs`. Das Menü der rechten Maustaste
zeichnen Dateien, Musik und Mail mit `niwoe-scene/src/menu.rs`. Zum Bauen braucht es `sqlcipher-devel`. Felder, Knöpfe
mit Wort und Zeilenumbruch und das Suchfeld zeichnet jetzt `niwoe-scene/src/input.rs` für alle (Maße: `niwoe_tokens::Input`).

Nach 0.30.3 (30.12.2026): Die Menüs der Shell (Schreibtisch, Programm im Hub und Startmenü, Leiste) zeichnet nur noch
`menu_card.rs`: Symbol und Schrift mittig, ringsum gleicher Abstand, Breite nach dem Text. Schrifthöhen folgen überall aus
der Schrift; `one_source.rs` lehnt von Hand gezählte ab. Geprüft bei 100, 125, 150 und 200 %.

Ebenfalls 0.30.3 (30.12.2026): Das ganze Aussehen kommt aus einer Quelle, und Dateien, Musik,
Passwörter und Vorschau teilen sich ein Fenster (`niwoe-client`; [DESIGN.md](DESIGN.md), „Eine Designquelle“).
Die Seitentaste „Zurück“ geht auch in Passwörtern, der Doppelklick auf den Kopf auch in der Vorschau. Verbindet sich ein
Bluetooth-Kopfhörer, wechselt der Ton dorthin; ohne eigene Wahl ist die Ausgabe des Mainboards vor HDMI/DisplayPort.
Lautstärkeregler wirken beim Ziehen. In abgetrennten Sitzungen und in der VM (Aktualisierung von 0.30.2) geprüft, nicht mit echtem Kopfhörer.
Dabei behoben: Der erste Klick auf ein Fenster, das unter der ruhenden Maus aufgeht, kam nicht an (Kompositor); das
Menü auf dem Schreibtisch hatte eigene Symbole und Zeilenhöhen.
Lock, Login und Passwortfrage haben noch gemeinsame Zeilen (`copies_guard`).

0.30.3 (veröffentlicht am 30.12.2026): Im Medienspieler sind Untertitel anfangs aus und haben einen eigenen
Knopf ([medienspieler.md](medienspieler.md)); Musik zeigt nie welche. Der Weg oben ist auch in Einstellungen und
Passwörtern anklickbar, die Einstellungen haben Zurück, Vor und Übersichten. Rechtsklick auf Programme im Hub (anheften).
Alle Grundordner fest unter „Orte“. Farben, Schatten und Fenstergrund stehen je an einer Stelle, der Test `one_source`
wacht darüber ([DESIGN.md](DESIGN.md)). In einer abgetrennten Sitzung des eigenen Kompositors durchgeklickt.

0.30.2 (veröffentlicht am 30.12.2026): Im Store führen Zurück und Vor (auch die
Seitentasten der Maus) durch das Gezeigte, und die Schritte oben sind anklickbar; „Zurück“ gab es bisher
nur als Aktion ohne Knopf. Der Kompositor trennt ein Programm nicht mehr, das kurz
nicht liest: Nur 4096 Bytes durften warten, eine schnelle Maus füllte das in einer Sekunde, und die Shell startete neu
(beim Nutzer am 30.12.2026, in der VM nachgestellt). Was die Shell dort aufgehalten hat, ist offen. NIWOE richtet YubiKeys jetzt selbst ein ([passwoerter.md](passwoerter.md)),
mit einem echten Stick und KeePassXC geprüft. Außerdem: Datenbanken mit YubiKey öffnen, speichern und
umstellen (`docs/passwoerter.md`). Geprüft mit nachgebautem Stick; der des Nutzers wurde nur
gelesen, beide Plätze sind belegt und keiner antwortet auf Fragen.

0.30.1 (veröffentlicht am 30.12.2026):

- **Zusammenführen mit Zufallstests** (`proptest`, nur für Tests; `niwoe-vault/src/merge_tests.rs`): Zwei Geräte ändern
  und speichern beliebig, nichts Eingetipptes darf fehlen. Gefunden und behoben: Ein Gerät konnte nicht mehr speichern,
  wenn nur der Verlauf woanders gewachsen war; Zurückgeholtes ging verloren, wenn ein anderes Gerät es vorher endgültig
  gelöscht hatte; zwei zugleich angelegte Papierkörbe. Danach 180.000 Abläufe ohne Fund (`PROPTEST_CASES`).
- **Medienspieler ohne Bild:** Grund wie in jedem Fenster (`surface` statt des dunkleren `background`), die Knöpfe liegen
  ohne eigene Fläche darauf. Über Film und Cover behalten sie eine. In der VM dunkel, hell und mit Film gesehen.
- **Vorschau** (Texte, Tabellen, PDF, 3D): derselbe hellere Grund, Regel in `docs/DESIGN.md`.
- **zbus 5.19.2, zvariant 5.15.2:** RUSTSEC-2026-0740 und -0741 (Absturz oder Speicher durch Nachrichten auf dem D-Bus).
- **glibc:** CVE-2026-136270 hat Void mit `glibc-2.41_2` behoben. OpenSSH 10.7 mit 50 CVEs fehlt in Void noch; `sshd`
  ist in NIWOE aus.

## Aus der Neuinstallation des Nutzers (29.12.2026, veröffentlicht mit 0.29.0)

- **Ordner im Home waren englisch:** `xdg-user-dirs` 0.20 aus Void sucht seine Übersetzungen relativ (`share/locale`) und
  findet sie nur aus `/usr`. `niwoe-session` ruft es vor dem Autostart von dort auf.
- **System hieß „Void Linux“:** `niwoe-os` setzt Name und Kennung (`iso/einrichten.sh`), hier heißt nur noch
  `GRUB_DISTRIBUTOR` NIWOE. „Dieses Gerät“ nennt NIWOE dann einmal statt zweimal.

## Nach dem Audit (29.12.2026, 0.28.9, veröffentlicht mit 0.29.0)

- **Sitzung:** Kommt der eigene Kompositor nicht hoch, läuft die Anmeldung mit niri weiter und die Shell meldet es
  (`niwoe-session`, `NIWOE_FALLBACK`). Er nimmt die Grafikkarte, an der ein Bildschirm hängt.
- **Zwei Welten, eine Frage:** `session_env::on_niwoe()`. Unter dem eigenen Kompositor schreibt die Shell keine
  niri-Dateien, ordnet keine Fenster über zwei Bildschirme und gibt Befehle einem Helfer (`wayland/orders.rs`), damit die
  Leiste nicht mit ihm hängt.
- **Einstellungen:** „Fenster: Nebeneinander / Frei“ (`general.side_by_side`) und die Namen der Arbeitsflächen wirken; er
  liest beides aus `config.toml`. „Spiegeln“ ist dort ausgeblendet, bis er es kann (Entscheidung des Nutzers). Die Seite
  „Tastenkürzel“ und der Hub zeigen seine Kürzel (`NiwoeKeys` auf der Leitung, Quelle `keys.rs` im Kompositor).
- **Sitzungsname:** unter niri jetzt `niri:NIWOE`, sonst nähme das Portal `niwoe-portals.conf`.
- **Freigabe:** Auch Programme, die den Bildschirm selbst abgreifen (wlr-screencopy), stehen als „Geteilt“ in der Leiste
  und lassen sich dort beenden.
- **Pakete:** `publish.sh` bricht ohne `niwoe-compositor` gleicher Version ab, `verify` prüft ihn mit, sein Quellstand steht
  in `/usr/share/doc/niwoe-compositor/source`.

## Eigener Kompositor im Installer (29.12.2026, 0.28.8, veröffentlicht mit 0.29.0)

Seit dem 29.12.2026 läuft der eigene Kompositor auf dem Rechner des Nutzers als Sitzung. Deshalb:

- Wo das Paket installiert ist, startet er, wenn der Benutzer nichts anderes gewählt hat. Die ISO bringt es mit, auch die
  Live-Sitzung läuft damit. Bestehende Installationen behalten niri.
- Neue Einstellung `keyboard_variant`: Die im Installer gewählte Variante gilt jetzt auch in der Sitzung, nicht nur im
  Login. Eine andere Belegung in den Einstellungen löscht sie.
- Fenster haben Schatten, mit den Werten aus `Elevation` wie unter niri.
- Der Pfeil zum Vergrößern bleibt nicht mehr stehen, wenn der Zeiger von der Kante auf ein Fenster oder die Leiste geht.
- Startmenü: sprang im eigenen Kompositor beim Öffnen von oben an seinen Platz. Der Kompositor antwortete schon auf das
  Schließen mit einer Größe, und das nächste Öffnen begann mit ihr. Mit 0.28.5 behoben.
- Programme, die ihren Rahmen selbst zeichnen (xdg-decoration `ClientSide`, so Stralar Studio), bekommen keine Knöpfe des
  Kompositors mehr darüber. Ausnahme kitty (`frameless`): bittet darum, zeichnet aber keine (fehlten in 0.28.6/0.28.7). Nach dem Verschieben eines Fensters geht der nächste Klick nicht mehr ins Leere, wenn die Maus
  stillsteht (0.28.6).
- Vorschau in der Taskleiste (Wunsch des Nutzers, 0.28.7): Beim Zeigen auf ein offenes Programm erscheinen seine Fenster
  als kleine Live-Bilder. Die Shell zeichnet nur die Karte und nennt die Plätze (`NiwoePreviews` auf der Leitung), die
  Bilder legt der Kompositor darauf (`previews.rs`). Unter niri bleibt der Programmname.
- Symbole: Legt Flatpak im Heim ein eigenes `hicolor` an, suchte die Shell nur noch dort, und Programme mit Symbol in
  `/usr/share/icons/hicolor` zeigten den Platzhalter. Jetzt gelten alle Orte eines Themas (0.28.6).
- Vom Login zum Desktop dauerte es auf dem Rechner des Nutzers (NVIDIA, zweimal 4K) am Morgen rund 11 s. Zwei Ursachen,
  beide mit Bildschirmen, die für nichts aus- und eingeschaltet wurden:
  - Der Kompositor schaltete beim Start alle aus. Jetzt bleiben sie an, nur nicht gebrauchte gehen aus: 0,4 s bis zum
    ersten Bild statt 6,5 s (dort gemessen, je ein Wert).
  - Wer endet (niri im Login, der Kompositor beim Abmelden), stellte den Zustand vor seinem Start wieder her. Dieser eine
    Aufruf hängt mit NVIDIA 3,1 s (dort gemessen). Der Login beendet sein niri jetzt mit SIGKILL, der Kompositor lässt die
    Bildschirme los. In der VM geprüft, auch falsches Passwort, Absturz des Logins und die niri-Sitzung; auf dem Rechner des
    Nutzers von ihm bestätigt. Das Abmelden aus der niri-Sitzung bleibt, wie es ist.

## Eigener Kompositor als Paket, Auswahl beim Anmelden (28.12.2026, 0.28.0, veröffentlicht mit 0.29.0)

Paket `niwoe-compositor` neben niri, eigenes Repo ([pakete.md](pakete.md)); der Login bietet beide Sitzungen an
([login-und-boot.md](login-und-boot.md)), niri bleibt voreingestellt.

- In der VM gesehen: Installation aus den Paketen, Neustart, Wahl mit Maus und Tasten, je Benutzer gemerkt, beide
  Sitzungen, Abmelden über Startmenü und Taste, X11-Programm, Mausfang in Firefox, Bildschirm freigeben mit Marke in
  der Leiste, Bildschirmfoto, Sperre, Schwebend im Hellen, Paket wieder entfernt (danach niri).
- Offen: echte Hardware (NVIDIA), Ruhezustand, Touchpad, Spiele, Installer.

## Gleiche Fensterleiste überall (28.12.2026, veröffentlicht mit 0.29.0)

Die Oberkante jedes Fensters kommt aus `niwoe-tokens::WindowBar`: Höhe 52, Knöpfe 32 ohne Abstand, Symbole 18. Daraus
lesen Dateimanager, Dateidialog, Vorschau, Bildbetrachter, Musik, Videoplayer und der eigene Kompositor. Die schwebende
Leiste der Vorschau ist damit weg, sie liegt bündig oben. Wer ein neues Fenster baut, nimmt diese Maße.

- Gebaut und getestet: 1855 Tests. Im eigenen Kompositor ohne Bildschirm bei Maßstab 1,5 nachgemessen: das Kreuz liegt
  in Dateimanager, Vorschau, Tabelle, Bildbetrachter und Knopfleiste gleich. Nicht gesehen: Dateidialog, Videoplayer;
  nicht in der VM, nicht auf echter Hardware.
- Offen: Musik hat gar keine Fensterknöpfe; Minimieren und Maximieren fehlen in allen eigenen Programmen.

## Einstellungen und Store als Fenster, kitty im selben Glas (28.12.2026, veröffentlicht mit 0.29.0)

Vom Nutzer bestellt: beide beweglich und oben wie der Dateimanager, eine Linie durch alle Programme, auch im Hellen.
Regeln: [DESIGN.md](DESIGN.md), „Fenster der Einstellungen und des Stores“.

- kitty hat genau die Fläche des Dateimanagers, die Knopfleiste hebt sich nicht mehr ab.
- Zwei Fenster, die zugleich offen sein können; die graue Karte hinter dem Store ist weg (Rückmeldung des Nutzers).
- Fensterknöpfe Minimieren, Vergrößern, Schließen in allen eigenen Programmen (DESIGN.md, „Fensterknöpfe“), Doppelklick
  auf den Kopf vergrößert. Im eigenen Kompositor jeder Knopf in jedem Programm geklickt; Musik und Dateimanager in einem
  niri-Fenster gesehen (ohne Minimieren). VM und echte Hardware noch nicht.
- Neu: `niwoe-ctl store open` und Einträge für beide in der Programmliste (`system/shell/`).
- niri: Regel in `config.kdl` (Glas), schwebend über `generated/appearance.kdl`. Das alte Programm-Menü im Hub, das
  nie mehr aufging, ist entfernt.
- Gesehen im eigenen Kompositor ohne Bildschirm, dunkel und hell: Aussehen neben dem Dateimanager, Verschieben, Breite
  ändern, Suchen, Wechsel in den Store, Hub daneben, Schließen. Unter niri, in der VM und auf echter Hardware noch nicht.

## Leiste als Starter (28.12.2026, 0.27.2)

Vom Nutzer bestellt: keine Bindung an Arbeitsflächen mehr, „ein normaler Starter“ wie
in KDE. Damit gibt es auch kein Springen mehr.

- Der Modus „Arbeitsflächen“ der Leiste, die Zuordnung von Programmen und ihre
  Einstellungen sind entfernt. Regeln: [DESIGN.md](DESIGN.md), „Programme und
  Arbeitsflächen“.
- Umstellung einmalig beim ersten Start (`pin_bound_programs`): Das erste Programm jeder
  Fläche wird angeheftet, die von NIWOE angelegten Flächen (Terminal, Internet …)
  entfallen, selbst benannte bleiben. Offene Fenster behält niri.
- Nebenbei gefunden: Beim Farbwechsel beendete die Shell ein kitty, das gerade erst
  startete (`SIGUSR1`). Sie fragt jetzt vorher, ob es das Signal annimmt.

- Ordner und Dateitypen kommen im Dateimanager und im Dateidialog aus Papirus, unsere
  gezeichneten Ordner sind entfernt.

Gesehen im eigenen Kompositor mit einer Kopie der echten Einstellungen: Umstellung,
Leiste, Terminal; Dateimanager mit Kacheln (dunkel) und Liste (hell). In der VM
unter niri mit zwei Bildschirmen: Umstellung nach frischer Anmeldung, Klick auf der
zweiten Arbeitsfläche öffnet dort ein Fenster, Rechtsklickmenü, Dateidialog. Auf echter
Hardware noch nicht.

## Sechs offene Punkte und das Mikrofon (26.12.2026)

Vom Nutzer bestellt, gebaut für 0.27.0:

- **Datensicherung:** „Ändern“ fragt, wenn es schon eine Sicherung gibt: welche
  fortsetzen, oder eine neue daneben. Gleich benannte Orte zeigen ihre Adresse.
- **Leere `resolv.conf`:** `system/NetworkManager/50-niwoe-resolv` lässt openresolv
  sie neu schreiben, sobald NetworkManager verbunden ist. Von Hand
  geschriebene Dateien bleiben. Im Container mit echtem openresolv geprüft.
- **Drucker:** Die Seite nennt den Grund (Papier, Toner, Klappe, keine Antwort),
  bei unbekannten Gründen die Meldung von CUPS.
- **Suchfelder** in Hub, Einstellungen und Store: Strg+A, C und X.
- **Mikrofon:** Zeichen in der Leiste, solange ein Programm mithört; die
  Schnelleinstellungen nennen das Programm. Die Stummtaste zeigt ihren Zustand.
- **Schrift fremder Programme** ist Inter 10 statt 11.
- **iPhone:** erschien nicht. Voids `usbmuxd` 1.1.1 wartet nach dem Abstecken
  manchmal endlos und antwortet dann niemandem. NIWOE bringt es mit der Korrektur des
  Herstellers mit (`packaging/usbmuxd`). Sofort hilft `sudo pkill -9 usbmuxd` und neu
  anstecken.
- **iPhone, zweiter Teil (0.27.1):** Es erschien, der Ordner blieb aber leer: Geöffnet
  wurde die Kamera von gvfs statt der Fotos. Die Seitenleiste bildet beide Adressen
  jetzt aus der Kennung. Am iPhone des Nutzers geprüft (iOS 27.3): Erkennung und
  Öffnen beider Orte durch den Code des Dateimanagers, noch nicht im Fenster.
- **Startbild:** Das Passwortfeld ist in „Kompakt“ eckig, ab dem nächsten Bau des
  Startabbilds. (Mit 0.33.0 wieder rund.)

In der VM gesehen: Sicherung an einen neuen Ort und zurück zur alten, leere
`resolv.conf` nach dem Verbinden wieder gefüllt, „Kein Papier“ mit einem
nachgestellten Drucker, Suchfeld im Hub, Mikrofon mit virtueller Quelle samt
Stummschalten, eckiges Passwortfeld beim Start. Am iPhone des Nutzers: Das alte
`usbmuxd` hängt nach einem künstlich abgebrochenen Empfang (949 Aufwacher je
Sekunde, wie auf dem Rechner), das reparierte beendet sich. Noch nicht: iPhone im
Dateimanager, ein echtes Mikrofon, die Stummtaste einer Tastatur, Druckergründe
echter Geräte.

## Dateimanager: geteilte Ansicht, neues Fenster nach einem Update (26.12.2026)

- Fund des Nutzers: Strg+N tat nichts. Das offene Fenster stammte von vor dem Update
  und suchte sein Programm unter dem Namen der gelöschten Datei. Behoben mit
  `niwoe_sys::own::program`, auch in der Vorschau; in der VM nachgestellt.
- Zwei Ordner nebeneinander mit F3, siehe seit 0.33.0 durch GNOMEs `nautilus` ersetzt.
- In der VM gesehen: F3 auf und zu, Klick und Tab wechseln, Datei hinüberziehen, über das
  Rechtsklickmenü kopieren, Änderungen von außen in beiden Ordnern, Strg+N. Nur mit
  automatischen Tests geprüft: schmale Fenster, Netzordner auf einer der Seiten.

## Eigene Prüfung der neuen Programme (26.12.2026)

Vier getrennte Durchgänge über Dateimanager, Vorschau, Musik, Datensicherung,
Passwortdialog und Paketdienst. Kein Weg am Passwort vorbei, keiner, auf dem
eine Datei etwas ausführt, ins Netz kommt oder andere Dateien liest. Alle
gefundenen Fehler sind behoben, fast jeder mit einem Test:

- **Nichts geht verloren.** Fragen, die von selbst erscheinen, nehmen erst
  nach 400 ms eine Antwort an, und Enter wählt bei ihnen das Ungefährliche.
  Beim Verschieben auf ein anderes Laufwerk geht am alten Ort nur, was
  unverändert angekommen ist. Unvollständige Archive gibt es nicht mehr.
- **Datensicherung:** Aufräumen betrifft nur das eigene Konto. Unterlaufwerke
  (btrfs) im Home-Ordner kommen mit; eingehängte Laufwerke weiterhin nicht.
- **Netzlaufwerke:** Ordner liest `niwoe-folder/src/crew.rs` in Fäden, von
  denen jeder hängen bleiben darf. `patient.rs` fragt höchstens 250 ms, ob es
  einen Ordner gibt. Ein Fenster, dessen Arbeit nicht aufhört, verschwindet
  nach zwei Sekunden, der Rest endet im Hintergrund.
- **Fremde Dateien:** SVG zeichnet immer der eigene Prozess `niwoe-preview
  --picture` (3 GB, 12 s). Was dort scheitert, wird bis zur nächsten Änderung
  nicht noch einmal versucht.
- **Zusammengelegt:** Ordner beobachten (`niwoe-sys/inotify.rs`), Tastatur und
  Fragen an das Portal (`niwoe-client`), Mount-Tabelle (`niwoe-sys/mounts.rs`).
  Akzente aus zwei Tasten gehen dadurch auch im Dateimanager, im Dateidialog
  und in der Musik. Weiter doppelt sind `window.rs` und `wl.rs` der Programme:
  Wayland verlangt sie je Programm, gemeinsam wären sie nicht einfacher.

Gebaut für 0.26.1. In der Test-VM gesehen: ein Server, der nicht mehr antwortet
(Lesezeichen, Klick darauf, weggehen, schließen), präparierte SVG- und
Tabellendateien, Umbenennen und Speichern mit Akzent, langer Name im
Passwortdialog, frische Anmeldung mit zwei Bildschirmen. Nur durch Tests
geprüft: Datensicherung, Verschieben zwischen Laufwerken, volle Platte. Offen:
echtes NAS, USB-Stick mit FAT oder NTFS, Monitor an- und abstecken.

## Wünsche vom 25.12.2026: Displays, Dateimanager, Videos

Reihenfolge des Nutzers: Displays, Bildschirmfoto, Dateimanager, dann Videos. Displays,
Bildschirmfoto und Dateimanager sind veröffentlicht, die Videos werden neu aufgenommen.

- [ ] **Ordnerbilder und Thunar (0.22.1):** Ordner sind gefüllt
  und zeigen ihr Thema (Musik, Dokumente …), im Dateimanager und im Dateidialog.
  Dateimanager in der VM gesehen, der Dateidialog nur in Testbildern, auf echter
  Hardware noch nichts davon geprüft.
- [x] **Displays:** Ein Hauptbildschirm trägt die einzige Leiste und die
  Arbeitsflächen. Der andere erweitert (Vorgabe) oder spiegelt; Schalter auf der
  Seite „Anzeige“, `displays = "extend" | "mirror"` unter `[general]`.
  Mit 0.20.0, **auf echter Hardware noch nicht geprüft**.

  *Erweitern* (`wayland/band.rs`): niri 26.04 hat je Bildschirm ein eigenes Band.
  Jede Arbeitsfläche hat deshalb auf dem nächsten Bildschirm immer ein Gegenstück
  in gleicher Reihenfolge (`niwoe-next-<id>`, in der Shell nirgends gezeigt). So
  bedeuten `Super + 1–9` und Bild auf/ab auf beiden dasselbe. Links wird zuerst
  gefüllt, der Rest geht an den Anfang des Gegenstücks. Wird links Platz, rückt das
  erste nach, außer von Hand nach rechts gelegte Fenster (Entscheidung des Nutzers,
  25.12.2026). `Super + Links/Rechts` und mit `Strg` gehen über die Kante. Vor jedem
  Schritt wird der volle Zustand von niri geholt, die Ereignisse hinken hinterher.

  *Spiegeln* (`mirror.rs`, `wayland/displays.rs`): `wl-mirror` aus Void, neue
  Abhängigkeit von `niwoe-desktop`, vom Nutzer freigegeben. Die Shell startet und
  überwacht es. niri beachtet dessen Zielangabe nicht, deshalb Fensterregel. Der
  gespiegelte Bildschirm steht bei x = 100000, damit der Zeiger nicht hinläuft.
  Void baut es ohne GBM: Die Bilder gehen über den Prozessor (Test-VM, 4K, ruhiges
  Bild: rund 8 % eines Kerns). Auf echter Hardware messen.

  Regeln für niri stehen in `generated/outputs.kdl` und nur, solange sie gelten:
  Beim Erweitern `open-focused false`, sonst ruckt das linke Band bei jedem neuen
  Fenster; den Fokus gibt die Shell. Während einer Vorschau wird nicht geschrieben.

  Fallen: niri legt nach dem Benennen der letzten leeren Arbeitsfläche keine neue
  an, erst beim Umordnen, und löscht eine leere namenlose beim Umzug. Daraus wurde
  im Test eine Endlosschleife; jetzt gibt es dafür eine Notbremse (`gave_up`).

  In der Test-VM (zwei 4K-Ausgänge) gesehen: beides samt Umschalten per Seite,
  Tasten über die Kante, Schließen, Minimieren, Vollbild, Bildschirm weg und wieder
  da, `wl-mirror` beendet, Sperre beim Spiegeln, Aufbau „Kompakt“ mit freien
  Fenstern. **Nicht geprüft:** echte Hardware, verschieden große Bildschirme (nur im
  Test), Ziehen mit der Maus, Hochkant. Ein dritter Bildschirm spiegelt mit, beim
  Erweitern gehört er aber nicht zum Band und fehlt in der Leiste. `niri msg output …
  off` hält nicht, weil die Shell danach die Konfiguration neu schreibt.
- [x] **Bildschirmfoto auf jedem Bildschirm** (mit 0.20.0): Beim Bereich blieb das Werkzeug auf dem Bildschirm, auf dem es
  aufging; der andere war nur abgedunkelt und wurde erst nach einem Klick benutzbar,
  ohne dass etwas darauf hinwies (Protokoll des Nutzers: kein Wechsel zu DP-3).
  Jetzt gehen Leiste und Auswahl mit dem Zeiger mit. Ein selbst gezogener Bereich
  bleibt, bis auf dem anderen Bildschirm neu gezogen wird. In der Test-VM mit zwei
  Bildschirmen bei 150 % gesehen (Bereich, Fenster, Bildgröße); auf echter Hardware
  nicht geprüft. Ein Bereich über beide Bildschirme hinweg geht weiterhin nicht.
- [x] **Rückmeldung zu 0.20.0 vom eigenen Rechner** (25.12.2026; in der Test-VM
  gesehen, mit 0.20.1, auf echter Hardware noch nicht geprüft):
  - Startmenü bei der ersten Anmeldung auf dem falschen Bildschirm: Es ging auf,
    bevor die Bildschirme bekannt waren. Jetzt wartet es und zieht mit der Leiste
    um, auch wenn der Hauptbildschirm später aufwacht.
  - Nach dem Schließen des letzten Fensters auf dem nächsten Bildschirm geht der
    Fokus auf das aktive Fenster des Hauptbildschirms (`go_back`).
  - Menüs der Leiste, Kalender und Seitenleiste schließen beim Klick daneben, auf
    jedem Bildschirm (`wayland/catcher.rs`); dieser Klick tut sonst nichts. Ein
    zweiter Klick auf das Symbol schließt sein Menü.
  - Hub, Einstellungen und Store bleiben neben der Seitenleiste offen, damit man sie
    fotografieren kann.
  - **Offen, liegt an niri:** Ein gekacheltes Fenster lässt sich an der Titelleiste
    nur hinüberziehen, wenn der Zug nach oben oder unten beginnt; seitwärts schiebt
    niri das Band (`src/input/move_grab.rs`, fest eingebaut, auch in main). Mit
    `Super` geht es immer. Lösung wäre ein Schalter in niri selbst;
    der Nutzer möchte dazu erst einmal keinen Vorschlag an niri.
- [ ] **Dateimanager** (mit 0.21.0, `niwoe-files`, seit 0.33.0 durch GNOMEs `nautilus` ersetzt): eigenes
  Programm statt Thunar. Entwurf, Reihenfolge und `usbmuxd` als neue Abhängigkeit
  vom Nutzer angenommen (25.12.2026):
  - [x] 1. Fenster, Seitenleiste, Ansichten und Menü. In der Test-VM gesehen: Ordner
    öffnen, Menü, Suche, Liste mit Details, Rahmen, hell und dunkel im Betrieb,
    neue Datei und neues Laufwerk erscheinen von selbst, Öffnen mit der
    Bildvorschau. Nicht geprüft: echte Hardware.
  - [x] 2. bis 6.: Menüs, Kopieren, Papierkorb, Rückgängig, Archive, Netz, Geräte,
    Thunar abgelöst (Nutzer, 25.12.2026: alle Schritte ohne Zwischenfrage).
    In der Test-VM gesehen: Rückgängig, Ziehen auf einen Ordner, zip mit Passwort
    packen und entpacken, 7z und tar.gz entpacken, Ausschneiden und Einfügen,
    Papierkorb und Wiederherstellen,
    „Kopieren nach …“ (nur der Dialog), Eigenschaften, Hintergrundbild, „Im Ordner
    zeigen“, Samba-Freigabe finden, anmelden und gemerktes Passwort, 1,6 GB darauf
    kopiert und verglichen, USB-Stick und LUKS-Stick, HEIC und Film als Vorschau.
    7z (mit Passwort) und tar.gz packen, ausgepackt gleich.
    **Nicht geprüft:** iPhone, Android und Kamera (nur gebaut), Anzeige bei langem Kopieren, „Mit Server verbinden …“ von Anfang bis
    Ende. Paket im Void-Container gebaut und geprüft (86 Prüfungen bestanden),
    Update von 0.11.2 in der VM gesehen. Auf dem Rechner des Nutzers nur die Netzsuche:
    NAS in 2,6 s gefunden.
- [x] **Maus sprang in die Bildmitte** (0.23.1; zwei Bildschirme, vom Nutzer am 25.12.2026
  gemeldet). niri setzt die Maus in die Mitte, sobald ein Befehl den Bildschirm
  wechselt. Zwei Auslöser: Ein mit der Maus gehaltenes Fenster gehört zu keiner
  Arbeitsfläche, die Shell hielt den zweiten Bildschirm für leer und ging zurück;
  sie wartet jetzt, bis das Fenster liegt. Und beim Wechsel der Arbeitsfläche
  schaltet sie beide Bildschirme; das geht jetzt vorher über `ext-workspace-v1`,
  das die Maus stehen lässt (`wayland/quiet.rs`). In der VM mit zwei 4K-Bildschirmen
  vorher nachgestellt und danach behoben gesehen. **Nicht geprüft:** echte Hardware.
- [x] **0.23.1 legte den Schreibtisch beim Anmelden lahm** (vom Nutzer am 25.12.2026
  gemeldet, behoben mit 0.23.2). Bei offenem Hub holte die Shell den Fokus auf die
  Arbeitsfläche von *vor* dem letzten Schritt zurück und machte ihn so rückgängig;
  jeder Versuch löste neue Ereignisse aus, ohne Ende. Traf zu, wenn der
  Hauptbildschirm nicht niris erster Anschluss ist. Jetzt wird der Stand frisch
  geholt (`focus_monitor`), ein nicht vom Nutzer gewechselter zweiter Bildschirm
  folgt dem Hauptbildschirm, und ein wirkungsloser Schritt wird nicht wiederholt
  (`stuck`). Belegt ist die Schleife durch das Protokoll des Nutzers; in der VM
  zeigte 0.23.1 denselben Ausfall (schwarzer Bildschirm, keine Eingabe), dort ohne
  Nachzählen im Protokoll. Mit der Korrektur drei frische Anmeldungen in Ordnung,
  null Wiederholungen. Auf echter Hardware vom
  Nutzer bestätigt (25.12.2026), auch die Maus.
  Lehre: Änderungen am Band immer auch mit frischer Anmeldung, beiden
  Bildschirmen ab der Anmeldung und vertauschtem Hauptbildschirm prüfen.
- [ ] **Vorschau** (`niwoe-preview`, [vorschau.md](vorschau.md)): eigenes Programm für
  Dokumente. Entwurf und `poppler`, `bubblewrap`, `pulldown-cmark` als neue
  Abhängigkeiten vom Nutzer angenommen (25.12.2026):
  - [x] 1. Text, Quelltext, Markdown; löst FeatherPad als Vorgabe ab. Mit
    0.23.0. In der Test-VM gesehen: Doppelklick im Dateimanager, tote Tasten
    und AltGr, Speichern in alter Kodierung (Windows-1252, CRLF), neuer Text mit
    „Speichern unter“, Rückfrage beim Schließen, Suche, Kopieren und Einfügen,
    Zurücknehmen, Änderung von außen, Verweis auf einen anderen Text, hell und
    dunkel im Betrieb, Datei mit 40 MB. **Nicht geprüft:** echte Hardware; die Karte
    bei eigenen und fremden Änderungen zugleich nur im Test.
  - Dabei gefunden: `xdg-open` öffnete Quelltext in Firefox, weil `file` andere
    Typnamen vergibt. Der Dateimanager startet das Programm jetzt selbst.
  - [x] 2. PDF (mit 0.23.0): lesen, markieren, kopieren, suchen, vergrößern,
    drucken; Poppler läuft je Aufruf in einer Abschottung (`bwrap`).
    In der Test-VM gesehen, hell und dunkel: Doppelklick, 300 Seiten durchsuchen, Kopieren,
    Vergrößern, Druckdialog über dem Fenster, Datei neu geschrieben und gelöscht,
    beschädigt, mit Passwort. **Nicht geprüft:** echter
    Drucker, echte Hardware.
  - [x] 3. 3D (26.12.2026, mit 0.24.0): STL, OBJ und 3MF, gedreht mit
    der Maus, eigener Zeichner ohne neue Bibliothek; `7zip` entpackt 3MF in der
    Abschottung. In der Test-VM gesehen: Doppelklick auf 3MF, STL mit einer Million
    Dreiecken und OBJ, Drehen, Mausrad, Verschieben mit der rechten Taste. Hell
    nur als Testbild. Vom Nutzer angesehen und so angenommen (26.12.2026).
    **Nicht geprüft:** Touchpad.
  - [x] 4. Bilder: `niwoe-viewer` ist Modul `picture` der Vorschau, das Paket
    entfällt (`replaces`, Ablösung im Container mit Musterpaketen geprüft). Eine
    Leiste oben wie bei PDF statt Name, Schließen und Fußleiste. ffmpeg und
    heif-dec laufen jetzt in der Sandbox. In der Test-VM gesehen: Doppelklick, neun
    Formate, Blättern, Drehen, Vollbild, Ziehen an der Leiste, Bilder und Text
    zusammen geöffnet, Anmeldung mit zwei Bildschirmen. Nicht gesehen: JPEG XL,
    Größe ziehen, echte Hardware. Mit 0.25.0.
  - [x] 5. Word und Excel als Ansicht, kleine Vorschau rechts im Dateimanager
    (26.12.2026, mit 0.25.0): docx, xlsx, odt und ods, ohne neue Bibliothek und
    ohne LibreOffice gelesen. Ein Klick zeigt die Datei rechts, ein Doppelklick
    öffnet sie; Word und Excel gehen in LibreOffice auf, wenn es installiert ist.
    An 19 fremden Dateien aus den Prüfsammlungen von POI, pandas und LibreOffice
    angesehen. In der Test-VM gesehen: beide Wege nach LibreOffice (mit einem
    Platzhalter), „LibreOffice holen“, alle Vorschaubilder. **Nicht geprüft:**
    das echte LibreOffice, Vorschaubilder im Dateidialog, echte Hardware.
  - [x] CSV als Tabelle in der Vorschau, nur Ansicht (26.12.2026, mit 0.26.0). In der Test-VM
    gesehen: Vorschaubild, ein Klick, Doppelklick.
- [x] Texte in Dialogen gekürzt (Wunsch des Nutzers, 26.12.2026, mit 0.26.0): Passwortdialog,
  Sperre, Login, Dateimanager, Dateidialog, Hub, Einstellungen, Store. Regel in
  `docs/DESIGN.md`, „Texte in Dialogen“. Der Pfeil im Passwortfeld nimmt auf der
  Sperre und im Passwortdialog jetzt Klicks an. In der Test-VM gesehen: Login,
  Sperre und Passwortdialog mit falschem und richtigem Passwort. Die übrigen
  Dialoge nur als gezeichnete Bilder. Auf echter Hardware nicht geprüft.
- [x] **Beim Aufnehmen gefundene Fehler der Shell** (25.12.2026, in der Test-VM
  nachgestellt und behoben gesehen, mit 0.21.0):
  - Die Uhr der Leiste ging bis zu eine Minute nach: `libc::time()` liefert direkt
    nach dem Wecken noch die alte Sekunde. Jetzt `local_time::unix_now()`.
  - Wurde der Hub geschlossen, bevor niri geantwortet hatte, öffnete er sich bis
    zum Neustart der Shell nicht mehr (`LayerSlot::emptied`).
  - Nach dem Schließen über sein Symbol ging der nächste Klick ohne Mausbewegung
    verloren (`press_after_hub`).
  - Nach einem Wechsel zwischen Hell und Dunkel zeigte der offene Hub Platzhalter
    statt der Programmsymbole (`reload_launcher_icons`).
- **Frage nach dem Aufbau bei der allerersten Anmeldung** (Nutzer, 25.12.2026, für
  Umsteiger von Windows und Mac): Karte „Wie soll dein Desktop aussehen?“ mit
  „Schwebend“ und „Kompakt“, stellt sofort um (`welcome_view.rs`,
  `wayland/welcome.rs`, DESIGN.md). Gebaut, 1712 Tests; in der Test-VM gesehen: hell,
  dunkel, Maus, Tasten, zweite Anmeldung fragt nicht mehr. Auf echter Hardware nicht
  geprüft, mit 0.22.0. Wer nie einen Aufbau gewählt hat, wird nach dem
  Update einmal gefragt.
- [x] **Geöffnete Dateien bleiben auf der Arbeitsfläche, auf der man ist** (vom Nutzer
  gemeldet, 25.12.2026; in der Test-VM nachgestellt und behoben gesehen, mit
  0.21.1): Ein Film aus dem Dateimanager ging unsichtbar auf „Medien“ auf, weil
  niri per Regel jedes Fenster des Players dorthin schickte. Die Regel gibt es nicht
  mehr (`generated/workspaces.kdl` hat nur noch die Namen). Die Shell merkt sich, was
  sie selbst startet (Hub, Leiste, Tasten, Autostart, `workspace_bar::Started`), und
  bringt nur dessen erstes Fenster auf seine Fläche, auch wenn man inzwischen
  weitergegangen ist; mitgezogen wird man dabei nicht. Gilt in beiden Aufbauten.
- [ ] **Neue Videos:** Eine neue Fassung liegt vor, ist laut Nutzer aber falsch
  aufgenommen (25.12.2026, Einzelheiten folgen). Die alten zeigen den alten Stand. Neu dabei sein sollen
  Medienspieler, Musik, Bildvorschau und der Betrieb auf echter Hardware
  (Konzept: niwoe-os `VIDEOS.md`).

## Schwarze Fläche in Chromium (25.12.2026): Ursache eingegrenzt, nicht behoben

Vom Nutzer gemeldet: Beim Diktieren auf claude.ai ist statt der Tonspur ein
schwarzer Balken. Auf dem Gerät des Nutzers mit einer eigenen Testseite
nachgestellt (Chromium 159.0.8154.58, NVIDIA 620.85.02, RTX 4070 SUPER, niri):
Schwarz wird eine 2D-Zeichenfläche, die mit `transferControlToOffscreen()`
abgegeben und mit `willReadFrequently: true` gezeichnet wird. Die Fläche auf
claude.ai ist abgegeben (dort abgefragt); dass sie `willReadFrequently` nutzt,
steht in der Meldung zur Desktop-App:
https://github.com/anthropics/claude-code/issues/119473. Dort auch unter
Hyprland mit NVIDIA, auf einer AMD-Karte im selben Rechner nicht. Es liegt also
nicht an NIWOE oder niri, sondern an Chromium mit NVIDIA unter Wayland.

| Start | Balken | Beschleunigung |
|---|---|---|
| wie von Void, auch ohne `--enable-gpu-rasterization` | schwarz | an |
| `--ozone-platform=x11` | richtig | an |
| `--disable-gpu` | richtig | aus |
| `--use-angle=vulkan` | richtig | aus (Vulkan startet nicht) |
| `--enable-features=Vulkan` | ganze Testseite leer | an |
| `--disable-accelerated-2d-canvas` | jede 2D-Offscreen-Fläche schwarz | 2D aus |

Ohne Wirkung: Zero-Copy, GPU-Speicherpuffer, Graphite, andere ANGLE-Wege,
`GBM_BACKEND`, Treiber-Umgehungen aus. Deshalb keine Vorgabe in NIWOE: Kein
Schalter hilft unter Wayland, ohne die Beschleunigung zu verlieren. In
Firefox stimmt die Tonspur (Nutzer, 25.12.); Standardbrowser ist dort jetzt Firefox,
Chromium bleibt für WebUSB (Android flashen). **Nicht geprüft:** Schärfe und
Bedienung mit X11 bei Maßstab 1,5. Nach Updates
von Chromium oder NVIDIA neu messen.

## Arbeitsflächen in der Leiste (24.12.2026, mit 0.19.0)

Am 28.12.2026 auf Wunsch des Nutzers wieder entfernt, siehe oben „Leiste als Starter“.

## Mikrofon (24.12.2026, mit 0.19.0)

Vom Nutzer gemeldet: keine Toneingabe. Das Mikrofon seines Bluetooth-Kopfhörers
war da und gewählt, aber `wpctl status` nennt es unter „Filters“ (WirePlumber
hält einen Platzhalter und schaltet erst bei einer Aufnahme auf Headset um), und
die Shell las nur „Sources“. Jetzt wird es erkannt. Neu: Pegel, Stumm und
„Mikrofon testen“ auf der Seite Ton (vier Sekunden, nur im Speicher, keine
Datei), Wahl und Stummschalten in der Seitenleiste. In der Test-VM mit einem
nachgestellten Gerät unter „Filters“ gesehen: alles davon, auch der Hinweis bei
Stille. Vom Nutzer am 25.12. auf seinem Gerät bestätigt; auch das Diktieren in
Chromium geht.

## Eckig in „Kompakt“ (24.12.2026, in 0.18.0)

Wunsch des Nutzers: Der neue Hub war eckig, Einstellungen, Dateidialog und
andere noch rund. Jetzt bestimmt der Aufbau die Form in allen Programmen,
Regeln in DESIGN.md. Die Shell hinterlegt die Form für die Anmeldung neben dem
Modus (`/var/lib/niwoe/appearance/<uid>/corners`). In der Test-VM gesehen:
Kompakt dunkel mit Startmenü, Seitenleiste, Einstellungen, Store, Kalender,
Rechtsklickmenü, Meldung, Dateidialog, Musik, Vorschau, Player, Bildschirmfoto,
Passwortfenster, Sperre und Anmeldung; Schwebend mit Einstellungen, Hub, Musik
(auch hell) und Anmeldung; Umschalten bei offener Musik in beide Richtungen.
**Nicht geprüft:** echte Hardware.

## Musiksammlung (24.12.2026, in 0.16.0)

Neues Programm und Paket `niwoe-music` ([musik.md](musik.md)): Alben, Künstler,
Titel, Wiedergabelisten, eigene Ordner auch vom NAS, YouTube nur mit Ton.
In der Test-VM gesehen: Schwebend hell, Kompakt dunkel, Wechsel auf Hell bei
offenem Fenster, Albumseite, Abspielen, Weiter, Warteschlange, Suche,
Rechtsklick, neue Liste füllen, Ordnerdialog, YouTube suchen und hören,
Pause und Weiter über MPRIS, zweiter Start. Beim Spielen in 10 s: Programm 0,04 s,
mpv 0,07 s Rechenzeit; Speicher 26 MB und 79 MB. **Nicht geprüft:** echte
Hardware (hörbarer Ton, Kopfhörertasten), NAS, eine große Sammlung.

Beim Testen gefunden, behoben für 0.27.0: Ist `/etc/resolv.conf` **leer**, schreibt openresolv
sie nie wieder („signature mismatch“, im Container nachgestellt) und kein Name
wird aufgelöst, bis jemand `resolvconf -u` ruft. So stand es in der Test-VM seit
dem ersten Start. Vermutliche Ursache: Rechner hart ausgeschaltet, kurz nachdem
die Datei geschrieben wurde. Installation ohne Netz löst es nicht aus (geprüft).

## Wünsche vom 24.12.2026

Vom Nutzer auf echter Hardware (0.13.0) gesehen und gewünscht:

- [x] **Bluetooth verbindet nicht von selbst (in 0.14.1):** Die Shell koppelte, ohne den
  Adapter auf `pairable` zu stellen. Der Kernel macht dann aus jeder Kopplung
  eine ohne Speichern (`hci_io_capa_request_evt`), der Schlüssel war mit der
  Verbindung weg (gemessen: `Paired: yes, Bonded: no`, nach dem Trennen
  `Paired: no`). Jetzt nur während des Koppelns `pairable`. Dazu ruft die Shell
  bekannte Kopfhörer und Lautsprecher beim Anmelden und beim Einschalten des
  Adapters einmal. **Mit einem echten Gerät noch nicht geprüft;** es muss einmal
  neu gekoppelt werden.
- [x] **Karte zeigt das Gerät:** Die Kachel nennt das verbundene Gerät und folgt
  BlueZ-Ereignissen (`bluetooth_watch.rs`). Das Zuhören ist am echten Bus
  geprüft, der Name nur im Test.
- [x] **Seitenleiste** (Entwurf vom Nutzer angenommen, 24.12.2026:
  https://claude.ai/artifact/AkuE5eR6LP8bsqeg4d7ZXv), Beschreibung in
  DESIGN.md. In der Test-VM gesehen: Kompakt hell und dunkel, Schwebend dunkel,
  beide Bildschirme, Ausgabe wechseln, Regler, Hell/Dunkel, Nicht stören,
  Bildschirmfoto, Netzwerkseite, Meldung mit Knopf. Nur im Test:
  Bluetooth-Seite, WLAN-Liste, Mausrad (die VM hat keine Adapter).
- [x] **Suche raus aus der Leiste:** Alt + Leertaste, Mitte des Bildschirms.
- [x] **Passwortfenster (polkit)** mit Glas und Unschärfe.
- [x] **Bildschirmfoto über zwei Bildschirme:** Der Bereich lässt sich auf jedem
  Bildschirm wählen, aber nicht über beide hinweg.
- [x] **Ton folgt der Ausgabe:** Die Shell hört auf PipeWire
  (`pw-dump --monitor`) und zeigt Wechsel und Lautstärke sofort, auch die am
  Kopfhörer gestellte. Akkustand von Bluetooth-Geräten in der Seitenleiste.
  In der VM gesehen: Lautstärke und Wechsel der Ausgabe; Akku nur im Test.

Alles mit [x] ohne „0.14.1“ ist **in 0.15.0**, auf echter Hardware noch nicht
geprüft; der Nutzer sieht es sich auf seinem Rechner an.

- [x] **Uhr in der Leiste (Kompakt):** Datum und Uhrzeit stehen nebeneinander,
  die Uhrzeit mit 17 px. In der Test-VM gesehen, in 0.14.1.

- [x] **Update-Symbol in der Leiste** (in 0.16.0): Zeichen vor dem
  Status, nur wenn es Updates gibt (Void und Flathub); Klick öffnet die Seite.
  Die Shell sieht dafür von selbst nach: kurz nach dem Anmelden, dann alle 6
  Stunden, nach einem Fehler nach 30 Minuten, nur mit Netz. Kein eigener Wecker,
  es hängt an der Uhr der Leiste (`updates/background.rs`). Wer im Terminal
  aktualisiert, bei dem verschwindet es spätestens nach einer Minute. In der
  Test-VM gesehen: Kompakt und Schwebend, erscheint, Klick öffnet, zweiter Klick
  schließt, verschwindet nach `xbps-install -Suy`. Nur im Test: die 6 Stunden und
  30 Minuten, Flathub.
  Dabei behoben: Nach einem Neustart der Shell trugen offene, nicht angeheftete
  Programme das allgemeine Fenstersymbol.
- [ ] **Leiste einen Stand hinterher (nur in der Test-VM gesehen):** Fünf Sekunden
  nach dem Minutenwechsel zeigt die Uhr noch die alte Minute, mit der Shell vor
  dieser Änderung genauso. Auf echter Hardware prüfen: Springt die Uhr pünktlich um?

- [x] **Lautstärkeanzeige** (Nutzer, 24.12.2026; in 0.17.1): Kommt
  unten in der Mitte bei jeder Änderung, auch vom Kopfhörer oder aus einem
  Programm: Symbol, Ausgabe, Regler (ziehbar), Prozent oder „Stumm“
  (`volume_osd.rs`, Maße in `niwoe-tokens/osd.rs`). Sie bleibt weg, wo die
  Lautstärke schon zu sehen ist (Seitenleiste, Seite „Ton“), und schließt kein
  offenes Menü. Eine andere Ausgabe allein löst sie nicht aus. Dabei behoben: Die
  Lautstärketasten schlossen die offene Seitenleiste. In der Test-VM gesehen:
  Tasten, Änderung aus dem Terminal, Stumm, Ziehen, beide Aufbauten. **Nicht
  geprüft:** ein echter Kopfhörer.
- [x] **Startmenü** zeigt den vollen Namen statt des Anmeldenamens (in
  0.17.1; war bei der Seite „Benutzer“ übersehen).
- [x] **Datum und Uhrzeit einstellen** (Nutzer, 24.12.2026; in 0.17.0): Seite
  unter „Persönlich“ (`clock_settings.rs`): Uhrzeit aus dem Netz (Dienst
  chronyd an und aus, dazu ob die Uhr abgeglichen ist), Zeit von Hand, Zeitzone
  über die Suche nach Stadt oder Land, 24 oder 12 Stunden, Datum in der Leiste
  aus, ohne oder mit Wochentag. Zone, Zeit und Dienst ändert
  `/usr/libexec/niwoe-set-clock` über pkexec mit dem Passwort eines
  Administrators, das einige Minuten gilt (`crates/niwoe-clock`). Setzt
  `/etc/rc.conf` die Zone, bietet die Seite sie nicht an. In der Test-VM
  gesehen: alle Änderungen, Abbruch, unmögliche Zeit, Jahreswechsel,
  Hardware-Uhr, Sperre mit 12 Stunden. Grenzen: Der Login zeigt immer 24
  Stunden, andere laufende Programme nehmen eine neue Zone erst nach ihrem
  Neustart.
- [x] **Benutzer mit vollem Namen** (Nutzer, 24.12.2026; in 0.17.0):
  Anmeldung, Sperre und Passwortdialog zeigen den vollen Namen, ohne ihn den
  Anmeldenamen; heißen zwei gleich, steht am Login der Anmeldename dahinter. PAM
  und greetd bekommen weiter nur den Anmeldenamen (`niwoe-sys/account.rs`).
  Seite „Benutzer“: Name, E-Mail und Telefon ändern, dazu Anmeldename, Kontotyp,
  Ordner, Kommandozeile, andere Personen. E-Mail und Telefon liegen in
  `~/.config/niwoe/profile.toml` (0600), nirgends sonst. Den Namen ändert
  `/usr/libexec/niwoe-set-full-name` über pkexec mit dem eigenen Passwort, immer
  nur den des Aufrufers (`crates/niwoe-account`). In der Test-VM gesehen: alles
  ändern, falsche Adresse, Abbruch, Sperre, Login mit zwei gleichen Namen.
  Dabei behoben: Kam man über die Suche auf die Seite, landete Getipptes im
  Suchfeld (auch Datensicherung und Arbeitsbereiche; diese zwei nur im Code).

0.17.1 ist seit dem 24.12.2026 veröffentlicht; der Nutzer testet.

Uhr und Seitenleiste in 0.15.0 vom Nutzer auf echter Hardware für gut befunden.

Reihenfolge (Nutzer, 24.12.2026): Musiksammlung, Update-Symbol, Benutzer, Datum und
Uhrzeit, Lautstärkeanzeige; die Arbeitsflächen sind nicht eingeordnet.
Offen: Testdruck mit CUPS 2.4.21.

## Medienspieler (23.12.2026)

Neues Programm und Paket `niwoe-player`: mpv mit eigener Oberfläche, Vorgabe für
Filme und Musik ([medienspieler.md](medienspieler.md)). **In 0.14.0.** Auf echter
Hardware noch nicht geprüft; der Nutzer sieht ihn sich an, danach: Musiksammlung.

## Bildvorschau (23.12.2026)

Neues Programm und Paket `niwoe-viewer`, Vorgabe für alle Bilder
([bildvorschau.md](bildvorschau.md)). In der Test-VM gesehen: öffnen, blättern,
Ecke ziehen, zoomen, verschieben, ganzer Bildschirm, HEIC, bewegtes GIF, kaputte
Datei, leerer Ordner, Super + Q, beide Aufbauten. Auf echter Hardware noch nicht
geprüft. **In 0.13.0.** Danach: mpv im selben Stil, dann die
Musiksammlung (vom Nutzer freigegeben).

## Sitzungsmenü getrennt (23.12.2026)

Der Nutzer fand: Der Ein/Aus-Knopf der Leiste öffnete dieselbe Karte wie Netz
und Ton. In „Kompakt“ ist der Knopf ganz weg, das Startmenü hat die Sitzung; der
Punkt für den Neustart sitzt dort am Startknopf. In „Schwebend“ zwei Karten (`docs/DESIGN.md`, „Sitzungsmenü“); in der Test-VM
gesehen (dunkel, kompakt): öffnen, wechseln, Super + S, schließen. **In 0.12.2.**

## Verlorene Kopien (23.12.2026)

Der Nutzer musste oft zweimal kopieren. In der VM nachgestellt: aus kitty ging
jede zweite Kopie verloren (6 von 12), weil die Shell beim Leeren sofort den
alten Eintrag wieder anbot. Jetzt wartet sie 500 ms (`EMPTY_FOR` in
`wayland/clipboard.rs`): 39 von 39 richtig. In Chromium dasselbe: vorher 5 von
10, jetzt 10 von 10. Betrifft 0.7.0 bis 0.12.0,
**behoben in 0.12.1**.

## Feinschliff (23.12.2026)

Vom Nutzer gewünscht, selbstständig umgesetzt, **in 0.12.0**
(Regeln in `docs/DESIGN.md`, „Knöpfe“ und „Maße“): kleinere Schrift, feinere
Schalter, ein gemeinsames Aussehen für alle Knöpfe, echte Kreisbögen. Im
Dateidialog sind die Reihe der Tasten und die erklärenden Sätze weg; unter der
Liste steht nur noch etwas, wenn es etwas zu sagen gibt. Kompakt: 4 px
zwischen den Fenstern, von Anfang an zwei Arbeitsbereiche, Ziffern kräftiger
und in der Mitte. Programme anderer Hersteller: seit 0.27.0 Inter 10 pt. In der Test-VM gesehen (dunkel, kompakt), auf echter Hardware
noch nicht.

## Zwischenablage in den eigenen Eingabefeldern (23.12.2026)

Der Nutzer fand: Im Dateidialog ging weder Strg+C noch Strg+V. **Behoben in
0.11.2:** Dateidialog mit Kopieren, Ausschneiden, Einfügen
(`niwoe-portal/src/ui/clip.rs`); außerhalb eines Felds kopiert Strg+C die
gewählten Dateien (das Programm bleibt dann, bis anderes kopiert wird), ein
eingefügter Pfad öffnet das Pfadfeld, das jetzt auch
Einfügemarke und Auswahl hat. Shell: Strg+V in Hub, Einstellungen, Store,
WLAN-Passwort, Sicherungsschlüssel; der Text läuft wie getippt durch
`route_key`. Strg+Buchstabe tippt nichts mehr. Offen: Rechtsklickmenü in
Feldern. In der VM
gesehen: Suche der Einstellungen, Pfadfeld, Ordner kopieren (nach zwei Minuten
noch da).

## Datensicherung (23.12.2026)

**Veröffentlicht in 0.11.0:** Seite „Datensicherung“ mit restic, je
Konto, verschlüsselt, Aufbewahrung einstellbar (`docs/datensicherung.md`).
In der VM gesehen: USB-Platte einrichten, sichern, durchsuchen, alles
zurückholen, Platte abziehen (Meldung) und wieder anstecken (läuft binnen
einer Minute weiter), SMB-Freigabe als Ziel, fremde restic-Sicherung
übernehmen, Ordner ausnehmen (der persönliche Ordner selbst wird abgelehnt,
bisher ohne Meldung), Freigabe nach dem Neustart von selbst geöffnet. Noch nicht: Drucken des Schlüssels auf Papier, echte
Hardware, große Datenmengen. Neue Abhängigkeiten von `niwoe-desktop`: restic, fuse.

**Dabei gefunden, Fehler bis 0.10.4:** Der Schlüsselbund ging nach zwei
Minuten wieder zu. Die Anmeldung öffnet ihn (PAM), sein Dienst beendet sich
aber, wenn ihn die Sitzung nicht abholt. `niwoe-session` tut das jetzt
(`packaging/test-session.sh` prüft es). Vorher kam beim ersten Programm, das
später ein gespeichertes Passwort brauchte, die Frage nach dem Passwort.

**Auf dem Rechner des Nutzers aufgefallen, behoben in 0.11.1 (veröffentlicht am 23.12.2026):** Der eigene Dateidialog zeigte keine Netzwerkfreigaben (jetzt
Gruppe „Netz“, `files/shares.rs`, Handys unter „Geräte“), und „Es gibt schon
eine Sicherung“ fand in einer Freigabe nichts, was tiefer als eine Ebene lag.
Die Suche fand die Sicherung auf dem NAS des Nutzers in 0,3 s. In der VM
gesehen: Freigabe im Dialog, Sicherung zwei Ebenen tief übernommen, alter
Stand blieb, neuer kam dazu.

## Ruhigerer heller Modus, Leiste als Glas (23.12.2026)

Der Nutzer fand den hellen Modus „extrem grell“, den blauen Arbeitsbereich
deplatziert und die Leiste zu deckend. **Gebaut in 0.10.3:** hellgraue Palette, helles Hintergrundbild bis 91 %
Helligkeit, Leiste „Kompakt“ mit dünnerem Glas, Auswahl dort neutral, Store
im Startmenü neutral. Dazu eine Rückfrage beim Löschen eines Arbeitsbereichs.
In der VM hell und dunkel gesehen. Der Installer (niwoe-os) hat noch die alten
hellen Farben.

Tests nehmen die Designs jetzt immer aus dem Projekt (`.cargo/config.toml`,
`NIWOE_THEME_DIR`). Vorher las `cargo test` auf einem Rechner mit
installiertem NIWOE dessen Designs: Zwei Tests mit dem alten Blau liefen hier
durch und fielen erst in der CI auf.

## Sicherheitsprüfung (23.12.2026)

Drei Prüfläufe über alles Neue seit `322b24c` (nur lesend) und ein Abgleich
der Void-Pakete mit Debians Lückenliste. Kein Weg zu root und keine Umgehung
der Sperre in unserem Code gefunden.

Behoben in 0.10.4 (Sperre mit 150 % auf 2048×1152 in der VM: vorher rot und ausgesperrt,
jetzt in Ordnung; Verlauf leeren und Flathub-Seite dort gesehen):
- Sperre: Bei 125/150 % Text konnte die Fläche einen Pixel zu groß werden
  (z. B. 3440 breit); niri beendet die Sperre dann, und niemand kann mehr
  entsperren. Sie hat jetzt genau die verlangte Größe.
- Flathub-Seite: verschwieg Zugriff auf versteckte Ordner, SSH-Schlüssel,
  gespeicherte Passwörter; Unbekanntes steht jetzt roh da.
- Verlauf leeren, vergessen, ausschalten nimmt auch die Zwischenablage zurück,
  wenn die Shell sie anbietet.
- Protokollordner 0700. Eigenes CUPS baut nur gegen die geprüfte Revision.
- CI: nur Leserechte, Aktionen und Abbild per Prüfsumme.
- Neu: `tools/cve/` und `.github/workflows/security.yml` (täglich), `SECURITY.md`.

In 0.11.0: Snapshots ohne GRUB-Sperre stehen nicht mehr
im Bootmenü. In niwoe-os: Firewall (nftables, nur Angefragtes kommt herein),
Benutzer nicht mehr in `input`, avahi meldet kein SSH, kein Passwort-Hash im
Protokoll, Festplatten-Passwort ab 8 Zeichen, die ISO nennt den Stand aus dem
Paket. Alles in einer verschlüsselten Installation in der VM gesehen; ohne
`input` auf echter Hardware (Touchpad) noch nicht.

Offen: Void hat keine Korrektur für gdk-pixbuf (CVE-2026-5201, JPEG); `flatpak update` nimmt neue Rechte still an; Releases
baut man mit leerem `target/xbps/cache/{cargo,target}` (0.10.4 von Hand so
gebaut, noch nicht im Skript).

## Einstellungen neu geordnet (23.12.2026)

Wunsch des Nutzers: einheitliche Bedienelemente, passende Themen. Entwurf:
https://claude.ai/artifact/XPurhVYDmQDmYL8nd1Ykoe; Zusatz des Nutzers: das Bild der
Monitore bleibt unter „Anzeige“. Regeln: `DESIGN.md`. **Gebaut in
0.10.2:** alle 18 Seiten aus Zeilen (`niwoe-ui`: `form*.rs`;
`settings_view/form_page.rs`), Seite „Leiste“ in „Schreibtisch“ aufgegangen,
Vorschau der Leiste und alles Blättern entfernt.

**In der VM gesehen** (zwei Bildschirme, 150 %, dunkel): Monitore ziehen und
Rücknahme nach 15 s, Lautstärke ziehen, Bausteine der Leiste ziehen, schalten
und per Tastatur ordnen, Liste und Mausrad bei „Standard-Apps“,
Arbeitsbereich öffnen und löschen. **Nur als Testbild gesehen:** Englisch,
Snapshots, Drucker, Bluetooth. **Vom Nutzer auf echter Hardware bestätigt
(0.10.2):** Drucken, Monitore verschieben, Bereitschaft und HDMI-Ton.

## Absturz beim Verschieben der Bildschirme (23.12.2026)

Der Nutzer zog unter „Anzeige“ einen Bildschirm im Bild, die Shell stürzte ab.
Ursache: Jede Mausmeldung zeichnete die ganze Fläche in einen neuen Puffer; mit
1000 Meldungen je Sekunde wuchs die Shell in der VM auf 1,6 GB, danach hing die
VM. Dasselbe, langsamer, beim schnellen Überfahren von Hub und Einstellungen.
**Behoben in 0.10.2:** `wayland/frame_pace.rs`, was der Maus
folgt, wird höchstens einmal je Bild gezeichnet. In der VM mit 1000 Hz: beim
Ziehen gleichbleibend 72 MB bei 100 %, feste Obergrenze bei 150 %. Ein
Absturzbericht vom Rechner des Nutzers fehlt (das Protokoll beginnt bei jeder
Anmeldung neu); auf echter Hardware noch nicht geprüft.

## Drucken: Fehler in CUPS 2.4.20 (23.12.2026)

**Erledigt in 0.14.0 (24.12.2026):** Void hat CUPS 2.4.21 mit beiden Korrekturen
und vielen Sicherheitskorrekturen. Das eigene Paket und `packaging/cups/` sind
weg, `niwoe-desktop` verlangt `cups>=2.4.21`. Im Container geprüft: die Adresse
bleibt erhalten. Der Rest dieses Abschnitts ist Geschichte.

Netzwerkdrucker ohne feste Warteschlange drucken nicht („Testseite konnte nicht
gedruckt werden“, im Protokoll `lp: Datei oder Verzeichnis nicht gefunden`).
Ursache ist CUPS 2.4.20 aus Void: `CUPS-Create-Local-Printer` verliert die
Adresse (`Bad device URI "://"`), OpenPrinting/cups Nr. 1751, dort behoben mit
67dcee9f6 und e11ff1a9e (Zweig 2.4.x). Im Container mit demselben Paket
nachgestellt. Eine feste Warteschlange (`lpadmin … -m everywhere`) lässt sich
anlegen; gedruckt wurde damit noch nicht. 2.4.21 hat andere gemeldete
Druckfehler. **Behoben ab 0.10.1 (veröffentlicht am 23.12.2026):** eigenes
Paket `cups-2.4.20.<NIWOE-Version>` (`packaging/cups/`): Voids Paket, nur
`cupsd` mit den zwei Korrekturen neu gebaut. `niwoe-desktop` verlangt
`cups>=2.4.20.0.1`; ab 2.4.21 übernimmt Voids Paket von selbst. Mit dem Drucker
des Nutzers geprüft: Warteschlange wird angelegt (im Container, ohne Druck).
**Ab 0.11.1:** `niwoe-desktop` verlangt jetzt
`cups>=2.4.20.<eigene Version>`. Mit der festen Zahl blieb das erste eigene
CUPS für immer liegen, weil xbps die erste Quelle nimmt, die ein Paket führt
(Void). Auf dem Rechner des Nutzers aufgefallen, mit echtem xbps nachgestellt;
`verify.sh` prüft es.
Den Grund zeigt die Druckerseite seit 0.27.0.

## Aufbau „Kompakt“, Schritt 1 (23.12.2026, Version 0.9.0)

Entwurf: https://claude.ai/artifact/G9jaAbbD2yLdzBpo1Aeyug. Wunsch des
Nutzers dazu: Leiste flach, nur Symbole, Programme anheften. Regeln:
`DESIGN.md`, Abschnitt „Aufbau ‚Kompakt‘“. Standard bleibt „Schwebend“.

**Veröffentlicht als 0.9.0.** Gebaut: Leiste mit Programmen, Rechtsklickmenü, Fenster ohne Lücken,
Seite „Aufbau“ mit Umschalten im laufenden Betrieb.

**In der VM gesehen** (1920×1080, hell und dunkel): Umschalten in beide
Richtungen, Neustart, zwei bis drei Fenster, neues Fenster per Mittelklick,
Lösen, Anheften, alle schließen, zweiter Arbeitsbereich, Kalender,
Statusmenü, Benachrichtigungen, Hub, Suche, Einstellungen, hoher Kontrast,
150 % Text.

**Nicht geprüft:** echte Hardware, mehrere Monitore, gebrochene Skalierung,
Menüs von Tray-Programmen, Flathub-Programme in der Leiste.

**Schritt 2 (0.10.0):** Programmname beim Zeigen, Sortieren der
angehefteten durch Ziehen.

**Schritt 3, Startmenü (0.10.0):** ersetzt im Aufbau „Kompakt“
den Hub in Ruhe; suchen, „Alle Fenster“ und Einstellungen bleiben der Hub.
Code: `start_menu.rs` (Inhalt, Tastaturwege), `start_view.rs` (Bild und
Treffer), `wayland/start_menu.rs`. Der Leser von `recently-used.xbel` liegt
jetzt in `niwoe-mime`. In der VM gesehen: dunkel, hell mit 150 %, Tastatur,
Suche, Rechtsklick mit Anheften, Nachfrage bei „Neu starten“, Mausrad, eine
Datei öffnen, hoher Kontrast mit 150 %. Nicht geprüft: kleiner Bildschirm,
echte Hardware.

**Schritt 4, Minimieren und freie Fenster (0.10.0):** niri 26.04
kann nicht minimieren. Die Shell legt Fenster auf einen eigenen Arbeitsbereich
`niwoe-minimized`, den sie nirgends zeigt und nicht mitzählt; mit dem letzten
Fenster verschwindet er (`wayland/minimize.rs`). „Frei“ ist
`layout = "compact-free"` (`wayland/free_windows.rs`). niri zeichnet ein
maximiertes Fenster unter die freien; deshalb bleibt es hier frei und bekommt
die Größe, auch über den Knopf in der Titelleiste. In der VM gesehen:
ablegen und zurückholen per Klick und Befehl, Menü, Maximieren auf beiden
Wegen (100 % und 150 %), Vollbild und zurück, Dialog, versetztes Öffnen, Wechsel
zurück auf „Schwebend“ mit abgelegtem Fenster.

Grenzen: Der Minimieren-Knopf in der Titelleiste mancher Programme tut nichts,
niri meldet ihn nicht weiter. Die Übersicht von niri zeigt den verborgenen
Arbeitsbereich. Wer mit der Tastatur auf ihn wechselt, holt ein Fenster zurück.
Nebeneinander kommt ein Fenster rechts neben dem aktiven zurück, nicht an der
alten Stelle. Nach einem Neustart der Shell ist die Herkunft vergessen, es
kommt dann auf den sichtbaren Arbeitsbereich. Titelleisten erscheinen erst
nach einem Neustart des Programms; kitty zeigt keine.

Super + M ebenfalls gesehen. **Nicht geprüft:** mehrere Monitore, echte Hardware.

**Mauszeiger (0.10.0):** Der Breeze-Zeiger fehlte auf jeder
Neuinstallation, zu sehen war Adwaita. Neues Paket `niwoe-cursors`, Teil von
`niwoe-desktop` und damit der nächsten ISO. Lizenz geklärt: GPL-2.0-or-later,
der Lizenztext liegt in KDEs Quelle direkt bei den Zeigern. In der VM aus dem
Paket gesehen; Login und fertige ISO noch nicht.

Nebenbei behoben: Angeheftete Programme verloren beim Speichern ihre
Argumente (Flathub-Programme starteten nach einem Neustart nicht), und wer
alles löste, bekam die Vorgaben zurück.

## Barrierefreiheit (23.12.2026, Version 0.8.0)

Punkt 7 des Fahrplans. Regeln: `DESIGN.md`, Abschnitt „Barrierefreiheit“.

**In der VM gesehen** (1920×1080, hell und dunkel): Seite, 150 % und hoher
Kontrast in Leiste, Hub, Einstellungen, Statusmenü, Kalender,
Benachrichtigung, Lautstärke, Verlauf, Sperre, Passwortdialog und
Dateidialog (aus Firefox), Klicks treffen; Neustart behält beides;
Ausschalten stellt alles zurück. Lupe über Taste und Knopf mit +, Pfeil,
Esc und Klick. Thunar, Firefox und kitty folgen.

**Nicht geprüft:** echte Hardware, mehrere Monitore und gebrochene
Skalierung mit größerem Text, WLAN-Kennwort, Tray- und Desktop-Menü,
Mausrad der Lupe, Qt- und libadwaita-Programme, „Öffnen mit“.

**Grenzen:** Der Login zeigt weder Größe noch Kontrast, denn er kennt vor
der Anmeldung keinen Nutzer. Das Bildschirmfoto-Werkzeug bekommt den
Kontrast, nicht die Größe. Browser erfahren über das Portal nichts vom
Kontrast. Offene GTK-Fenster behalten ihre Farben bis zum nächsten Start.
Kein Vorleser, keine Lupe mit laufendem Bild.

Nebenbei behoben: Die Lautstärkeanzeige blieb über dem offenen Hub bis zur
nächsten Minute stehen (Timer gestellt, bevor sie als offen galt).

## Umzug des Nutzers auf NIWOE (22.12.2026)

Der Nutzer wechselt zum Arbeiten auf die USB-SSD (dort 0.5.1 mit NVIDIA-
Treiber); Fedora bleibt ein bis zwei Wochen als Rückweg. Skript und Anleitung:
niwoe-os `umzug/`. Filme liegen auf dem NAS (`Backups/niwoe-filme`), sie sind
nicht in der restic-Sicherung.

- **Nächster Schritt auf NIWOE:** `umzug.sh pruefen`, dann Fehler aus dem
  Alltag sammeln. Danach tägliche Sicherung ohne systemd, Mehrsprachigkeit.
- `niwoe-repo` 0.5.6 ließ sich in einem Void-Container aus der öffentlichen
  Quelle installieren (Schlüsselfrage mit passendem Fingerabdruck).

## Alltag auf echter Hardware (22.12.2026, 0.5.6 auf der SSD des Nutzers)

Vorgabe des Nutzers: Zwischenablage, Drucker, Monitore „und alles drum und
dran“ müssen von selbst gehen. Per Kommandozeile geprüft, sofern nichts
anderes dasteht.

| Bereich | Befund | Offen |
|---|---|---|
| Zwischenablage | niri und kitty bieten Text an; `wl-clipboard` fehlte, Terminalprogramme (Claude Code) brauchen es. Jetzt Abhängigkeit von `niwoe-desktop`, kommt also auch per Update | Verlauf seit 0.7.0 (Super+Strg+V) |
| Drucker | CUPS und avahi laufen, Brother DCP-L3550CDW im Netz gefunden (`lpstat -e`), kein Testdruck | Neue Seite „Drucker“ (unten) in der Sitzung ansehen, Testdruck |
| Scanner | `scanimage -L` findet ihn (eSCL) | Es gab kein Scanprogramm; `simple-scan` in der ISO ergänzt, nicht ausprobiert |
| Monitore | zwei 4K, je 60 Hz, 1,5-fach | Anordnen von Hand und nach Neustart prüfen |
| Ton | Standard ist der digitale Ausgang (IEC958), nicht der Monitor (HDMI) | Hört der Nutzer etwas? Vorauswahl prüfen |
| NVIDIA, Netz, Bluetooth | Treiber 620.85.02 läuft, verbunden, an | Kopplung nicht geprüft |
| Bereitschaft | `deep` ist gewählt, NVIDIA-Skript für elogind liegt | Aufwachen nicht geprüft |
| Sicherung | runit-Dienst in den dotfiles des Nutzers (`system/void`), erste Sicherung von Hand gelaufen, Rückprobe gleich | Nutzer muss den Dienst mit sudo einrichten; Lösung für alle mit Seite in den Einstellungen |

**Seite „Drucker“ (0.5.7):** zeigt auch Drucker im Netz
(`lpstat -l -e`), dazu Standard per Klick, „Testseite drucken“, „Neu suchen“.
Ohne Root und ohne neue Abhängigkeit, denn CUPS druckt auf Netzdrucker ohne
Einrichtung. Den Standard schreibt die Shell selbst nach `~/.cups/lpoptions`:
`lpoptions -d` meldet Erfolg, speichert für Netzdrucker aber nichts (CUPS
2.4.20). Die Abfrage lief gegen das echte CUPS, die Seite ist nur als Bild aus
dem Test gesehen, gedruckt wurde nichts. **Fehlt:** Drucker ohne IPP Everywhere
(alte USB-Geräte, Adresse von Hand); dafür braucht es polkit, etwa
`cups-pk-helper`. Für USB prüfen: `ipp-usb`.

**Veröffentlicht:** 0.5.7 am 22.12.2026 (Druckerseite, `wl-clipboard`).
0.5.8 am 22.12.2026 (Deutsch und Englisch, Seite „Leiste“ auf skalierten
Bildschirmen, Ersatz-Login). 0.5.9 am 23.12.2026 (kein root ohne Passwort
beim Start), 0.6.0 am 23.12.2026 (Flathub im Store),
0.7.0 am 23.12.2026 (Verlauf der Zwischenablage), 0.8.0 am 23.12.2026
(Barrierefreiheit). Die letzte ISO (23.12.2026)
enthält 0.7.0 und ist in der VM ganz installiert und gestartet.

**Reihenfolge, vom Nutzer bestätigt (22.12.2026):** Sicherung, sicherer Start,
Mehrsprachigkeit (Deutsch und Englisch), Flatpak im Store, Verlauf der
Zwischenablage (ohne Passwörter), Barrierefreiheit.

- **Sicherer Start, Login (0.5.8):** Ist `greeter.kdl`
  ungültig oder startet der Login dreimal in einer Minute, kommt tuigreet
  statt einer Endlosschleife. Mit Ersatzprogrammen geprüft
  (`packaging/test-greeter-session.sh`); mit ungültiger Datei auch in der VM mit
  greetd gesehen. Der Dienst legt `/var/cache/niwoe-greeter` an, wenn es fehlt
  (im Live-System der Fall).
- **Kein root ohne Passwort beim Start (0.5.9):**
  Stufe 1 zeigt nach einem Fehler ein Menü statt einer root-Shell, das
  Initramfs eine Meldung, GRUB lässt Einträge nicht mehr ändern
  (`docs/login-und-boot.md`). In der VM (ext4) gesehen: die Lücke mit 0.5.8,
  das Update auf 0.5.9 (erneuert Initramfs und Menü selbst), fehlende Platte
  in der fstab, falsche Root-UUID, `e` und `c` in GRUB auch im Untermenü,
  Einträge wie von `niwoe-rollback` und os-prober starten frei. Nicht
  geprüft: echter Snapshot-Eintrag (Btrfs), falsches LUKS-Passwort, echte
  Hardware.
- **Verlauf der Zwischenablage (0.7.0):** Super+Strg+V, nur im
  Arbeitsspeicher, ohne gekennzeichnete Passwörter (`docs/zwischenablage.md`).
  In der VM gesehen: Text, Bild, Datei, Suche, Einfügen in ein Qt-Programm,
  Vergessen, Aus und An, Rest nach Programmende, KeePassXC (Passwort nie im
  Verlauf, nach dem Leeren weg), neue Tastendatei für bestehende Nutzer. Nicht
  geprüft: echte Hardware, Dateien in einem Dateimanager einfügen,
  XWayland-Programme.
- **Flathub im Store (0.6.0):** ergänzt, was Void
  nicht hat; erst nach Einschalten im Store, gekennzeichnet, mit Rechten vor
  dem Installieren, je Benutzer (`docs/flatpak.md`). In der VM gesehen:
  einschalten, suchen, installieren, abbrechen, öffnen, zusammen mit Void
  aktualisieren, entfernen (samt Grundlage), stattdessen aus Void
  installieren, ohne Netz, ausschalten. Suche über 3493 Programme unter 1 ms.
  Nicht geprüft: echte Hardware, NVIDIA-Treiber für Flatpak, Portale
  (Dateiauswahl, Bildschirmfreigabe) aus einem Flatpak. Flathubs Schlüssel
  in unserem Paket läuft am 14.06.2027 ab.

- **Seite „Leiste“ abgeschnitten (vom Nutzer gemeldet, behoben
  in 0.5.8):** Auf skalierten Bildschirmen (125 % und mehr) lagen
  „Früher“, „Später“, „Abbrechen“ und „Speichern“ außerhalb des Fensters.
  Bei 150 % in der VM gesehen.
- **Mehrsprachigkeit (0.5.8):** Deutsch und Englisch in allen
  Programmen. Crate `niwoe-i18n`, nur Standardbibliothek: Englisch steht im Code
  (`t!("…")`), Deutsch in `crates/niwoe-i18n/de.tsv`, der Store-Katalog auf
  Englisch in `katalog.en.tsv`; Tests finden fehlende und überflüssige Zeilen.
  Sprache: `[general] language` in config.toml, sonst Locale, sonst
  `/etc/locale.conf`. Wahl unter Einstellungen → Design, wirkt sofort; der Login
  nimmt immer die Systemsprache. Deutsche Titel aus der niri-Konfiguration werden
  zum Anzeigen übersetzt. In der VM umgeschaltet und auf Englisch gesehen:
  Hub, Store, Statusmenü, Sperre, Design, Tastenkürzel; die übrigen
  Einstellungsseiten nur als Testbilder.
  **Noch deutsch:** Protokoll von `niwoe-pkgd`, Bilder beim Hochfahren, GRUB,
  Ordner- und Dateinamen der Aufnahmen, niris eigene Kürzelübersicht, Installer.

## Farben inaktiver Fenster, Symbole im Store (22.12.2026, Version 0.5.6)

Beim Aufnehmen der Videos in 4K gefunden und behoben, in einer Wegwerf-VM
gesehen (außer wo genannt), nicht auf echter Hardware:

- **Inaktive GTK-3-Fenster** (Thunar) wurden neutralgrau, jetzt behalten sie
  unsere Farben. GTK 4 ohne libadwaita ebenso, das ist nur gebaut.
- **niris Übersicht** hat unseren dunklen Grund statt Grau.
- **Fenster, die Aufmerksamkeit wollen,** bekommen unsere Warnfarbe statt
  niris Dunkelrot (Konfiguration gesehen, Rahmen selbst nicht).
- **HandBrake und Loupe im Store:** SVG mit eingebettetem Bild wird beim
  Bauen des Katalogs als PNG gezeichnet.
- **Veröffentlicht** am 22.12.2026 in der öffentlichen Paketquelle; die letzte ISO enthält 0.5.5.
- **Vorstellungsfilm** mit Konzept und Musik: niwoe-os `VIDEOS.md`. Bild vom
  Nutzer für gut befunden, Musik düster nach seiner Wahl „Tiefer Grund“ (Filmfassung gefällt).
  Dazu ein schnell geschnittener Promofilm (deutsch und englisch), gefällt;
  YouTube-Texte und Vorschaubilder liegen in niwoe-os bereit.
- **Projektseite** aktualisiert: Store, Dateidialog, Wiederherstellung, Fahrplan.

## Snapshots in Oberfläche und Startmenü (22.12.2026, Version 0.5.5)

Entscheidung des Nutzers: Rückkehr auch über die Oberfläche und das Startmenü.

- **Neu:** Einstellungen → System → Wiederherstellung; „Einen Snapshot
  wiederherstellen“ im Startmenü; beiseitegelegte Systeme verschwinden nach 14
  Tagen. Aufbau und Prüfungen: `docs/update-dienst.md`.
- **Dabei gefunden und behoben:** Unverschlüsselt kam das Startmenü nach einem
  gescheiterten Start nie von selbst (GRUB kann nicht auf Btrfs schreiben).
  Das Kennzeichen liegt jetzt auf der EFI-Partition. Ohne UEFI bleibt es bei
  Esc.
- In zwei Wegwerf-VMs geprüft, auch mit zerstörtem System. **Nicht auf echter
  Hardware.**
- **Veröffentlicht** als 0.5.5 (öffentliche Quelle abgefragt). Neue ISO vom
  22.12.2026 (`45465cf6…`) in der VM installiert und geprüft.
- **Videos, entschieden:** keine Sprache, deutscher Text im Bild, englische
  Untertitel bei YouTube, eigenes Aufnahmewerkzeug (niwoe-os `VIDEOS.md`).
- **Nächster Schritt:** Update auf der SSD des Nutzers, Probeaufnahme.

## Zurück zu einem Snapshot, Videos mit 60 Bildern (22.12.2026, Version 0.5.4)

- **Fund der Probe:** Snapshots gab es, aber keinen Weg zurück. Von Hand
  ging es unverschlüsselt; verschlüsselt blieb der Start in der Notfall-Shell
  stehen (neuer Kernel in `/boot`, Module fehlen im Snapshot).
- **Neu:** `niwoe-rollback`, auch vom Live-System. In zwei Wegwerf-VMs auf
  vier Wegen geprüft (`docs/update-dienst.md`, „Zurück zu einem Snapshot“).
  Nicht auf echter Hardware.
- **Bildschirmvideo:** mit NVIDIA-Treiber 60 Bilder/s über die Karte, sonst 30
  über den Prozessor. In der VM gesehen ist nur der Rückfall auf den
  Prozessor; **der NVIDIA-Weg ist ungeprüft**.
- **ISO** vom 22.12.2026 mit 0.5.4: in der VM installiert und gestartet.
- **Nächster Schritt:** Probeaufnahme auf der SSD des Nutzers, dann Videos
  (Konzept in niwoe-os `VIDEOS.md`).

## Öffentliche Paketquelle (22.12.2026, Version 0.5.3)

Entscheidung des Nutzers: Die Updates liegen öffentlich auf GitHub, nicht auf
seinem Server. Aufbau und Ablauf: `docs/pakete.md` („Wo das Repo liegt“).

- **Veröffentlicht:** 0.5.3, acht Pakete, signiert, Release `current`. Neu:
  Paket `niwoe-repo` (Adresse und Schlüssel, Teil von `niwoe-desktop`),
  Lizenztexte der eingebauten Teile, `packaging/publish.sh`.
- **In einer Wegwerf-VM gesehen** (ISO vom 22.12. mit 0.5.1, Live-System):
  Quelle eingetragen, sieben Updates im Store angezeigt, mit Passwort
  eingespielt, alle auf 0.5.3. Ohne Snapshot, weil das Live-System kein
  Btrfs hat. Nicht auf echter Hardware.
- **Einmalig nötig** auf Systemen von dieser ISO (kennt die Quelle nicht):
  `sudo xbps-install -S -R https://github.com/quompacc/niwoe-shell/releases/download/current niwoe-repo`
- Name und Adresse des Betreuers stehen in
  jedem Paket (wie schon in der Git-Historie); der Nutzer kann eine andere
  wählen.

## Installiert auf echter Hardware, Monitore anordnen (22.12.2026)

**Auf echter Hardware:** Der Nutzer hat NIWOE mit der ISO vom 22.12. auf
seiner USB-SSD installiert (i9-14900, RTX 4070 SUPER, zwei 4K-Monitore) und
ist mit Ablauf und Aussehen sehr zufrieden. Er kann sich NIWOE als tägliches
System vorstellen. Einzelheiten zu NVIDIA, Ton, Netz und Bluetooth hat er
nicht genannt; nicht als geprüft führen.

**Version 0.5.2:** Monitore anordnen (Einstellungen → Anzeige, Regeln in
`DESIGN.md`), vom Nutzer vermisst. In einer Wegwerf-VM mit zwei
4K-Ausgängen gesehen: Ziehen, Knöpfe, Rücknahme nach 15 s, Behalten,
Skalierung mit Nachbar, Absturz während der Probe, neue Sitzung. Nicht auf
echter Hardware.

- **Bekannt:** Der Login kennt die Anordnung nicht (eigenes niri), dort
  stehen die Monitore in niris Reihenfolge.

## Scharfe Darstellung und mehrere Monitore (22.12.2026, Zweig `hidpi`)

Entscheidung des Nutzers: Leiste und Hintergrundbild auf allen Monitoren,
Benachrichtigungen, Einblendungen und Dialoge nur auf dem aktiven; Menüs und
Hub auf dem Monitor der geklickten Leiste, per Tastatur auf dem
fokussierten. Regeln in `docs/DESIGN.md` („Skalierung und mehrere
Monitore“). Keine neuen Abhängigkeiten.

- **Gebaut:** Shell, Dateidialog, Sperre, Login und Passwortdialog zeichnen
  im Maßstab ihres Monitors. Eine Fläche je Monitor für Leiste und
  Hintergrund, An- und Abstecken im laufenden Betrieb, verschiedene
  Maßstäbe nebeneinander, Arbeitsbereiche je Monitor.
- **In einer Wegwerf-VM gesehen** (niri, zwei Ausgänge 3840×2160): siehe
  `docs/messwerte.md`.
- **Nur gebaut, nicht gesehen:** ganzzahliger Maßstab ohne die beiden
  Protokolle (niri kann sie).
- **Offen:** echte Hardware (zwei 4K-Monitore, NVIDIA); Login über greetd
  (gesehen ist nur `niwoe-greeter --preview`).
- **Bekannt, bleibt vorerst:** Bilder von Tray-Programmen bleiben in der
  Größe, in der sie zuerst geladen wurden, bis das Programm sie neu
  meldet. Plymouth kennt nur 1× und 2×. Der Hub nennt Fenster zweier
  Monitore beide „Bereich 1“.

## Eigener Dateidialog: Phase abgeschlossen bis auf Abnahme des Nutzers (21.12.2026)

Schritt 10 (Abnahme nach `PLAN.md`) in der VM gemacht; dazu Weg (a) aus
den offenen Punkten unten, Entscheidung des Nutzers. Gebaut und in der VM
gesehen, nicht auf echter Hardware. Offen ist nur die Abnahme durch den
Nutzer.

- **Sitzung heißt `NIWOE:niri`** (`crates/niwoe-shell/src/session_env.rs`):
  `XDG_CURRENT_DESKTOP=NIWOE:niri` und `GTK_USE_PORTAL=1` gehen wie die
  übrigen Variablen nach `generated/environment.kdl` (niri gibt sie allem,
  was es startet), an `dbus-update-activation-environment` (Portal-
  Frontend und andere Bus-Dienste) und an Programme, die die Shell selbst
  startet (`launcher.rs`, bisher `NIWOE`). Die niri-config-Vorlage bindet
  `generated/environment.kdl` schon ein; `niwoe-session` setzt keine
  Umgebung. Folgen, in der VM geprüft:
  - xdg-desktop-portal sucht `niwoe-portals.conf`, findet keine und nimmt
    `niri-portals.conf` (Dateidialog und „Öffnen mit“ kamen vom eigenen
    Backend). Keine zweite Datei nötig.
  - gio liest `niwoe-mimeapps.list` vor niris Listen: ohne eigene
    `mimeapps.list` öffnet PDF unter `NIWOE:niri` Papers und PNG Loupe,
    unter `niri` Firefox.
  - Qt (qt6ct, `standard_dialogs=xdgdesktopportal`), GTK und die Shell
    unverändert; die Shell prüft nirgends auf `niri` in der Variable
    (Autostart liest die Liste, niwoe-mime nimmt `niwoe` dazu).
  - **Nur so geprüft:** Die Sitzung wurde nicht neu gestartet. Shell und
    Portal-Frontend wurden neu gestartet, niri übernahm die neue
    `environment.kdl` beim Neuladen der Konfiguration; neu gestartete
    Programme hatten `XDG_CURRENT_DESKTOP=NIWOE:niri` und
    `GTK_USE_PORTAL=1`. Ein frischer Login ist noch nicht gesehen.
- **Abnahme** (Bilder in `/tmp/claude-1000/s/463468236157/scratchpad/portal/vm10/`):
  Papers (GTK 4) Öffnen und Speichern (Kopie geschrieben), Loupe (GTK 4)
  Bild geöffnet, GTK 3 (`gtk3-demo-application`, Portal nur über
  `GTK_USE_PORTAL` aus der Sitzung) Öffnen, FeatherPad (Qt) Öffnen und
  Speichern, Firefox Öffnen, Speichern und Ordner wählen
  (Download-Ordner), Chromium Öffnen und Speichern (aus dem Void-Repo
  installiert, danach entfernt). „Öffnen mit“ für PDF, XCF, ZIP.
  Dunkel und hell, 1920×1080 und 1366×768 (vorübergehend über `niri msg
  output`, danach wieder 1920×1080).
- **Behoben:** Store-Vorschläge zeigen die Symbole des Katalogs statt
  Buchstaben; „Trotzdem öffnen mit“ zeigt vor „Alle Programme“ nur die
  Texteditoren (bei ZIP stand vorher Audacity oben); „Immer für
  PDF-Dateien verwenden“ und „Programme für PDF-Dateien“ (Mehrzahl aus der
  Endung); Texte des Dialogs entstehen beim Laden, nicht beim Zeichnen;
  beide Dialoge halten 16 px Abstand zu niris Grenzen (vorher lief der
  Rand bei 1366×768 unten aus dem Bild).
- **Offen:** Nach „Im Store weitersuchen“ bekommt der noch offene Dialog
  die Tastatur nicht von selbst zurück (der Store im Hub hat sie; nicht
  klein, bleibt). Firefox und Chromium schicken eigene Titel („- Settings —
  Mozilla Firefox“, „Alle Dateien“), die der Dialog so zeigt.

## Eigener Dateidialog: Schritte 8 und 9 gebaut (21.12.2026)

Nach `PLAN.md`, Abschnitt 4 (Standardprogramme), Schritte 8 („Öffnen mit“,
Tafel 07) und 9 (Seite „Standard-Apps“, Tafel 08), vom Nutzer zusammen
freigegeben. Keine neuen externen Abhängigkeiten. In der VM gesehen
(dunkel und hell), nicht auf echter Hardware.

- **„Öffnen mit“ (AppChooser)** im Portal: „Empfohlen“ (Standard zuerst,
  Programme, die den Typ nennen), „Weitere Programme“ (Familie des Typs,
  die von der App gesendeten), „Alle Programme zeigen“, Karte „Im Store
  suchen“ mit Beispielen aus dem Katalog. Schalter „Immer für <Typ>
  verwenden“ gilt für den einzelnen Typ: schreibt `mimeapps.list` über
  niwoe-mime (Default + Added Associations) und setzt im Permission-Store
  des Portals (`desktop-used-apps`) den Zähler, damit das nächste
  OpenURI/OpenFile ohne Rückfrage öffnet (in der VM geprüft).
  `UpdateChoices` lädt die Liste neu. Fenster 600×780 (Tokens).
- **Kein passendes Programm:** Hinweis, „AUS DEM STORE · SIGNIERT“ mit
  Programmen aus `crates/niwoe-catalog/typen.tsv` (neu: Typ → Pakete),
  „Installieren“ über `org.niwoe.Packages1` (polkit-Passwort wie im
  Store) mit Fortschritt; danach öffnet das neue Programm die Datei von
  selbst (in der VM mit Xarchiver geprüft, Paket danach entfernt). „Im
  Store weitersuchen“ öffnet den Store im Hub über `niwoe-ctl store
  search <Typ>`; der Store findet Programme jetzt auch über ihre Typen
  (ZIP, PDF, XCF). „Trotzdem öffnen mit“: Texteditoren zuerst.
- **Shell:** Wo eine Datei-Mitteilung „Kein Programm zum Öffnen gefunden“
  meldete, fragt sie jetzt das Portal (`OpenURI.OpenFile` mit `ask`); die
  alte Meldung bleibt nur, wenn das Portal nicht erreichbar ist. Gebaut,
  in der VM nicht ausgelöst (dort hat jeder Typ einer Datei-Mitteilung ein
  Programm); derselbe Aufruf ist über `portal_probe open-with` geprüft.
- **Aktiviert:** `AppChooser=niwoe;gtk;` in
  `system/xdg-desktop-portal/niri-portals.conf` und in der VM.
- **Seite „Standard-Apps“** (Schritt 9, eigener Agent, gemergt): neun
  Gruppen in zwei Spalten mit Herkunft „Vorgabe von NIWOE“ / „Von dir
  gewählt“, Aufklappen mit Kandidaten, „fehlt“ mit Store-Pille, „Alle
  Dateitypen einzeln ›“, „Auf Vorgaben zurücksetzen“ (entfernt nur die
  eigenen Standard-Einträge der Typen der Seite). Eigene mimeapps-Logik
  der Seite durch niwoe-mime ersetzt. Vorgaben in
  `system/xdg/niwoe-mimeapps.list` (→ `/etc/xdg/niwoe-mimeapps.list`).

**Offen für niwoe-os bzw. zur Entscheidung:**

- Platzhalter in den Vorgaben: Firefox für `mailto` (kein Mailprogramm in
  der Paketauswahl), FeatherPad als Texteditor, Archive ohne Vorgabe.
- Erledigt mit Weg (a), siehe oben. `XDG_CURRENT_DESKTOP`: niri setzt `niri`. `niwoe-mimeapps.list` lesen
  nur die Shell, das Portal und Programme, die die Shell startet
  (`NIWOE`). gio im Portal-Frontend und von niri gestartete Programme
  lesen sie nicht: nach „Zurücksetzen“ fiel PDF in der VM unter `niri`
  auf Firefox zurück (unter `NIWOE` richtig Papers). Wege: (a)
  `environment { XDG_CURRENT_DESKTOP "NIWOE:niri" }` in der niri-config
  (Portal-Konfiguration dann `niwoe-portals.conf` prüfen), (b) die Datei
  zusätzlich als `niri-mimeapps.list` installieren.
- Xarchiver aus Void öffnet ZIP nur mit `unzip`; File Roller steht darum
  jetzt zuerst. Zip-Unterstützung der Archivprogramme in niwoe-os prüfen.
- Mehrzahl in „Immer für PDF-Dokument verwenden“ (erledigt, siehe oben).
- Nach „Im Store weitersuchen“ bekommt der noch offene Dialog die Tastatur
  nicht von selbst zurück (Klick nötig).

## Eigener Dateidialog: Schritte 6 und 7 gebaut (21.12.2026)

Nach `PLAN.md`, Abschnitt 5, Schritte 6 (Vorschau) und 7 (Suche, Zuletzt
verwendet, Lesezeichen) mit den Tafeln 01–03 und 09, vom Nutzer zusammen
freigegeben. Commits 25385bb (Maße), b93c928 (Vorschau), 143aa06 (Suche,
Zuletzt verwendet, Lesezeichen, kleine offene Punkte), b29a811
(Nachbesserungen aus dem VM-Test). Keine neuen Abhängigkeiten: `image`,
`png`, `resvg` waren schon im Workspace; MD5 ist eine kleine eigene
Umsetzung mit den RFC-Werten und dem Beispiel der Thumbnail-Spezifikation
als Tests.

- Vorschau rechts: PNG/JPEG/WebP (`image`, mit Grenzen für Größe und
  Pixel), SVG (`resvg`), Textanfang (4 KiB, UTF-8-sicher, Zeilenzahl bis
  1 MiB), alles andere aus `~/.cache/thumbnails/{normal,large,x-large,
  xx-large}` (MD5 der GLib-URI, `Thumb::URI` und `Thumb::MTime` geprüft),
  sonst das Symbol. Abmessungen bzw. „· N Zeilen“ in den Fakten.
- Miniaturen in den Rasterkacheln, eigener Faden `portal-preview`,
  neueste Anfrage zuerst, alte Listings werden verworfen, Zwischenspeicher
  höchstens 160 Bilder. Leertaste = große Vorschau, Leertaste/Esc/Klick
  schließt, Pfeile blättern weiter.
- Suche (nur Namen): Feld in der Werkzeugleiste („In „X“ suchen“),
  Tippen im Öffnen-Dialog oder Strg+F startet sie. Bereich „Persönlicher
  Ordner“ / „Nur in „X““, Treffer mit Fundstelle im Akzent und dem Ort
  darunter, „N Treffer · Namen“, höchstens 500 Treffer, versteckte nur mit
  dem Schalter. Arbeitsfaden, jede neue Eingabe bricht die alte Suche ab.
  ↓ zum ersten Treffer, Alt+Enter zeigt den Ordner, Esc leert. Keine
  Treffer: Zustand aus Tafel 09 mit „Im persönlichen Ordner suchen“ und
  „Suche leeren“.
- „Zuletzt verwendet“ in der Seitenleiste: `recently-used.xbel` ohne
  XML-Crate gelesen, nur vorhandene Dateien, nach Nutzung sortiert
  (Spalte „Verwendet“). Gewählte und gespeicherte Dateien trägt der Dialog
  dort nach wie GTK (neue Datei, umbenennen); vorhandene Einträge bekommen
  nur neue Zeiten, der Rest bleibt Byte für Byte.
- Lesezeichen: Strg+D (markierter Ordner, sonst der offene) oder
  Rechtsklick auf einen Ordner (Seitenleiste, Liste, Pfad) → „Lesezeichen
  hinzufügen/entfernen“; `~/.config/gtk-3.0/bookmarks` atomar, alle
  offenen Dialoge bekommen die neuen Orte.
- Kleine Punkte: „Neuer Ordner“ (und sein Hinweis) fehlt in
  schreibgeschützten Ordnern, Strg+Umschalt+N tut dort nichts; freier
  Platz wird neu gelesen, wenn der Ordner verschwindet; Rückfrage und
  Kontextmenü werfen Schatten aus `Elevation` (CARD bzw. ISLAND).
- `ui/mod.rs` war über 600 Zeilen: die Antworten des Arbeitsfadens stehen
  jetzt in `ui/worker_side.rs`.

In der VM gesehen (Release-Build, dunkel und hell, Bilder
`scratchpad/portal/vm/s7-*.png`):

- Loupe: Raster mit Miniaturen (86 Bilder, PNG und SVG), Abmessungen
  rechts, große Vorschau mit Leertaste, Suche „bild-1“ im Ordner, Treffer
  geöffnet.
- Papers: PDF-Vorschau rechts und im Raster aus dem Thumbnail-Cache.
  **Ehrlich:** In der VM gibt es keinen Thumbnail-Dienst; die vier
  Thumbnails habe ich mit `papers-thumbnailer` erzeugt und `Thumb::URI`/
  `Thumb::MTime` von Hand eingetragen, so wie tumbler es täte. Danach
  wieder gelöscht.
- „Zuletzt verwendet“ zeigt die von Loupe, Papers und dem Dialog
  eingetragenen Dateien; GLib liest unsere Einträge und schreibt sie
  weiter (geprüft in der Datei).
- Strg+D legte das Lesezeichen „Anleitungen“ an, Rechtsklick → „Lesezeichen
  entfernen“ nahm es wieder heraus.
- FeatherPad: Suche „umzug“ im persönlichen Ordner, Textvorschau mit
  12 Zeilen; „Nichts gefunden“ mit beiden Knöpfen in `/usr/share`.
  „Speichern unter“ in `/usr/share`: kein „Neuer Ordner“.
- Testdaten (Testbilder, Textdatei, Thumbnails, `gtk-3.0`) wieder
  entfernt, Programme beendet, Modus dunkel wie vorgefunden.

Offen bzw. bewusst weggelassen:

- tumbler per D-Bus anstoßen: weggelassen. tumbler fehlt in der VM und
  kommt erst mit niwoe-os; ohne Dienst wäre der Code ungetestet. Bis dahin
  erscheinen PDF-Vorschauen nur, wenn ein anderes Programm Thumbnails
  angelegt hat.
- Seitenzahl bei PDF: weggelassen (bräuchte einen PDF-Leser).
- Textvorschau in der UI-Schrift: `niwoe_scene` bietet keine
  Festbreitenschrift; Tabulatoren werden zu vier Leerzeichen.
- Auswerfen von Wechseldatenträgern: offen. udisks2 ist in der VM nicht
  installiert, ohne Dienst bräuchte das Aushängen Sonderrechte; das Symbol
  ist da, der Knopf kommt mit udisks2 in niwoe-os.
- Inhaltssuche: nein (Entscheidung des Nutzers).

## Dateidialog abgenommen, niwoe-os beginnt (22.12.2026)

Der Nutzer zum fertigen Dateidialog: „also ich finde den super. Lass uns mit
dem Installer weiter machen.“ Der Dateidialog ist damit als Phase
abgeschlossen. Es folgt niwoe-os mit Calamares; der Installer soll optisch
zu NIWOE passen (Nutzer, 22.12.2026). Belegt: Void hat kein Paket
`calamares` (`xbps-query -Rs`), wohl aber `kpmcore`; Calamares kommt also
als eigenes Paket ins signierte Repo. Entwurf vor dem Bau, wie immer.

### Installer: Entwurf abgenommen, Pakete gebaut (22.12.2026)

Repo `niwoe-os` (GitHub privat, dazu Gitea im Heimnetz; `git push origin`
geht an beide). Alles Weitere dort in `PLAN.md`. `niwoe-calamares` 3.4.3 und
`niwoe-installer` 0.1.0 laufen in einem frischen Void in der Wegwerf-VM:
leere Platte, neben nachgestelltem Windows, manuelle Seite. Kopieren des
Systems nur simuliert; Pakete nicht signiert, nicht veröffentlicht.

Entscheidungen: immer Btrfs (außer von Hand), kein snapper, Verschlüsselung
angeboten, nicht vorausgewählt. **Nächster Schritt:** ISO mit `void-mklive`
und echtes Kopieren des Systems.

### Weg zur Installation auf dem Rechner des Nutzers (22.12.2026)

Zielrechner: zwei 4K-Monitore, RTX 4070 SUPER, eine NVMe mit dem jetzigen
System (bleibt unberührt). Installiert wird auf einer eigenen USB-SSD.

Entscheidungen des Nutzers:

- Leiste auf **allen** Monitoren, Hintergrundbild ebenso. Benachrichtigungen
  nur auf dem Hauptmonitor (Vorschlag, kein Widerspruch).
- Der Installer erkennt NVIDIA-Karten und bietet den Treiber **per Auswahl**
  an (unfrei, Voids offizielles Zusatz-Repo).
- Der Treiber liegt auf der ISO. Empfohlen, aber nicht vorausgewählt;
  daneben der freie Treiber.
- Verschlüsselung: LUKS2, eigenes unverschlüsseltes `/boot`, Abfrage im
  Startbild mit der gewählten Tastatur. Bekannter Nachteil: Der Kernel ist
  gegen Austausch am Gerät nicht geschützt; ältere Kernel müssen für
  Sicherungspunkte bleiben.

Befund im Code (`a09002e`): Die Shell legt nur eine Leiste und einen
Hintergrund an, und kein Programm außer dem Bildschirmfoto-Werkzeug beachtet
die Skalierung; über 100 % vergrößert niri das Bild, es wird unscharf.

Schritt 2 (Zweig `hidpi`) ist seit `c84888a` in main.

Die erste abgenommene ISO vom 22.12.2026 (`niwoe-os` `2da4a6e`) ist
**überholt und nicht zum Installieren gedacht**: Der Audit fand zwei Wege,
auf denen die manuelle Seite eine andere als die gewählte Platte verändert.

**Gezielter Audit des Neuen seit dem 19.12.2026** (drei Prüfläufe, nur
lesend; Funde im Code nachgeprüft):

- Kein Weg zu root ohne Passwort. `cargo audit`: 0 Schwachstellen.
- `niwoe-pkgd` (`b645854`): Fehlversuche verdrängen keine guten Snapshots
  mehr; volles `/boot` und ein Kernel ohne Initramfs werden erkannt; die
  xbps-Sperre ist für Benutzer zu; `InstallUpdates` installiert nichts
  Neues; ein kaputtes Paket lässt sich aktualisieren und entfernen.
- Sitzung (`4005541`, `20876f8`, `322b24c`): präparierte SVG-Dateien,
  Eingaben in den eben geöffneten Dateidialog, falscher Ordner beim
  Neuladen, Speichergrenze der Vorschau, doppelte Tastatur und liegen
  gebliebene Puffer im Sperrbildschirm.
- Installer (`niwoe-os`): vergessene Änderungen an einer anderen Platte,
  GRUB-Ziel beim BIOS-Start, `crypttab`; siehe dort `PLAN.md`.

Alte Kernel entfernt `niwoe-pkgd` seit `e7c0c6a` selbst (Regeln in
`update-dienst.md`; mit Voids `vkpurge` im Container geprüft).

**Kernel und Aktualität von Void** (22.12.2026 abgefragt): `linux` ist
6.18.70, die Langzeitreihe, einen Tag alt oder jünger; `linux-mainline` ist
7.3.10, `linux7.4` ist da. Void hält sich als Vorgabe an die Langzeitreihe.
Zurück liegen u. a. glibc (2.41, aktuell 2.44) und gcc 14. Ob NIWOE den
neuesten Kernel zur Wahl anbietet, entscheidet der Nutzer.

Geprüft sind die Korrekturen mit Tests, nicht auf echter Hardware.

**Neue ISO vom 22.12.2026** (`niwoe-os` `630b760`, Shell `e7c0c6a`):
`niwoe-os/out/niwoe-20261222-x86_64.iso`, SHA-256 `1fd95e58…992b1615`; sie
ersetzt die gleichnamige vom Vormittag. In VMs abgenommen: Klickweg mit
fremder Platte (danach bitgleich), Ventoy, verschlüsselt auf USB, Kernel-Paket
neu eingespielt samt Aufräumen und Neustart, Start mit `linux7.4` und
gebautem NVIDIA-Modul; mit der ISO davor: BIOS von Hand, „Freier Treiber“,
zwei 4K-Ausgänge. Nicht geprüft: echte Hardware, NVIDIA an einer echten
Karte, echtes Windows, Rückkehr zu einem Snapshot.

**Nächster Schritt:** Live-Test vom Ventoy-Stick des Nutzers, dann
Installation auf der USB-SSD.

Reihenfolge: ISO und Installation in der VM; scharfe Darstellung und mehrere
Monitore (Zweig `hidpi`); gezielter Audit des Neuen seit dem 19.12.2026;
NVIDIA live vom Stick prüfen; Installation auf der USB-SSD.

## Eigener Dateidialog: Entwurf abgenommen (21.12.2026)

Der Nutzer zum Entwurf (9 Tafeln hell/dunkel, Plan in
`~/Projekte/niwoe-entwuerfe/dateidialog/PLAN.md`, Artefakt „NIWOE
Dateidialog“): „ich finde alles super. Deutlich besser als das was jetzt
unter linux zu sehen ist.“ Damit gelten die Empfehlungen zu den offenen
Punkten:

1. Dialog als Glas wie Hub und Store.
2. PDF-Vorschau aus dem Thumbnail-Cache; tumbler kommt als Paket in
   niwoe-os. Kein Rust-Crate für PDF.
3. MIME-Erkennung mit eigenem kleinem Leser (shared-mime-info), kein
   `xdg-mime`-Crate.
4. Suche nur nach Namen.
5. Vorgaben für Texteditor, Archive und mailto: entscheidet sich mit der
   Paketauswahl in niwoe-os; bis dahin FeatherPad als Platzhalter.
6. „Immer verwenden“ gilt für den einzelnen Dateityp.
7. Installieren direkt aus „Öffnen mit“ (Passwort wie im Store).
8. `GTK_USE_PORTAL=1` in der Sitzung.
9. Musik und Videos in der Seitenleiste nur, wenn der Ordner Inhalt hat.

Neue Abhängigkeiten sind nicht nötig (smithay-client-toolkit, zbus, image,
resvg sind schon im Workspace). Bau nach `PLAN.md`, Abschnitt 5.

## Eigener Dateidialog: Schritte 1–3 gebaut (21.12.2026)

Nach `PLAN.md`, Abschnitt 5. Schritt 4 (echter Inhalt) erst nach
Rückmeldung des Nutzers.

1. **`niwoe-mime`** (Bibliothek): eigener shared-mime-info-Leser (globs2,
   kompiliertes magic, aliases, subclasses, generic-icons, Kommentare),
   Desktop-Index (.desktop → MIME-Typen, Hidden/TryExec beachtet) und
   mimeapps.list lesen und schreiben nach XDG (Nutzer vor System,
   atomar). Fixture-Tests. Commit 2d2e4ae.
2. **`niwoe-portal`** (Binary `xdg-desktop-portal-niwoe`, eigenes Paket):
   zbus-Dienst `org.freedesktop.impl.portal.desktop.niwoe` mit FileChooser
   (OpenFile, SaveFile, SaveFiles) und AppChooser (ChooseApplication,
   UpdateChoices), Request-Objekte, `niwoe.portal`, D-Bus-Service-Datei,
   `niri-portals.conf` mit `FileChooser=niwoe;gtk;` und
   `AppChooser=niwoe;gtk;`, Leerlauf-Ende nach 60 s. Commit 4b26434.
3. **Eigenes Fenster** (xdg-toplevel `org.niwoe.Portal`, rohes
   wayland-client): Titelleiste mit Titel, rundem Schließen-Knopf und
   Ziehen, Glas über ext-background-effect, Eltern über xdg-foreign v2,
   Escape = Abbrechen. Inhalt nur Platzhalter („Dateidialog“ bzw. „Öffnen
   mit“ und „Abbrechen“). Maße im Token-Modul `FileDialog`. niri-Regel:
   schwebend, ohne xray. Commits d3cedd2, e721083.

In der VM gesehen (Release-Build aus dem Void-Container, dunkel, Stichprobe
hell):

- Portal startet per D-Bus-Aktivierung, beendet sich 60 s nach dem letzten
  Aufruf.
- Papers (GTK 4) Strg+O: Dialog schwebt mittig über Papers (am
  Bildschirmrand gehalten, weil Papers schmaler ist), Glas zeigt Papers
  verschwommen. Abbrechen, Schließen-Knopf, Escape → Papers bekommt
  „abgebrochen“ und läuft weiter. Ziehen an der Titelleiste geht.
- Firefox Strg+O: Dialog mit Eltern (Titel „Open File - Mozilla Firefox“).
- GTK 3 (`GTK_USE_PORTAL=1 gtk3-demo-application`): erreicht uns, schickt
  aber kein Eltern-Handle; der Dialog schwebt dank der Regel mittig.
- „Öffnen mit“ (OpenURI mit ask, https): AppChooser-Platzhalter erscheint.
- Request.Close von der App schließt den Dialog.
- `kill -9` des Portals bei offenem Dialog: Fenster weg, Papers läuft
  weiter; nächstes Strg+O startet das Portal neu.
- Ohne `niwoe.portal` nimmt das Frontend den GTK-Dialog.

Offen:

- **Absturz fällt nicht auf gtk zurück.** xdg-desktop-portal wählt das
  Backend nur nach vorhandenen `.portal`-Dateien; stürzt unser Dienst ab,
  bekommt die App einen Fehler, kein GTK-Dialog.
- ~~HiDPI: nur Maßstab 1.~~ Erledigt am 22.12.2026 (siehe oben).
- niri kennt xdg-dialog-v1 nicht; „modal“ wird nicht erzwungen.
- Der Hub listet den Dialog als „org.niwoe.Portal“ (keine .desktop-Datei).
- Wechsel hell/dunkel greift erst beim nächsten Dialog.
- `gtk4-demo-application` ist in der VM kaputt (Template-Fehler), deshalb
  Papers als GTK-4-Probe.
- Die Einstellungsseite „Standard-Apps“ hat eigenen mimeapps-Code; später
  auf `niwoe-mime` umstellen.
- In der VM steht `niri-portals.conf` wieder auf dem alten Stand (gtk),
  weil der Platzhalter nur abbrechen kann. Testfassung liegt als
  `/etc/xdg-desktop-portal/niri-portals.conf.niwoe-test`; Binary, Service-
  und Portal-Datei sowie die niri-Regel in `~/.config/niri/config.kdl`
  (Sicherung `config.kdl.vor-portal`) bleiben installiert.
- Testwerkzeug: `cargo run -p niwoe-portal --example portal_probe --
  open-file|save-file|open-uri URI [Sekunden bis Close]`.

## Eigener Dateidialog: Schritt 4 „Öffnen“ gebaut (21.12.2026)

Nach `PLAN.md`, Abschnitt 5, Schritt 4, und den Tafeln 01 (Liste) und 02
(Raster). Commits 6a3133d (Symbol-Lader als Crate `niwoe-icons`, damit
Portal und Shell ihn teilen), fd54d95 (Maße und Symbole), 0560a0f
(Ansicht), dazu die Nachbesserungen aus dem VM-Test.

- Seitenleiste: Programm, das fragt (Name und Symbol aus der App-ID, wenn
  das Frontend eine liefert), Orte (Persönlicher Ordner, Dokumente,
  Bilder, Downloads; Musik und Videos nur mit Inhalt), Lesezeichen aus
  `~/.config/gtk-3.0/bookmarks`, Geräte unter `/run/media/$USER` aus
  `/proc/self/mountinfo` mit Größe (statvfs). Auswerfen fehlt noch.
- Oben: Zurück/Vor, Pfadleiste aus Pillen (kürzt mit „…“), Strg+L bzw.
  „/“ oder „~“ öffnet das Ortsfeld (Text ganz ausgewählt, Tippen
  ersetzt), Umschalter Liste/Raster. Suche fehlt (Schritt 7).
- Liste (Name, Geändert, Größe, Klick auf den Kopf sortiert), Raster mit
  Ordner-Pillen und Kacheln, Ordner zuerst. Filter aus `filters` und
  `current_filter` als Pille mit Menü und Hinweis „N Dateien sind durch
  den Filter … ausgeblendet“. Mehrfachauswahl (Strg/Umschalt, Strg+A) bei
  `multiple`, `directory=true` zeigt nur Ordner, Versteckte per Schalter
  und Strg+H. Tastatur mit Wiederholung: Pfeile, Bild auf/ab, Pos1/Ende,
  Enter, Rücktaste/Alt+Hoch, Alt+Links/Rechts, Strg+1/2, Esc. Doppelklick
  oder Enter öffnet; der Knopf zählt („3 öffnen“) und gibt file://-URIs.
- Faktenspalte rechts (Symbol, Typ, Größe, Geändert, Ort, Summe der Wahl);
  echte Vorschau erst Schritt 6.
- Ordner liest ein Arbeitsfaden in Stücken, veraltete Listen werden
  verworfen; inotify nur auf dem offenen Ordner, solange der Dialog offen
  ist, gebündelt nach 300 ms. Symbole aus Papirus wie im Store, Typ über
  `niwoe-mime`.
- Speichern und „Öffnen mit“ bleiben Platzhalter (Schritte 5 und 8).

Abweichungen: Liste und Raster zeichnet der Dialog selbst mit denselben
Tokens wie `collection`; die `collection`-Bausteine sind Taffy-Bäume mit
festen IDs und taugen nicht für tausende Zeilen mit Scrollen. Kacheln
zeigen das Papirus-Symbol des Typs, keine Miniaturen (Schritt 6). Das
Portal nimmt `libc` und `xkbcommon` aus dem Workspace dazu.

In der VM gesehen (Release-Build, dunkel und hell, Bilder
`scratchpad/portal/vm/s4-*.png`):

- Papers Strg+O: Filter „Alle Dokumente“ mit 6 Einträgen im Menü,
  „PDF-Dokumente“ gewählt, Hinweis zählt die ausgeblendete `.txt`; drei
  PDFs per Umschalt+Pfeil gewählt, „3 öffnen“ → Papers öffnet alle drei.
  Papers übergibt `current_folder`, der Dialog startet dort.
- Loupe Strg+O: Raster mit Bildschirmfotos, Scrollen mit dem Rad, neue
  Datei im Ordner erscheint ohne Zutun (inotify), Enter öffnet das Bild.
- Großer Ordner (8321 SVG): sofort bedienbar, Ende per Ende-Taste.
- Firefox Strg+O: Titel „Open File - Mozilla Firefox“, PDF geöffnet. Ohne
  App-ID vom Frontend fehlt der Programmkopf in der Seitenleiste.
- Ordnerwahl (`portal_probe open-folder`): nur Ordner, Knopf
  „Auswählen“, Antwort `file:///home/eduard/Dokumente/Anleitungen`.
- Speichern-Platzhalter bricht sauber ab (Antwort 1).

Offen:

- Zahl der Objekte eines Ordners zählt versteckte Dateien mit, die
  Faktenspalte des offenen Ordners nicht (8 gegen 6).
- Der Dialog merkt sich den letzten Ordner nicht selbst (nur über
  `current_folder` der App).
- Firefox und andere ohne Registrierung: kein Programmkopf.
- Platzhalter Speichern: „Abbrechen“ sitzt nicht ganz rechts.
- In der VM steht `niri-portals.conf` wieder auf gtk (Sicherung
  `niri-portals.conf.vor-schritt4`), weil Speichern noch fehlt; ein
  Dateidialog, der nur abbrechen kann, würde das Speichern in allen
  Programmen verhindern. Das neue Binary ist installiert (altes als
  `/usr/libexec/xdg-desktop-portal-niwoe.vor-schritt4`). Testdateien
  liegen in `~/Dokumente/Anleitungen` der VM.
- `portal_probe` kann jetzt auch `open-folder`.

## Eigener Dateidialog: Schritt 5 „Speichern“ gebaut (21.12.2026)

Nach `PLAN.md`, Abschnitt 5, Schritt 5, und den Tafeln 04 (Speichern), 05
(Rückfrage), 06 (Ordner wählen) und den Zuständen aus 09. Commits 273d1a3
(Symbole Stift, Ordner mit Plus, Auswerfen), cd17e92 (Maße), bf7c6d7
(Speichern, mehrere speichern, Ordner wählen), dazu die Nachbesserungen
aus dem VM-Test.

**In der VM ist der eigene Dateidialog jetzt aktiv:**
`/etc/xdg-desktop-portal/niri-portals.conf` = `system/xdg-desktop-portal/
niri-portals.conf` mit `FileChooser=niwoe;gtk;`. „Öffnen mit“
(AppChooser) bleibt bis Schritt 8 beim GTK-Backend (Zeile entfernt, auch
im Repo). Sicherung `niri-portals.conf.vor-schritt5`.

- Speichern: Namensfeld oben mit `current_name` bzw. `current_file`
  (Ordner und Name), Name ohne Endung vorausgewählt, ohne Vorschlag
  „Unbenannt“ + Endung. Typ-Pille aus `filters` zeigt die Endung
  („Text Files (.txt)“) und tauscht sie beim Wechsel, solange der Nutzer
  keine eigene getippt hat; passt die vorgeschlagene Endung zum Typ
  (.html bei „*.htm, *.html“), bleibt sie. GTK schickt Muster wie
  `*.[tT][xX][tT]`, die werden als `.txt` gelesen.
- Vorhandene Dateien sind blasser, ein Klick übernimmt den Namen,
  Doppelklick speichert. Enter speichert (auf einem Ordner: öffnet ihn),
  Tab wechselt zur Liste, Strg+Umschalt+N oder „Neuer Ordner“ legt eine
  Zeile über der Liste an (Enter legt an und öffnet, Esc bricht ab).
- Rückfrage beim Überschreiben als Karte über einem Schleier: Vorauswahl
  „Beide behalten“ (Name (2).ext, aus „Name (2)“ wird „Name (3)“),
  „Ersetzen“ in Fehlerfarbe, Abbrechen; Pfeile/Tab wechseln, Esc zurück.
- Prüfungen: leer, „/“ (Vorschlag mit „-“), „.“/„..“, zu lang (255 Byte,
  gekürzt), schreibgeschützter Ordner (Vorschlag „Persönlicher Ordner“).
  Hinweis in Fehlerfarbe unten in der Liste mit Pille „Vorschlag
  nehmen“, der Knopf „Speichern“ ist aus.
- Zustände statt der Liste: „Kein Zugriff auf „X““, „„X“ gibt es nicht
  mehr“ bzw. „Der USB-Stick ist nicht mehr da“ (unter `/run/media`,
  Knöpfe „Erneut versuchen“, „Persönlicher Ordner“), „Dieser Ordner ist
  leer“ (Speichern geht dort trotzdem).
- Rechts „SPEICHERN IN“: Ordner, Pfad, Inhalt, freier Platz (statvfs),
  Schreibrecht nur wenn nein. Ordner wählen: „GEWÄHLT“, Schreibrecht
  ja/nein, Knopf „„X“ wählen“, Fußzeile „Ohne Markierung gilt der offene
  Ordner“. SaveFiles: nur Ordner, rechts die Namen, vorhandene als
  „vorhanden“ markiert, eine Rückfrage für alle, Antwort je Datei.
- Mittig: niri setzt einen Dialog mit Elternfenster mittig über das
  Elternfenster und schiebt ihn bei schmalen Eltern an den Rand. Der
  Dialog fragt beim Öffnen einmal niri (`niwoe-niri`, Fenster mit Fokus);
  ist das Fenster schmaler als der Dialog, erscheint er ohne Eltern (niri
  mittet ihn auf dem Bildschirm) und bekommt das Elternfenster nach dem
  ersten Bild (dann nur noch Stapelung). Kein Abfragen danach.
- Letzter Ordner je Programm in `$XDG_STATE_HOME/niwoe/dateidialog-ordner`
  (Zeilen „App-ID Tab Pfad“, höchstens 64, atomar über Umbenennen), nur
  wenn die App keinen `current_folder` schickt.
- Programmkopf: fehlt die App-ID vom Frontend und hat die Anfrage ein
  Elternfenster, kommt sie von niri (Fenster mit Fokus); ohne beides kein
  Kopf.
- Objektzahl der Ordner zählt versteckte Dateien nicht mehr.

In der VM gesehen (Release-Build, Bilder `scratchpad/portal/vm/s5-*.png`):

- FeatherPad (Qt 6 über das Portal) „Speichern unter“: Dialog mittig auf
  dem Bildschirm (FeatherPad ist schmaler), Kopf „FeatherPad“, Klick auf
  `Notizen.txt` übernimmt den Namen, Enter → Rückfrage, „Beide behalten“
  → `Notizen (2).txt` gespeichert; ungültiger Name `Bericht/Entwurf.txt`
  → Hinweis, „Vorschlag nehmen“ → `Bericht-Entwurf.txt` gespeichert;
  „Ersetzen“ überschreibt.
- Firefox „Seite speichern“: startet in Downloads (leer, Speichern geht),
  Typ „Text Files (.txt)“ macht `ENCHANT.txt`, zurück zu „Web Page,
  complete (.html)“ wieder `ENCHANT.html`; gespeichert. „Neuer Ordner“
  `Webseiten` angelegt, betreten, dort gespeichert.
- Papers (GTK 4) „Speichern unter“: startet in `Anleitungen`, Rückfrage
  für `Waschmaschine.pdf`, Esc, neuer Name → gespeichert.
- `portal_probe save-files`: `Notizen.txt` als vorhanden markiert,
  Rückfrage, Antwort `Notizen (3).txt` und `Einkauf.txt`.
- `portal_probe open-folder`: kein Programmkopf, `/root` → „Kein Zugriff“,
  `/usr` → Schreibrecht nein, Dokumente markiert, Strg+Enter → Antwort
  `file:///home/eduard/Dokumente`.
- Ordner während des Speicherns gelöscht → „„Weg“ gibt es nicht mehr“,
  `/usr/share` → schreibgeschützt mit Vorschlag. Hell und dunkel; Modus
  wieder dunkel. Testdateien wieder entfernt.

Offen:

- Echter USB-Stick nicht geprüft (nur gelöschter Ordner); Auswerfen fehlt.
- Ein Probe-Aufruf ohne Fenster bekam vor der Nachbesserung den Kopf des
  Fensters mit Fokus; jetzt nur noch mit Elternfenster. Ein Programm ohne
  App-ID, dessen Fenster beim Aufruf nicht den Fokus hat, bekäme den
  falschen Kopf (selten, nicht gesehen).
- Freier Platz bleibt nach „Ordner weg“ der alte Wert.
- Ordner wählen zeigt „Neuer Ordner“ auch in schreibgeschützten Ordnern
  (Anlegen meldet dann den Fehler in der Zeile).
- Die Rückfrage hat keinen Schatten, nur einen Rand.

## Früherer Plan für Mittwoch, 23.12.2026 (überholt, siehe oben)

Der Nutzer hat am 20.12.2026 entschieden, wegen des Wochenlimits (76 %
verbraucht, Rücksetzung Mittwoch früh) bis dahin nichts Großes mehr zu
starten. Am Mittwoch in dieser Reihenfolge:

**A und B sind am 21.12.2026 erledigt** (vom Nutzer auf Montag vorgezogen).
Ergebnis je Punkt unter „Sicherheitsfixes in der VM nachgeprüft
(21.12.2026)“ im Abschnitt Phase 5. Offen bleiben A.9 (Btrfs-`/`), Proxy
(A.10) und die Pakete außer `niwoe-pkgd` auf einem laufenden System (A.11).

**A. Sicherheitsfixes in der VM nachprüfen** (ein Agent, Hauptbaum).

1. Im Void-Container bauen, dann einspielen (alte Fassungen als
   `*.vor-sicherheit`): `/usr/libexec/niwoe-pkgd`, die Shell
   (`niwoe-shell`, Client geändert), `system/pkgd/org.niwoe.packages.policy`
   nach `/usr/share/polkit-1/actions/`; Bus mit `ReloadConfig` neu laden.
   Besser: das Paket `niwoe-pkgd` statt der Handkopie installieren (Punkt 11).
2. Update über die Seite „Updates“: Phase `downloading` ist abbrechbar, ein
   Abbruch dort installiert nichts; ab `unpacking` ist der Knopf aus und
   `Cancel` wird abgelehnt. Dafür braucht es ein offenes Update (sonst ein
   Paket gezielt zurücksetzen oder `Install` eines Testpakets).
3. Während der Transaktion `niwoe-pkgd` mit `kill -9` beenden: xbps läuft
   zu Ende (`/var/log/niwoe-pkgd/xbps.out` wächst); der nächste Auftrag
   repariert zuerst.
4. polkit-Dialog zeigt bei Install/Remove die Paketnamen; Remove fragt
   jedes Mal, Install innerhalb des keep-Fensters nicht (belegt die Annahme
   zu `auth_admin_keep`). Den neuen Dialog auch im hellen Modus ansehen.
5. `Remove(["base-system"])` und `Remove(["niri"])` → `protected`.
6. Gefälschtes Signal an den Busnamen der Shell wird ignoriert.
7. Leerlauf-Ende nach 60 s: Name sofort frei, neuer Aufruf startet neu.
8. Rechte: `/var/log/niwoe-pkgd` 0700, Dateien 0600.
9. Nicht möglich in dieser VM: Btrfs-`/` (ext4). Bleibt offen bis niwoe-os.
10. Proxy/Spiegel mit `xbps-fetch` (gleiche Quellen aus `/etc/xbps.d`).
11. Pakete aus dem eigenen Repo in der VM installieren (bisher nur
    Container). Signiert wird nur auf dem Host mit dem Schlüssel des
    Nutzers; der Schlüssel kommt nie in die VM.

VM-Regeln wie immer: nicht ausschalten, Viewer offen lassen, 1920×1080,
Passwort nur aus `~/.config/niwoe-vm.env`, Sicherung vor dem Update liegt
unter `~/VMs/sicherung/niwoe-void.vor-vollupdate.qcow2`.

**B. Kleine Befunde aus dem vollen Update** (im selben Lauf oder danach):

- Splash zeigt beim Neustart „Wird ausgeschaltet“ statt „Wird neu
  gestartet“ (`05-niwoe-splash.sh`, Prüfung `[ -x /etc/runit/reboot ]`;
  Ursache unklar).
- Nach Esc aus den Einstellungen öffnet erst der zweite Klick das
  Statusmenü.
- „Alle aktualisieren“ ausblenden, wenn alles aktuell ist (DESIGN.md:
  Nichtverfügbares nicht zeigen).
- Hub-Treffer „Updates“ hat ein anderes Symbol als die Seitenleiste.
- Protokoll von `niwoe-pkgd` ist ohne syslog nicht nachlesbar (für
  niwoe-os: socklog oder eigenes Protokollziel).
- Alter Kernel bleibt in `/boot` (`vkpurge`; Punkt für niwoe-os).
- Die aufgezeichnete xbps-Ausgabe des vollen Updates liegt als
  `crates/niwoe-pkgd/tests/fixtures/update-kernel-glib-recorded.txt` im
  Repo, wird aber noch von keinem Test gelesen: Parser-Test dazu schreiben.

**C. Homepage** (eigenes Repo, siehe unten „Homepage“).

**E. Neue Marke und Hintergrundbilder einbauen** (Wunsch des Nutzers,
20.12.2026; Entwürfe unter `~/Projekte/niwoe-marke-entwurf/`, nicht im
Repo). Der Nutzer hat ein Zeichen „OE“ (blauer Ring, drei Balken, der
oberste grün), die Wortmarke NIW+OE und ein Hintergrundbild-Paar hell/dunkel
(Kompass, Leiterbahnen, Ranke) vorgelegt. Vor dem Bau zu klären (Fragen an
den Nutzer gestellt und beantwortet):

- **Originale liegen vor** (20.12.2026): Wortmarke, Zeichen (auch eine
  16-px-Fassung und einfarbige Fassungen) und App-Icon als SVG unter
  `~/Projekte/niwoe-marke-entwurf/svg/NIWOE_SVG/2_Wortmarke_und_Icons/`;
  Hintergrundbilder als SVG (3840×2400) direkt im Ordner:
  `NIWOE_Wallpaper_hell.svg` und `NIWOE_Wallpaper_dunkel.svg` (Fassung mit
  Ring statt Chip in der Mitte, vom Nutzer gewählt). Maße der Wortmarke:
  viewBox `-12 -12 636 142`, Strichstärke 21, runde Enden; Farben
  `#12304F` (hell) , Ring `#2E9FDC`, Balken oben `#2FC274`. Diese Werte
  gehören in `niwoe-tokens`, nicht in den Zeichencode.
- Das Hintergrundbild bleibt mit Wortmarke und Beschriftungen (Entscheidung
  des Nutzers: es ist das bisherige Bild, nur mit Schrift).
- Vor dem Einbau prüfen, ob die Dateien im Ordner und die im Zip
  (`1_Wallpaper_aktuell`) dieselbe Fassung sind; die im Ordner sind neuer.
- `DESIGN.md` anpassen: Zeichen in der Leiste (Hub-Schaltfläche) erlaubt;
  Grün bleibt Statusfarbe, Ausnahme nur im Zeichen; „Kein Kompass-Logo“
  bleibt (der Kompass ist Bildmotiv, nicht Logo).
- Betroffen: Boot (Plymouth), Login, Sperre, „Über“, Willkommen,
  Hub-Schaltfläche, Standard-Hintergrundbild je Modus (wechselt mit dem
  Modus), weichgezeichnete Fassung für den Greeter, Homepage (Wortmarke,
  Favicon, Vorschaubild, Bildschirmfotos). Kontrast über dem hellen Bild
  neu messen.

**E erledigt (21.12.2026; in der VM gesehen, siehe unten):**
Wortmarke und Zeichen „OE“ aus `niwoe_tokens::brand`, gezeichnet von
`niwoe_ui::brand` (pixelgleich zu den SVG in `assets/brand`). Wortmarke in
Boot (Plymouth-Bilder neu), Login und Einstellungen › Übersicht; Zeichen als
Hub-Schaltfläche (24 px, bei offenem Hub einfarbig). Die beiden Bilder des
Nutzers sind die Bilder der Themes (`themes/{dark,light}/assets/wallpaper.png`,
3840×2400) und wechseln mit dem Modus. **Alle übrigen Hintergrundbilder sind
entfernt** (Nutzer, 21.12.2026: „Wenn jemand später ein eigenes Wallpaper
haben will, soll er es sich selbst aussuchen“; eine kleine Bilderserie des
Nutzers kann später kommen). Kontrast über beiden Bildern gemessen, alle
Texte ≥ 4,5:1. Dabei behoben: die Helligkeitsmessung hinter Sperre und Login
(`grey_level`) ergab immer 255. Nach Ermessen entschieden (Nutzer: „nach
eigenem Ermessen“): Ring und Grün im hellen Modus bleiben in den
Markenfarben, der weichgezeichnete Fleck der Wortmarke unter Sperr- und
Login-Karte bleibt, Lizenz der Bilder GPL-3.0-or-later.
In der VM zu prüfen: Plymouth → Login pixelgleich und Übergang, Login und
Sperre in beiden Modi, Hub-Schaltfläche (Ruhe, Zeiger, gedrückt, offen,
Fokus), Bildwechsel mit dem Modus, Seite „Übersicht“, `dracut --force` für
die neuen Plymouth-Bilder, Bildschirmfoto-Werkzeug (Deckung geändert).

**E in der VM gesehen (21.12.2026, 1920×1080):** Eingespielt wurden
Shell, Greeter, Sperre, Bildschirmfoto-Werkzeug und Polkit-Agent (alte
Fassungen `/usr/local/bin/*.vor-marke`), die beiden neuen `wallpaper.png`
in `/usr/local/share/niwoe/themes/{dark,light}/assets/` (`*.vor-marke`),
die neuen Wortmarken-Bilder im Plymouth-Thema (altes Thema
`niwoe.vor-marke`), danach `dracut --force` für 6.18.69_1 (altes initramfs
`*.vor-marke`; die neuen Bilder stehen im initramfs). Das frühere
Zusatzbild `/usr/share/wallpapers/niwoe/quompass-hell-invertiert.png` liegt
jetzt unter `/var/backups/niwoe-vor-marke/`; Alpine Dawn war in der VM nicht
installiert. `~/.config/niwoe/config.toml` von eduard nennt als Hintergrund
das Bild des dunklen Themes selbst (kein eigenes Bild); es wechselt mit dem
Modus und wurde nicht geändert. Ergebnis je Punkt:

- Neustart über das Statusmenü: Splash „Wird neu gestartet“ mit neuer
  Wortmarke, Boot-Splash mit neuer Wortmarke und Laufbalken, dann Login.
  Übergabe ohne Schwarzbild in Abständen von etwa 0,7 s gesehen (letztes
  Plymouth-Bild nur Wortmarke, nächstes Bild schon der einblendende Login
  mit der Wortmarke oben). Pixelgleichheit des ersten Login-Bilds nicht im
  Einzelbild belegt (Aufnahme zu langsam).
- Login dunkel und hell (hell über den Benutzer `demo` im hellen Modus),
  Wortmarke oben in den Farben des Modus, Grün im obersten Balken.
- Sperre dunkel und hell mit neuem, weichgezeichnetem Bild.
- Hub-Schaltfläche: Ruhe (Zeichen in Markenfarben), Zeiger (Kissen),
  gedrückt und offen (einfarbig auf dem Akzentkissen; der Druck öffnet den
  Hub sofort). Fokus: Die Leiste hat keinen Tastaturfokus, entfällt.
- Bild wechselt mit dem Modus (dunkel → hell → dunkel), auch der Eintrag
  `[wallpaper] path` folgt.
- Seite „Übersicht“ mit Wortmarke in beiden Modi. Sie zeigt Rechnernamen
  und den Prozessor; der Hub zeigt unter „Dieses Gerät“ ebenfalls den
  Prozessor (die VM reicht den des Wirts durch, i9-14900).
- Bildschirmfoto-Werkzeug in beiden Modi: Deckung und Auswahl richtig.
- Kein Fehler gefunden, kein Commit nötig. Am Ende: eduard angemeldet,
  entsperrt, dunkler Modus wie vorgefunden.
- Login-Modus geklärt (Nutzer, 21.12.2026: „Ich würde den Login so
  gestalten wie die Sitzung“): Er folgt dem Modus des Benutzers auf der
  Karte, wie gebaut (`niwoe-greeter/src/look.rs`); `DESIGN.md` angepasst.
- **Homepage veröffentlicht** (21.12.2026, Freigabe des Nutzers):
  `https://quompacc.github.io/niwoe/`, Repo `quompacc/niwoe` öffentlich,
  Geschichte vor dem ersten Push neu begonnen (keine alten Bilder mit
  privaten Angaben), GitHub Pages aus `main` /, `noindex` entfernt.
- **Phase 5 abgenommen** (Nutzer, 21.12.2026, nach eigener Durchsicht in
  der VM von Boot bis Sitzung: „Bisher sieht alles gut aus … Fang mit dem
  Store an. Ich finde alles super.“). Einzige Anmerkung: die Schrift; in
  der VM wegen der Auflösung nicht zu beurteilen, bleibt so und wird auf
  echter Hardware angesehen.
- **Store, dritte Runde vom Nutzer angenommen** (21.12.2026): Store-Karte
  unter den Programm-Kacheln, nur noch vier angeheftete Programme im Hub,
  Passwortdialog mit der Aktion im Titel („ok, finde ich gut so. Das muss
  sich natürlich im Alltag noch beweisen“). Passwortdialog im hellen
  Modus nicht deckend: behoben, siehe „Passwortdialog deckend“ unten.
- **Store begonnen** (21.12.2026). Entwurf (abgenommen) als Vorlage unter
  `~/Projekte/niwoe-entwuerfe/store/` (`Main`, `Detail`, `Suche`,
  `Updates`; Tafeln der Design-Leinwand, Artefakt „NIWOE Store im Hub“).
- **Store gebaut und in der VM gesehen** (21.12.2026), wartet auf die
  Durchsicht des Nutzers. Stand, Abweichungen und offene Fragen unter
  „Store „Programme“: gebaut“.

- **Store, zweite Runde gebaut und in der VM gesehen** (21.12.2026, nach
  der Rückmeldung des Nutzers „Der store ist nur als kleine
  schriftandeutung oben im hub … Es nur die passwort abfrage kommen“),
  wartet auf seine Durchsicht. Siehe „Store, zweite Runde“.
- **Store, dritte Runde gebaut und in der VM gesehen** (21.12.2026,
  Freigabe des Nutzers: Karte nach links unter die Kacheln, Dialog
  sprachlich glätten), wartet auf seine Durchsicht. Siehe „Store, dritte
  Runde“.

## Store, dritte Runde (21.12.2026)

Commits `2d4018f` (Karte), `6ebe105` (`.policy` ohne „(en)“), `db0e4a0`
und `d24b402` (Titel im Passwortdialog), `3bd3e04` (Fehler im
Store-Auftrag, siehe unten). CI grün.

- **Karte „Store“ links unter den Kacheln**, so breit wie die Kachelreihe,
  unten bündig mit der dritten Fensterzeile. Die Programmspalte zeigt eine
  Reihe aus vier Kacheln (vorher bis zu acht in zwei Reihen); mehr
  angeheftete Programme stehen unter „Alle Programme“. Die Fensterliste
  zeigt wieder drei Zeilen. Der Hub ist 24 px niedriger (568 statt 592),
  weil die linke Spalte jetzt genau so hoch ist wie drei Fensterzeilen.
  Inhalt der Karte unverändert; auf voller Breite wirkt sie ruhig, eine
  zweite Angabe rechts (Zahl der Aktualisierungen) hätte die Zeile darunter
  nur wiederholt, deshalb nicht. Tab nach Lesereihenfolge: Kacheln,
  Store-Karte, „Alle Programme ›“, Fenster, „Alle anzeigen ›“,
  Einstellungen, „Tastenkürzel ›“, „Alle Einstellungen ›“ (die Verweise
  einer Überschrift folgen dem Inhalt ihres Abschnitts, wie bisher). Pfeil
  nach unten von einer Kachel führt auf die Karte.
- **Passwortdialog:** Titel nennt die Aktion („Minen installieren“,
  „Minen entfernen“, „3 Programme installieren“, „Aktualisierungen
  installieren“, „Nach Aktualisierungen suchen“; fremde Aktionen
  „Passwort erforderlich“). Darunter „Zum Installieren ist das Passwort
  eines Administrators nötig.“ und „Paket: gnome-mines“ bzw. „Pakete: …“.
  Anzeigename aus `niwoe-catalog` (Workspace-Crate nur mit std, im Agenten
  neu als Abhängigkeit; nötig für den deutschen Namen). **Befund in der
  VM:** polkitd reicht die Details von `niwoe-pkgd` (`packages`, `count`)
  nicht an den Agenten weiter, nur `polkit.caller-pid` und
  `polkit.subject-pid`. Der Agent liest die Namen deshalb aus der Meldung,
  die polkitd aus der `.policy` füllt; ein Test hält die Sätze gleich mit
  der Datei. Passt die Meldung nicht, steht sie unverändert unter
  „Programme installieren“.
- **`.policy`:** „Zum Installieren von $(packages) ist das Passwort eines
  Administrators nötig.“, „Zum Entfernen von $(packages) samt allem, was
  nur dafür gebraucht wurde, ist …“ (englisch entsprechend). Passt für ein
  und mehrere Pakete.
- **Fehler gefunden und behoben (`3bd3e04`):** Startete der Aufruf des
  Stores `niwoe-pkgd` erst (D-Bus-Aktivierung, der Dienst beendet sich nach
  60 s Leerlauf), hielt die Shell das NameOwnerChanged dieses Starts für
  das Ende des Dienstes: „Der Paketdienst hat sich unerwartet beendet“,
  obwohl Installieren und Entfernen gelangen, und der Store las die Pakete
  nicht neu (Minen weiter mit „Installieren“). Zweimal in der VM gesehen,
  nach dem Fix in beiden Richtungen nicht mehr (jeweils mit beendetem
  Dienst gestartet).

**In der VM gesehen** (1920×1080, hell, Release-Build aus dem
Void-Container, `.policy` nach `/usr/share/polkit-1/actions/` kopiert,
vorige Fassungen als `*.vor-store3`; Bilder flüchtig unter
`/tmp/claude-1000/s/463468236157/scratchpad/store3/vm/`): Hub mit Karte
unter den Kacheln (0 Fenster), Karte unter dem Zeiger und mit Tab, Store
per Enter auf der Karte und per Klick, Karte mit „1 Aktualisierung
bereit“. gnome-mines installiert: Dialog „Minen installieren“ mit „Paket:
gnome-mines“, Passwort, „Installiert. Es steht jetzt auch im Hub …“;
wieder entfernt: Dialog „Minen entfernen“, „Entfernt.“. Kernel-Update
nicht installiert. **Nur offscreen:** Hub mit 3 und 5 Fenstern, dunkler
Modus, Dialog für 3 Pakete, Aktualisierungen und pkexec
(`store3/offscreen/`, `store3/polkit/`).
**Aufgefallen, offen:** Hinter dem Passwortdialog ist auf dem Store im
hellen Modus Text schwach zu erkennen (deckendes Glas nicht ganz
deckend); unverändert seit der ersten Runde, nicht angefasst.

### Passwortdialog deckend (21.12.2026, erledigt)

**Ursache:** Die Karte nahm die gemeinsame Deckung ohne Unschärfe
(`chrome::SURFACE_ALPHA`, 235 von 255, also 92 %). Ohne Weichzeichner
scheinen 8 % des Fensters dahinter scharf durch: dunkler Text auf hellem
Grund mit etwa 1,2:1 (hell 1,17, dunkel 1,22), im hellen Modus lesbar.
Kein Rechenfehler, kein niri-Blur und keine Layer-Regel beteiligt.
**Behoben:** Neues Token `AuthDialog::cover_alpha` (voll deckend), die Karte
nimmt es statt `glass_alpha(…, Unblurred)`; Kante, Radius und Schatten
bleiben. Tests: Geisterbild hinter der Karte 1:1 in beiden Modi, Inneres
der Karte voll deckend, Texte ≥ 4,5:1. **Kontrast auf der Karte**
(gemessen): dunkel Text 15,25, gedämpft 8,64, Fehler 9,15, Akzent 7,49;
hell Text 17,42, gedämpft 8,88, Fehler 8,56, Akzent 5,55.
**In der VM gesehen** (Release-Build aus dem Void-Container, vorige
Fassung als `niwoe-polkit-agent.vor-polkit-deckend`): dunkel und hell über
den Store (Minen installieren und entfernen, je über der Detailseite mit
Beschreibungstext; am Ende entfernt, Kernel-Update nicht angefasst) und
hell über `pkexec /usr/bin/true` aus kitty (Titel
„Passwort erforderlich“, Ergebnis 0). Die Karte ist in beiden Modi eine
einzige Farbe (genau `surface`); im alten Bild waren es an derselben
Stelle 41 Töne. Nebenbefund: Installieren fragt nach einer Bestätigung
fünf Minuten lang nicht erneut (`auth_admin_keep`, so gewollt), Entfernen
fragt immer. Modus am Ende wie vorgefunden (dunkel).

## Store, zweite Runde (21.12.2026)

- **Einstieg im Hub:** Karte „Store“ unten in der Spalte „Offene Fenster“
  (Variante V3), Höhe 72, Glas-Kissen mit Tüten-Symbol, Titel, Zeile
  „Neue Programme entdecken“ bzw. „N Aktualisierungen bereit“, Pfeil. Die
  Fensterliste zeigt dafür 2 statt 3 Zeilen. Tab: Kacheln, Alle Programme,
  Fenster, Alle Fenster, Store, Einstellungen. Verworfen: V1 Kachel neben
  den angehefteten Programmen (vermischt Store und Programme), V2 Band unter
  dem Hub (Hub 88 px höher, Pille wirkt wie Werbung). Bilder aller drei
  Varianten in beiden Modi (Scratchpad, flüchtig):
  `/tmp/claude-1000/s/463468236157/scratchpad/store2/einstieg/`
  (`v1-kachel-*`, `v2-band-*`, `v3-karte-*`, `*-bild.png` auf dem
  Hintergrund).
- **Passwortdialog:** ohne Block „Befehl/Aktion“, für alle Aktionen. Bleibt:
  Titel, „Anmelden als …“, die Nachricht von polkit (mit Paketnamen),
  Passwort, Fehlerzeile. Ohne Nachricht: „Für diese Änderung am System ist
  das Passwort eines Administrators nötig.“
- **Katalogdaten:** `niwoe_catalog::extra` lädt `details.tsv` und `icons/`
  aus `/usr/share/niwoe/catalog/` (oder `NIWOE_CATALOG_DIR`) im
  Hintergrund-Scan. Grenzen: Datei 8 MiB, Text 1200 Zeichen, 24 Absätze,
  Steuerzeichen raus, nur http(s)-Webseiten. Symbole werden erst beim
  Zeigen gerastert (eigener Faden), höchstens 384 im Speicher.
- **Nur deutsche Texte:** Eine englische Langbeschreibung wird nicht
  gezeigt (lieber keine als eine englische); die englische Kurzzeile
  „Aus dem Paket: …“ ist weg. In der VM: 59 deutsch, 38 englisch (nicht
  gezeigt), 18 ohne.
- **Programmseite:** Kopf (Symbol, Name, Kurztext, „signiert“, Hauptknopf
  44 px hoch), links „Beschreibung“ (hat Vorrang) und „Mehr aus
  <Kategorie>“, rechts Fakten (Version, Größe/Belegt, Lizenz, Kategorie,
  Paket, Bringt mit) und „Webseite des Projekts ›“.
- **Aktualisierungen:** Tafel „Updates“ des Entwurfs. Kopf mit Zahl und
  Zeit, „Jetzt prüfen“, „Alle aktualisieren“; „Wird aktualisiert“ mit dem
  Paket, an dem der Dienst arbeitet; die anderen unter „Warten“. Der
  Prozentwert gilt für den ganzen Lauf, der Dienst meldet keinen
  Fortschritt je Paket. Store-Aufträge erscheinen als „Wird installiert“
  bzw. „Wird entfernt“ und danach als Ergebnis. „Jetzt prüfen“ nimmt das
  alte Ergebnis weg. Nach einem Update von `niwoe-pkgd` (und den anderen
  Teilen außerhalb der Sitzung) kein „Abmelden nötig“ mehr.
- **Namen nicht halbfett:** Im Repo gibt es nur eine Schriftstärke
  (Punkt 12 „Zweite Inter-Stärke“ offen); keine Schrift ergänzt.

**In der VM gesehen** (Release-Build aus dem Void-Container, voller Katalog
des Katalog-Agenten unter `/usr/share/niwoe/catalog/`, Bilder unter
`/tmp/claude-1000/s/463468236157/scratchpad/store2/vm/`): Karte im Hub,
Store per Klick, Symbole in Listen, Raster und Hub-Suche, GIMP ohne
Beschreibung (englisch), Inkscape und Minen mit deutschem Text,
gnome-mines installiert (Dialog nur mit Passwort, Nachricht mit
„gnome-mines“) und wieder entfernt, Ergebnis beider Aufträge auf der Seite
„Aktualisierungen“, „Jetzt prüfen“, Protokoll. Das Kernel-Update wurde
nicht installiert.
**Nicht gesehen:** „Wird installiert/entfernt“ und „Wird aktualisiert“
mit Balken live (die Aufträge waren in unter 2 s fertig; nur offscreen),
der dunkle Modus in der VM (nur offscreen), echte Hardware.
**Aufgefallen:** Das HandBrake-Symbol (SVG mit eingebettetem PNG) wirkt
blass; der Test `control::tests::only_one_shell_holds_the_socket_lock`
schlug lokal einmal fehl und lief danach zweimal durch (alt, unabhängig).

## Store „Programme“: Plan (21.12.2026)

Freigabe des Nutzers nach der Abnahme von Phase 5. Vorlage: Entwurf „NIWOE
Store im Hub“ (`~/Projekte/niwoe-entwuerfe/store/`).

**Datenquelle (geprüft in der VM, 21.12.2026).** Void hat keine
AppStream-Katalogdaten: `AppStream`/`appstream-glib` sind nur die Werkzeuge,
`appstream-data` o. ä. gibt es nicht, `/usr/share/swcatalog` fehlt. Die
Dateilisten nicht installierter Pakete stehen nicht in den Repodaten
(`xbps-query -R -f` lädt sie je Paket aus dem Netz). Gemessen ohne Root:
`xbps-query -Rs ""` 0,15 s (alle 14 846 Pakete mit Version und
Kurzbeschreibung, installierte mit `[*]`), `xbps-query -o
'/usr/share/applications/*.desktop'` 0,6 s (welches Paket welche
.desktop-Datei liefert), `xbps-query -R --show <paket>` und `xbps-install -n
<paket>` je 0,1 s (Größe, Lizenz, Webseite, Quelle; nachzuziehende Pakete
und Download), `xbps-query -L` (Quellen mit „RSA signed“). Die Repodaten
direkt zu lesen bräuchte zstd, tar und einen plist-Leser (neue
Abhängigkeiten) und ist nicht schneller als xbps selbst.

Daraus:

- **Katalog `niwoe-catalog`** (neues Crate ohne Abhängigkeiten): eine
  gepflegte Liste `katalog.tsv` mit Paketname, Kategorie, deutschem
  Anzeigenamen, deutscher Kurzbeschreibung und den Marken „empfohlen“ und
  „beliebt“. Rund 110 bekannte Programme aus den offiziellen Void-Repos,
  jeder Name in der VM gegen `xbps-query -Rs` geprüft. Dazu die Parser für
  die xbps-Ausgaben (getestet). „Programme“ sind die Katalogeinträge plus
  jedes installierte Paket, das eine sichtbare .desktop-Datei liefert
  (Name, Symbol und Kategorie dann aus der .desktop-Datei).
- **Grenze jetzt/`niwoe-os`:** Der Katalog ist in die Shell eingebaut und
  von Hand gepflegt. Ein größerer, erzeugter Katalog (alle Repo-Pakete mit
  .desktop-Datei, Symbole, Bildschirmfotos, Beschreibungen) gehört nach
  `niwoe-os` (Bau-Werkzeug über das Repo) und ersetzt dann die Datei.
- **Ereignisgesteuert:** Die xbps-Abfragen laufen auf einem Arbeitsthread,
  wenn der Store geöffnet wird und nach jedem eigenen Auftrag; das Ergebnis
  bleibt im Speicher, der Zeichenpfad liest nur. Details einer Detailseite
  werden beim Öffnen einmal geholt und gemerkt.
- **Symbole:** installierte Programme mit dem Symbol ihrer .desktop-Datei
  aus dem Icon-Theme, alle anderen mit der Buchstaben-Kachel des Entwurfs.
- **Installieren/Entfernen** nur über `niwoe-pkgd` (`Install`, `Remove`,
  Signale, Fehlercodes, polkit). Die Auftragsverfolgung in `updates/` wird
  dafür um die Art des Auftrags erweitert, nicht verdoppelt.
- **Aktualisierungen** ziehen als Unterseite in den Store; die Seite
  „Updates“ verschwindet aus den Einstellungen, ihr Aufbau wird
  wiederverwendet. Hub-Suche „update“ führt dorthin.
- **Bausteine** für Liste, Raster, Seitenweise und Suche allgemein
  (`collection`), damit der spätere Dateidialog sie nutzt.

Annahmen (gebaut, vom Nutzer zu bestätigen):

1. Die Store-Suche findet nur Programme (Katalog + installierte mit
   .desktop-Datei), keine beliebigen Pakete wie Bibliotheken.
2. Der Hub bekommt neben „Alle Programme ›“ einen Verweis „Store ›“.
3. Keine Bildschirmfotos auf der Detailseite (keine Daten; Nichtverfügbares
   wird nicht gezeigt). Die Beschreibung ist die englische Kurzbeschreibung
   des Pakets unter dem deutschen Katalogtext.
4. Entfernen nimmt mit `xbps-remove -R` auch nicht mehr gebrauchte
   Abhängigkeiten mit (so baut es der Dienst); die Schutzliste gilt.

## Store „Programme“: gebaut (21.12.2026)

Commits `c97a565` bis `f58cad4` (davor `31d277c`, `5863448`). CI grün.

**Gebaut:**

- Zweiter Bereich der breiten Hub-Karte neben den Einstellungen
  (`store.rs`, `store/`, `store_view.rs`, `store_view/`,
  `wayland/state/store.rs`). Eigene Seitenleiste: PROGRAMME (Entdecken,
  Installiert, Aktualisierungen mit Zahl), KATEGORIEN (acht), unten die
  Quellenzeile aus `xbps-query -L` („Quelle: Void-Paketquellen, signiert“).
- Entdecken: vier Kacheln „Empfohlen“, darunter „Beliebt“ in zwei Spalten.
  Installiert, Kategorien und Suche: Zeilen in zwei Spalten, seitenweise.
- Detailseite: Kachel, Name, Kurztext, Quelle mit „signiert“ (Schild) oder
  „nicht signiert“ (Warnung), Installieren/Öffnen/Entfernen/Abbrechen,
  Download-Größe, Fortschritt mit Phase, Ergebnis- und Fehlertext aus
  `updates::text::error_message`, Fakten (Version, Belegt, Lizenz,
  Kategorie), Beschreibung, Paket, nachgezogene Pakete, „Webseite des
  Projekts ›“ (`xdg-open`, nur http/https). Die Seitenleiste markiert die
  Kategorie des Programms.
- Aufträge nur über `niwoe-pkgd` (`Install`, `Remove`): `updates.rs` kennt
  jetzt die Art des Auftrags (`Job`), ein Store-Auftrag lässt die
  Update-Liste stehen. Während einer Prüfung auf Updates wartet
  „Installieren“ (der Dienst macht eins nach dem anderen).
- „Aktualisierungen“ ist die bisherige Seite „Updates“, umgezogen; der
  Eintrag in den Einstellungen ist weg (15 statt 16 Seiten).
- Hub: „Store ›“ neben „Alle Programme ›“ (Tab-Reihenfolge davor). Suche:
  Gruppe „Im Store“ mit bis zu drei nicht installierten Programmen und
  „Installieren“ auf der Zeile, danach „Alle Treffer im Store“; „update“,
  „aktualis…“, „upgrade“, „paket“, „wartung“ führen zu Aktualisierungen.
  Die Pakete liest der Hub beim ersten Tastendruck einer Suche (höchstens
  alle 5 min neu).
- Tastatur wie in den Einstellungen: Tippen sucht im Store, Tab/Pfeile
  laufen über Seitenleiste und Seite, Enter löst aus, Esc schließt erst
  die Detailseite, dann leert es die Suche, dann geht es zum Hub. F8 setzt
  den Fokus in die Seitenleiste.
- Neue allgemeine Teile: `niwoe-ui::widget::collection` (Zeile, Kachel,
  Pillen, Fortschritt, Raster, Blättern, Text-Verweis), Store-Symbole,
  `glass_kit::page_head` mit Platzhalter, `draw_widget_page`.

**In der VM gesehen** (1920×1080, hell, Release-Build aus dem
Void-Container, Bilder unter dem Scratchpad `store/vm-*.png`):
Store über „Store ›“ geöffnet, echte Daten (Firefox und Papers mit Symbol
und „Installiert“), Spiele → Minen → Detail mit 48.1_1, 2,5 MB, GPL,
„Void-Paketquellen, signiert“, 612 kB Download, 2 nachgezogene Pakete.
„Installieren“ → polkit-Dialog (`org.niwoe.packages.install`) → Passwort
→ in ~1,5 s „Installiert. Es steht jetzt auch im Hub …“, Symbol erscheint,
Öffnen/Entfernen. Hub-Suche „minen“: vorher unter „Im Store“, danach unter
„Programme“; Enter startet gnome-mines. „Entfernen“ → polkit
(`org.niwoe.packages.remove`, Text „samt allem, was nur sie brauchten“) →
„Entfernt.“, `xbps-query` bestätigt. Aktualisierungen im Store zeigt
`linux6.18` (nicht installiert), Hub-Suche „update“ → Enter öffnet die
Seite. Tab-Fokus in der Seitenleiste gesehen.

**In der VM gefunden und behoben:** Nach einem Auftrag fehlten auf der
Detailseite Größe, Lizenz und Quelle (Details wurden beim Neulesen verworfen
und nicht neu geholt). Ein Installieren direkt nach dem ersten Öffnen kam
als „busy“ zurück (der Store prüft beim ersten Besuch auf Updates).

**Nicht gesehen:** dunkler Modus in der VM (nur offscreen), echte
Hardware, Abbrechen eines laufenden Store-Auftrags, ein geschütztes Paket
entfernen (`protected`), ein Programm ohne Desktop-Eintrag, sehr lange
Listen über mehrere Seiten mit der Maus, der Hub-Knopf „Installieren“
während einer Prüfung. Einmal ging in der VM der Hub während fünf
Tab-Drücken zu; nicht nachgestellt (Zeiger stand am Rand, vielleicht der
Nutzer).

**Abweichungen vom Entwurf:**

1. (Erledigt in der zweiten Runde: „Aktualisierungen“ ist jetzt die Tafel
   des Entwurfs.)
2. Keine Bildschirmfotos (Annahme 3).
3. Hub-Suche: kein „Strg+Enter installiert“; Enter öffnet die Seite, die
   Pille „Installieren“ auf der Zeile installiert per Klick.
4. Die Store-Hilfe „Alle Treffer im Store ›“ ist eine Zeile der Gruppe statt
   eines Verweises in der Fußzeile.

**Offen für den Nutzer:** Annahmen 1–4 oben; ob die neue
Aktualisierungen-Tafel gebaut werden soll; ob „Store ›“ im Hub bleibt.

**Neu gesehen bei A/B, offen:** (Erledigt in der zweiten Runde: Aufträge
anderer Programme auf der Seite, altes Ergebnis nach „Jetzt prüfen“,
„Abmelden“ nach `niwoe-pkgd`.) Der Dienst
reicht `HTTP_PROXY` nicht an xbps weiter (niwoe-os); eine angefangene
`.part`-Datei bleibt nach Abbruch im Cache; `linux6.18` 6.18.70 ist in der
VM offen.

**D. Danach anhalten:** Ergebnis melden und auf die Abnahme von Phase 5
warten. Erst dann der Store.

### Homepage (Stand 20.12.2026)

- Lokal: `/home/eduard/Projekte/niwoe-homepage`, statische Seite deutsch
  und englisch, vom Nutzer abgenommen („passt, sieht gut aus“), mit
  Abschnitt „Warum Void Linux“. Lizenz wie die Shell (GPL-3.0-or-later).
  Das Hintergrundbild mit dem Kompass bleibt (Entscheidung des Nutzers).
- GitHub: `quompacc/niwoe`, **privat und leer**, als `origin` eingetragen,
  nichts gepusht. Spätere Adresse: `quompacc.github.io/niwoe/`.
- Vor der Veröffentlichung (Liste in `README.md` und `BILDER.md` dort):
  sieben Bilder mit neutralem Demo-Benutzer neu aufnehmen (zeigen den
  Benutzernamen der VM bzw. den Prozessor des Rechners), Git-Geschichte
  neu beginnen (alte Bilder stecken darin), absolute Adressen eintragen,
  `noindex` entfernen, `404.html` an den Unterpfad anpassen, ohne
  JavaScript prüfen (Bilder unter der ersten Ansicht blieben im Test leer),
  README der Shell aktualisieren („Status: Phase 0“).
- **Pushen, öffentlich schalten und Pages einschalten nur nach erneuter
  Rückfrage beim Nutzer.**
- **Stand 21.12.2026** (lokale Commits `063e630`..`ebc49e8`, nichts
  gepusht): neue Wortmarke als SVG in Kopf, Fuß und 404-Seite (Farben je
  Modus), Favicon = Zeichen „OE“ in der 16-px-Zeichnung (hell/dunkel nach
  Browser), PNG-Icon und Apple-Touch-Icon = App-Icon, neues
  Open-Graph-Bild. **Alle neun Bildschirmfotos neu und sauber**, mit einem
  vorübergehenden Benutzer `demo` (Prompt ohne Rechnernamen, Hub beim
  Suchen, weil die Startansicht den Prozessor des Wirts zeigt); dafür lief
  eine zweite greetd-Instanz auf VT 7 als runit-Dienst, die Sitzung von
  eduard blieb unberührt. `demo` und der Dienst sind wieder gelöscht.
  Fahrplan nachgeführt (Update-Dienst samt Sicherheitsprüfung in der VM,
  Snapshot ohne Btrfs ungeprüft; eigenes Paket aus dem signierten
  Test-Repo in der VM; neue Marke erledigt). Ohne JavaScript: alle Bilder
  werden geladen, alle Abschnitte sichtbar; die leeren Bildrahmen in
  Headless-Aufnahmen sind ein Effekt des Aufnahmezeitpunkts (mit und ohne
  JavaScript gleich), kein Fehler der Seite. Seitengewicht: Grundlast
  (HTML, CSS, JS, Schrift, Icon) 104 KB unkomprimiert, Bilder in AVIF
  152 KB (1600 px) bzw. 65 KB (800 px). Offen vor der Veröffentlichung:
  Git-Geschichte neu beginnen (alte Bilder), Adresse, `noindex`, absolute
  Adressen, `404.html`-Links, README der Shell.

## Reihenfolge ab jetzt (Entscheidung des Nutzers, 20.12.2026)

„Der Hardware-Test geschieht als Installation auf dem Arbeitsrechner des
Nutzers. Davor müssen der grafische Paketmanager (Store ‚Programme‘ im
Hub) gebaut und der Calamares-Installer samt dem Übrigen aus niwoe-os
fertig sein.“ Daraus folgt die Reihenfolge:

1. Reste (siehe unten; dazu das Bildschirmfoto-Werkzeug, das in einem
   eigenen Zweig gebaut wird, und die Abnahme mit echten Programmen).
2. Phase 5: Update-Dienst. **Der Nutzer hat am 20.12.2026 Phase 5
   freigegeben („ja, mach die Abnahme und danach Phase 5“).** Die Abnahme
   ist gemacht (unten). **Teil 1, der Update-Dienst `niwoe-pkgd` mit
   der Seite „Updates“, ist gebaut und in der VM mit einem vollen
   Systemupdate über die Oberfläche geprüft** (unten, „Volles Update in der
   VM“). Die Befunde der Sicherheitsprüfung (darunter H1) sind behoben
   und im Container geprüft, **in der VM noch nicht**. Teil 2, Pakete und
   signiertes Repo, ist gebaut und im Container geprüft. **Phase 5 ist vom
   Nutzer noch nicht abgenommen; der Store beginnt erst nach seiner
   Freigabe** (Regel 8).
3. Store „Programme“ im Hub (Entwurf abgenommen, siehe unten).
4. Eigener Dateidialog (Entscheidung des Nutzers, 20.12.2026: die
   Dateidialoge der Programme „machen unsere ganze Arbeit kaputt“):
   eigenes Portal-Backend, Arbeitsname `xdg-desktop-portal-niwoe`, mit
   FileChooser in unserer Designsprache; Entwurf zur Abnahme vor dem Bau;
   nutzt die Listen-, Raster- und Such-Bausteine des Stores. Grundlage:
   „Dateidialoge: woher sie kommen“ und „Systemdialoge und Integration –
   Bestandsaufnahme“ unten. Der Nutzer dazu: „Denk an alles. Nicht nur der
   Dateidialog ist wichtig. Auch z. B. die Autozuweisung, welches Tool für
   welche Dateien zuständig ist.“
5. `niwoe-os` mit Calamares-Installer: ISO, Paketauswahl, signiertes Repo
   (Prüfliste „Einsatzfertiges System“ unten).
6. Installation auf dem Arbeitsrechner als Hardware-Test (Prüfungen unter
   „Pflicht: Bildschirme wachen zuverlässig auf“ und „Was nur echte
   Hardware zeigt“ in `login-und-boot.md`).

## Phase 5, Teil 1: Update-Dienst (20.12.2026)

Beschreibung, Rechte, Bedrohungsmodell und Snapshot: `update-dienst.md`.

- `niwoe-pkgd` (neues Crate): eigener Prozess als root, D-Bus-Aktivierung
  auf dem Systembus, Ende nach 60 s Leerlauf. Schnittstelle
  `org.niwoe.Packages1` mit `CheckUpdates`, `InstallUpdates`, `Install`,
  `Remove`, `Cancel`, `GetState`, `SnapshotSupport`; Signale `Phase`,
  `Progress`, `Log`, `Finished` (`a8501a7`, `7ba9948`).
- polkit: `refresh` ohne Passwort für die aktive lokale Sitzung, `update`,
  `install`, `remove` mit `auth_admin_keep`; Subjekt ist der Busname.
  Dateien in `system/pkgd/` (`4614c4f`).
- Snapshot vor jeder Änderung, wenn `/` Btrfs ist:
  `/.snapshots/niwoe-JJJJMMTT-HHMMSS-<grund>`, schreibgeschützt, die
  letzten 5 bleiben, mindestens 1 GiB frei. Fehlschlag = kein Update. Ohne
  Btrfs läuft das Update, die Seite sagt „Kein Snapshot möglich“.
- Seite „Updates“ in den Einstellungen: „Jetzt prüfen“, „Alle
  aktualisieren“, „Abbrechen“ (nur vor dem Entpacken), Phase mit
  Fortschrittsbalken, aufklappbares Protokoll, Ergebnis mit Snapshot-Name,
  eigene Zeile „Neustart nötig“, Fehler als deutsche Sätze. Ohne Dienst
  bleibt die alte Nur-Anzeige (`bc6b507`). Nach einem Neustart-Update
  liest die Shell den Marker neu, die Kachel „Neu starten“ wird markiert.

### Nachweise

- **Gebaut und unit-getestet:** 44 Tests im Dienst (Namen, Parser mit in
  der VM aufgezeichneten xbps-Ausgaben, Zustandsmaschine, Snapshot-Namen
  und Aufräumen, Runner, Marker), 10 Tests für den Client und die Texte,
  2 für die Seite in 9 Zuständen, beiden Modi und zwei Größen.
- **Offscreen angesehen** (dunkel/hell, 1200×820 und 1040×700):
  `/tmp/claude-1000/s/638605955287/scratchpad/phase5/preview/`.
- **In der VM über den Systembus geprüft** (ssh, mit einer
  vorübergehenden polkit-Regel für `eduard`, danach entfernt): Aktivierung;
  Suchen (0,8 s); `sl` installiert und wieder entfernt; **echtes Update nur
  von `cairo`** (1.18.4_2 → 1.18.6_1) mit vollständigen Signalen und ohne
  Marker; Abbruch während des Synchronisierens (nichts installiert);
  belegte xbps-Sperre → `locked`; zweiter Auftrag → `busy`; ohne Regel
  über ssh → `not-authorized`; ungültige Namen (`-y`, `sl;id`) →
  `InvalidArgs`; Dienst endet nach 60 s Leerlauf.
- **Nur auf einem Loop-Image** (Btrfs, 512 MB, in der VM): echte
  Snapshots per ioctl, schreibgeschützt, Aufräumen auf 5, Zusatz `-2`,
  fremder Snapshot bleibt. `/` der VM ist ext4.
- **Nicht gesehen:** die Seite in der VM und der polkit-Dialog beim Klick
  auf „Alle aktualisieren“. Die Sitzung des Nutzers war während der ganzen
  Prüfung gesperrt (Leerlaufsperre 13:00); entsperren hätte sein Passwort
  gebraucht. Ebenfalls nicht geprüft: ein Update mit Snapshot auf echtem
  Btrfs-`/`, ein Kernel-Update mit Marker (nur Unit-Test), ein
  Selbst-Update von xbps (nur Unit-Test mit nachgebauter Ausgabe), ein
  echter Konfigurationsfehler (nur Unit-Test).
- **Volles Systemupdate:** am 20.12.2026 nach Freigabe des Nutzers über
  die Oberfläche ausgeführt (nächster Abschnitt).

### Sicherheitsprüfung des Update-Dienstes (20.12.2026)

Eine unabhängige Prüfung fand einen hohen Befund (H1), fünf mittlere, acht
niedrige und sieben Hinweise. Alle sind bestätigt und behoben oder
dokumentiert; Einzelheiten in `docs/update-dienst.md` und `docs/pakete.md`.

- **H1:** xbps puffert seine Ausgabe an der Pipe, der Dienst hielt die
  Installation deshalb für abbrechbar (beim vollen Update in der VM live
  gesehen). Jetzt lädt der Dienst die Pakete zuerst mit `xbps-fetch`
  (abbrechbar); die Transaktion läuft danach ohne Abbruch und ohne
  Zeitgrenze. Entfernen ist nie abbrechbar.
- Die Ausgabe von xbps geht in Dateien unter `/var/log/niwoe-pkgd`; stirbt
  der Dienst, läuft xbps zu Ende. Unkonfigurierte Pakete werden vor jedem
  Auftrag repariert.
- Schutzliste gegen den Plan des Trockenlaufs (Code `protected`); polkit
  zeigt die Paketnamen; Entfernen fragt jedes Mal (`auth_admin`).
- `/.snapshots` ist 0700; der neue Snapshot wird nie gelöscht.
- Die Shell nimmt Signale nur vom eindeutigen Busnamen des Dienstes.
- Container-Abbilder sind per Digest festgelegt (`packaging/images.lock`);
  `sign.sh` prüft nach dem Signieren auf dem Host (`packaging/test-sign.sh`).
- `niwoe-pkgd` wird als Paket gebaut und steckt in `niwoe-desktop`.

**Nachweis:** gebaut, Tests grün, im Container geprüft (verify 53/53, echtes
xbps), **am 21.12.2026 in der VM gesehen** (nächster Abschnitt).
Offen: Alter der Repo-Daten, Härtung mit Capabilities, Btrfs-`/`, Proxy.

### Sicherheitsfixes in der VM nachgeprüft (21.12.2026)

Bilder: `/tmp/claude-1000/s/463468236157/scratchpad/vm/img/`. Prüfungen
über die Oberfläche (QMP-Maus und -Tastatur, Bilder über VNC) und über
ssh. Für die ssh-Aufrufe lag vorübergehend eine polkit-Regel
`/etc/polkit-1/rules.d/49-niwoe-pkgd-test.rules` (nur `eduard`, nur nicht
lokal oder nicht aktiv) in der VM; danach entfernt, ssh bekommt wieder
„Access denied“. Für den Abbruch beim Laden war der Eingang der VM kurz
auf 20 Mbit/s gedrosselt (`tc`, danach entfernt).

1. **Eingespielt:** Dienst, Shell und Policy aus `5945146` (alte Fassungen
   `*.vor-sicherheit`), `ReloadConfig`. Später den Dienst durch das Paket
   ersetzt (Punkt 11). — gesehen.
2. **Abbruch nur beim Laden** — gesehen. Seite „Updates“ mit echten
   offenen Updates (6, darunter `linux6.18` 6.18.70_1): „Alle
   aktualisieren“, polkit-Dialog, Passwort; „Wird geladen … linux6.18 ·
   13 %“ mit aktivem „Abbrechen“ (`05-downloading.png`), Klick → Ergebnis
   „Abgebrochen. Die Pakete wurden nicht aktualisiert.“
   (`07-cancelled.png`), alle sechs Pakete unverändert. Signale:
   `downloading true` → `Finished(false, "cancelled")` → `idle`. Zurück
   bleibt eine angefangene `linux6.18-6.18.70_1.x86_64.xbps.part` (5 MB)
   im Cache. **Kein Abbruch ab der Transaktion** — über den Bus geprüft:
   `Cancel()` während `xbps-reconfigure` (Phase `reconfiguring`, `false`)
   und während `xbps-install -y` (Phase `unpacking`, `false`) gibt beide
   Male `false`, die Pakete (`libpoppler`, `poppler-glib`) wurden fertig
   installiert. Die Seite im Zustand „Entpacken“ mit gesperrtem Knopf ist
   in der VM nicht abgebildet (Transaktion kleiner Pakete unter 1 s), nur
   offscreen.
3. **`kill -9` während der Transaktion** — geprüft: Update von `ngtcp2`
   über den Bus, `kill -9` des Dienstes, sobald `xbps-install -y` lief.
   xbps lief zu Ende (0,16 s), `xbps.out` wuchs danach von 0 auf 765 Byte,
   `ngtcp2` 1.27.0_1 `ii`, `xbps-pkgdb -a` ohne Befund. **Reparatur vor dem
   nächsten Auftrag** — geprüft: `libmd4c` mit `xbps-install -U` nur
   entpackt (`uu`); `CheckUpdates` listete es mit Aktion `configure`; der
   nächste Auftrag lief zuerst `xbps-reconfigure -a` (Phase
   `reconfiguring`), danach `libmd4c` `ii`.
4. **polkit-Dialog mit Namen** — gesehen: „Zum Installieren von 1
   Programm(en) … nötig: sl“ (`11-polkit-install-sl.png`), „Zum Entfernen
   … nötig: cowsay“ und „… figlet“ (`13-`, `14-probe-*-crop.png`), dunkel
   und **hell** (`16-polkit-remove-light.png`, danach zurück auf dunkel).
   **Reichweite von `auth_admin_keep` belegt:** Ein Prozess mit einer
   Busverbindung (Testprogramm, im Sitzungskontext über niri gestartet)
   rief `Install(cowsay)` (Dialog), dann `Install(figlet)` (kein Dialog,
   Antwort nach 2 ms), dann `Remove(cowsay)` und `Remove(figlet)` (je ein
   Dialog). Ein neuer Prozess eine Minute nach einer Bestätigung wurde
   erneut gefragt; „keep“ gilt also je Prozess. Die Shell: Update um
   13:27 mit Dialog, um 13:29 ohne, um 13:33 wieder mit Dialog. Die Aufrufe aus der Sitzung kamen über
   `niri msg action spawn` (`busctl`), denn den Store gibt es noch nicht.
5. **Schutzliste** — geprüft: `Remove(["base-system"])` →
   `protected` mit „base-system, linux, linux-base, linux6.18, runit-void,
   runit, xbps, base-files“ (der Plan von `-R`); `Remove(["niri"])` →
   `protected` „niri“; beide Pakete unverändert.
6. **Gefälschte Signale** — geprüft: Während die Shell auf ihr Update
   wartete (Dialog offen, Busname `:1.460`), schickte `eduard` über ssh
   `Phase("unpacking")`, `Progress`, `Log`, `Finished(true, …, "restart",
   ["gefaelscht"])` und `Phase("idle")`, einmal als Rundsendung und einmal
   direkt an die Shell. Die Seite blieb unverändert
   (`20-`/`21-…forge.png`); danach zeigte sie das echte Ergebnis „1 Paket
   aktualisiert“, keinen Neustart-Hinweis, kein „gefaelscht“.
7. **Leerlauf-Ende** — geprüft: 60,15 s nach dem letzten Aufruf Busname
   frei und Prozess beendet; ein neuer Aufruf startete eine neue Instanz.
8. **Rechte** — geprüft: `/var/log/niwoe-pkgd` 0700 root, `xbps.out` und
   `xbps.err` 0600 root.
9. **Btrfs-`/`** — nicht möglich (ext4), offen bis `niwoe-os`.
10. **Quellen** — geprüft: `xbps-fetch` lud von
    `https://repo-de.voidlinux.org/current`, dem Spiegel aus
    `/etc/xbps.d/00-repository-main.conf` (nicht dem Standard aus
    `/usr/share/xbps.d`). **Proxy nicht geprüft und nicht unterstützt:**
    Der Dienst startet xbps mit fester Umgebung, `HTTP_PROXY` u. ä.
    kommen nicht an. Offen (für `niwoe-os` entscheiden, ob ein Proxy aus
    einer Datei unter `/etc` gelesen werden soll).
11. **Paket aus dem eigenen Repo in der VM** — geprüft für `niwoe-pkgd`:
    `packaging/build.sh` aus `5945146`, signiert mit `sign.sh` und einem
    **Wegwerf-Schlüssel** (der Schlüssel des Nutzers wurde nicht benutzt),
    Repo über einen ssh-Rückkanal als `http://127.0.0.1:8711`; den
    öffentlichen Wegwerf-Schlüssel und `/etc/xbps.d/20-niwoe-test.conf`
    nur für den Test eingetragen, danach samt Repo-Index entfernt.
    `Install(["niwoe-pkgd"])` **über den Dienst selbst**: Signaturprüfung
    im Protokoll, Paket `niwoe-pkgd-0.5.1_1` `ii`, die Handkopien sind
    jetzt Paketdateien, `xbps-pkgdb` ohne Befund, Dienst nach dem Neustart
    aktiv. `xbps-install -n niwoe-desktop` löste ohne Fehler auf (nur die
    vier NIWOE-Pakete neu); `niwoe-shell`, `niwoe-greeter`, `niwoe-boot`
    bewusst **nicht** installiert (sie würden `/usr/bin`, `/etc/niwoe` und
    `/etc/sv/niwoe-greetd` der VM übernehmen).

Kleine Befunde aus dem vollen Update (B):

- **Splash beim Neustart** — Ursache gefunden und behoben (`4b145cd`):
  `/run` ist `noexec` eingehängt, `[ -x /etc/runit/reboot ]` fragt
  `access(2)` und ist dort immer falsch; runit selbst prüft das Bit per
  `stat`. In der VM mit einem Protokoll in Stufe 3 belegt (Datei `0100`,
  trotzdem `plymouthd --mode=shutdown`), danach liest das Skript die
  Rechte mit `stat`. Gesehen: „Wird ausgeschaltet“ vorher,
  „Wird neu gestartet“ nachher (`51-splash-vorher-nachher.png`).
- **Statusmenü erst beim zweiten Klick** — Ursache: Esc aus den
  Einstellungen führt zum Hub; der Hub ist eine Vollbildfläche über der
  Leiste, der Klick auf das Ein/Aus-Symbol schloss nur den Hub. Behoben
  (`1bc15e3`): der Klick schließt den Hub und tut, was der Knopf der
  Leiste tut (Knöpfe, die selbst den Hub öffnen, schließen ihn nur). In
  der VM gesehen (`34-power-from-hub-s.png`).
- **„Alle aktualisieren“ ausgeblendet, wenn alles aktuell ist**
  (`18eceee`); gesehen (`10-polkit-or-run.png`). Gesperrt sichtbar bleibt
  er nur, während eine neue Prüfung über einer Liste mit Updates läuft.
- **Hub-Treffer „Updates“** zeigt jetzt den Kreispfeil der Seitenleiste
  (alle Einstellungsseiten im Hub ihr Seitensymbol, `5945146`); gesehen
  (`02-hub-updates-crop.png`).
- **Parser-Test** liest `update-kernel-glib-recorded.txt` (`5dd48e3`):
  Phasen, ein Übergang, beide Pakete, Neustart nötig, keine der
  dracut-/GRUB-Zeilen gilt als Fehler.
- syslog und `vkpurge` bleiben Punkte für `niwoe-os` (unten unter
  „Weitere Beobachtungen“ und „Kernel-Update und Boot“).

Neu gesehen, nicht behoben:

- Die Seite „Updates“ folgt nur Aufträgen, die die Shell selbst startet;
  Aufträge anderer Programme (ssh, später der Store) zeigt sie erst nach
  „Jetzt prüfen“. Für den Store zu entscheiden.
- Das Ergebnis des letzten Auftrags („Aktualisierung nicht
  abgeschlossen“) bleibt nach einem neuen „Jetzt prüfen“ stehen.
- `niwoe-pkgd` gilt als `niwoe*` und meldet nach seinem eigenen Update
  „Abmelden“; nötig ist das nicht (der Bus startet beim nächsten Aufruf
  die neue Fassung).
- In der VM: Nach dem Schließen einer Vollbildfläche (Hub) unter dem
  stehenden Zeiger kamen Klicks an derselben Stelle ohne Bewegung nicht
  an; mit einer echten Maus fällt das kaum auf (niri schickt `enter` erst
  bei Bewegung). Die Bestätigung im Statusmenü gilt 4 s; QMP-Klicks mit
  Bildschirmfoto dazwischen waren zu langsam (kein Fehler).
- Offene Updates in der VM gelassen: `linux6.18` 6.18.70_1 (der Abbruch
  oben betraf es; für ein Kernel-Update ohne Auftrag kein Neustart).

### Phase 5, Teil 2: Pakete und signiertes Repo (20.12.2026)

Vorlagen unter `packaging/srcpkgs/` (`niwoe-shell`, `niwoe-greeter`,
`niwoe-boot`, `niwoe-pkgd`, Metapaket `niwoe-desktop`), Bau, Signatur und
Prüfung im Void-Container (`docs/pakete.md`). Der private Schlüssel liegt
nur auf dem Rechner des Nutzers, im Repo steht der öffentliche
(`packaging/keys/niwoe-repo.plist`). **Nachweis:** nur im Container; auf
einem laufenden System noch nicht installiert, nichts hochgeladen.

### Volles Update in der VM (20.12.2026)

Bilder: `/tmp/claude-1000/s/638605955287/scratchpad/vollupdate/`. Ablauf
wie ein Nutzer: Sperre gelöst, Hub-Suche „updates“, Seite „Updates“,
„Jetzt prüfen“, „Alle aktualisieren“, polkit-Dialog, Passwort, Lauf,
Statusmenü, „Neu starten“ → „Bestätigen“, Login.

- **Sicherung vorher, VM lief weiter:** `virsh backup-begin` (Push-Modus,
  Plattenkette unverändert) nach `~/VMs/sicherung/niwoe-void.vor-vollupdate.qcow2`
  (6,0 GB, `qemu-img check` ohne Fehler), dazu NVRAM und Domänen-XML.
  Absturzkonsistent (kein Gastagent, kein fsfreeze).
- **Ergebnis:** 2 Pakete, `glib` 2.88.3_3 und `linux6.18` 6.18.69_1.
  Seite: Liste mit Größen und „Neustart nötig“ am Kernel, „Kein Snapshot
  möglich: / liegt auf ext4“ vorher und im Ergebnis, Phasen mit Balken,
  aufklappbares Protokoll (dracut- und GRUB-Ausgabe sichtbar), Ergebnis
  „2 Pakete aktualisiert“ und Zeile „Neustart nötig“. Marker
  `/run/niwoe/restart-required` = „Neuer Kernel installiert“, Punkt am
  Ein/Aus-Symbol der Leiste, Kachel „Neu starten“ markiert mit Zeile
  „Neuer Kernel installiert“. Die Shell blieb bedienbar (Protokoll während
  des Downloads aufgeklappt). Messwerte in `messwerte.md`.
- **Befund H1 live gesehen (nicht ausgelöst):** xbps puffert stdout an der
  Pipe. Die eigenen Zeilen von xbps („[*] Unpacking packages“, „updating
  to“, „configuring“) kamen erst beim Ende von xbps in einem Schwung
  (alle innerhalb 1 ms, 8,5 s nach dem Download). Die Ausgabe von dracut
  und GRUB kam dagegen sofort. Während dracut das Initramfs baute, zeigte
  die Seite „Wird geladen … linux6.18 · 40 %“ und einen aktiven Knopf
  „Abbrechen“ (Bild `13-lauf-dracut-zeigt-laden-ausschnitt.png`); der
  Dienst hielt den Auftrag für abbrechbar. „Abbrechen“ wurde nicht
  gedrückt, `Cancel` nie aufgerufen (im Signalprotokoll belegt).
  `xbps-pkgdb -a` danach ohne Befund, alle Pakete `ii`. Behebung in einem
  eigenen Zweig.
- **Aufgezeichnete Ausgabe** des Laufs (aus den `Log`-Signalen, Wurzel-UUID
  ersetzt, Download-Fortschrittszeilen fehlen, weil der Dienst sie nicht
  weitergibt): `/tmp/claude-1000/s/638605955287/scratchpad/vollupdate/update-kernel-glib-recorded.txt`,
  im Format der Testdaten (`exit=0` am Ende); gehört zum H1-Zweig.
- **Kernel-Update und Boot:** Der Kernel-Hook baute
  `initramfs-6.18.69_1.img` mit dem Plymouth-Modul und dem Thema `niwoe`,
  `50-grub` erzeugte `grub.cfg` neu; `09_niwoe_linux` nimmt den neuen
  Kernel als Eintrag „NIWOE“, Befehlszeile (quiet, splash, Palette) und
  `GRUB_TIMEOUT_STYLE=hidden` blieben. Nach dem Neustart: kein GRUB-Menü,
  Splash, Login nach etwa 11 s, `uname -r` = 6.18.69_1, Marker weg,
  Kachel nicht markiert, „Updates“ zeigt „Alle Pakete sind aktuell“.
  Unsere Boot-Anpassungen haben das Kernel-Update überlebt. Der alte
  Kernel 6.18.68_1 bleibt in `/boot` (Void räumt erst mit `vkpurge` auf;
  Punkt für `niwoe-boot`/`niwoe-os`).
- **Neu gesehen, offen:** Beim Neustart aus dem Statusmenü (elogind
  `Reboot`) zeigte der Splash „Wird ausgeschaltet“ statt „Wird neu
  gestartet“; `login-und-boot.md` beschreibt für den Neustart vom
  20.12. (damals über `reboot`) „Wird neu gestartet“. Die Entscheidung
  trifft `shutdown.d/05-niwoe-splash.sh` über `[ -x /etc/runit/reboot ]`.
  Ursache nicht geklärt; Punkt für das Paket `niwoe-boot`.
- **Rauchtest nach dem Neustart:** Login, Hub, Sperren und Entsperren,
  Bildschirmfoto-Werkzeug, Terminal; keine Warnungen oder Fehler in
  `shell.log` und `polkit.log`; niri nur die bekannten Hinweise
  (`locale1`, vblank).
- **Weitere Beobachtungen:** Der erste Klick auf das Ein/Aus-Symbol der
  Leiste nach dem Schließen der Einstellungen mit Esc öffnet das
  Statusmenü nicht, erst der zweite (mehrfach gesehen, nicht weiter
  untersucht). „Alle aktualisieren“ bleibt sichtbar, aber gesperrt, wenn
  alles aktuell ist (DESIGN: Nicht Verfügbares ausblenden). Der
  Hub-Treffer „Updates“ zeigt ein Sonnensymbol, die Seitenleiste ein
  Kreispfeil. niri führt `spawn` nicht aus, solange die Sitzung gesperrt
  ist (Neustart des polkit-Agenten erst nach dem Entsperren). Das
  Protokoll von `niwoe-pkgd` geht über `vlogger` an syslog; in der VM
  läuft kein syslog, es ist also nicht nachlesbar.
- **polkit-Dialog im Phase-4-Design** (`fc2e328`, `402f9aa`, Regel in
  `DESIGN.md` „Passwortdialog (polkit)“): Offscreen dunkel/hell in vier
  Zuständen (`vollupdate/polkit-offscreen/`), in der VM mit
  `pkexec /usr/bin/true` gesehen (leer, Eingabe, falsches Passwort, Esc;
  `vollupdate/polkit-vorher-nachher.png`). Das volle Update selbst lief
  noch mit dem alten Dialog (`07-polkit-dialog.png`).
- **Nicht geprüft:** „Abbrechen“ nach Beginn des Entpackens (wegen H1
  gestrichen); Update mit Snapshot auf Btrfs-`/`; Selbst-Update von xbps;
  Konfigurationsfehler; der neue polkit-Dialog im hellen Modus in der VM
  (nur offscreen).

### Offen

- Rückkehr zu einem Snapshot über das Bootmenü: gehört zu `niwoe-os`
  (Phase 6). Ort und Name sind so gewählt, dass ein Eintrag daraus erzeugt
  werden kann.
- Paketierung (`packaging/`, eigener Zweig): muss `/usr/libexec/niwoe-pkgd`
  und die drei Dateien aus `system/pkgd/` mitliefern.
- Auswahl einzelner Pakete auf der Seite (der Dienst kann es,
  `InstallUpdates(names)`); jetzt gibt es nur „Alle aktualisieren“.
- Der Store nutzt später `Install`, `Remove`, die Signale und die Texte
  aus `updates/text.rs`; die Seite zieht dann aus den Einstellungen in den
  Store „Aktualisierungen“ um.

### In der VM von Hand (Phase 5)

| Was | Wo | Vorher |
|---|---|---|
| Dienst | `/usr/libexec/niwoe-pkgd` (root, 0755) | gab es nicht |
| D-Bus-Aktivierung | `/usr/share/dbus-1/system-services/org.niwoe.Packages1.service` | gab es nicht |
| Bus-Regeln | `/usr/share/dbus-1/system.d/org.niwoe.Packages1.conf` (danach `ReloadConfig`) | gab es nicht |
| polkit-Aktionen | `/usr/share/polkit-1/actions/org.niwoe.packages.policy` | gab es nicht |
| Shell | `/usr/local/bin/niwoe-shell` | alte Fassung als `niwoe-shell.vor-phase5` |
| Paket `cairo` | 1.18.6_1 (über den Dienst) | 1.18.4_2 |
| Paket `sl` | zweimal installiert und entfernt | nicht installiert, ist es wieder nicht |
| polkit-Testregel | `/etc/polkit-1/rules.d/49-niwoe-pkgd-test.rules` | angelegt und wieder entfernt |
| Btrfs-Loop-Image | `/var/tmp`, eingehängt unter `/mnt/niwoe-btrfs-test` | angelegt und wieder entfernt |
| Pakete `glib`, `linux6.18` | 2.88.3_3, 6.18.69_1 (volles Update über die Seite) | 2.88.3_2, 6.18.68_1 (alter Kernel liegt noch in `/boot`) |
| polkit-Agent | `/usr/local/bin/niwoe-polkit-agent` (neuer Dialog) | alte Fassung als `niwoe-polkit-agent.vor-vollupdate` |
| SysRq aus | `/etc/sysctl.d/90-niwoe-vm-sysrq.conf` (`kernel.sysrq = 0`), wirkt ab Start | stand nach jedem Neustart wieder auf dem Kernel-Standard |
| Sicherung | `~/VMs/sicherung/niwoe-void.vor-vollupdate.qcow2`, `…_VARS.vor-vollupdate.qcow2`, `….vor-vollupdate.xml` (auf dem Host) | – |
| Dienst (21.12.) | `/usr/libexec/niwoe-pkgd` und die drei Dateien aus `system/pkgd/` jetzt aus dem **Paket** `niwoe-pkgd-0.5.1_1` (`5945146`, mit einem Wegwerf-Schlüssel signiert, Schlüssel wieder entfernt) | Handkopie, alte Binärdatei als `niwoe-pkgd.vor-sicherheit` |
| polkit-Aktionen (21.12.) | `org.niwoe.packages.policy` mit Namen, `remove` ohne keep (jetzt Paketdatei) | alte als `org.niwoe.packages.policy.vor-sicherheit` |
| Shell (21.12.) | `/usr/local/bin/niwoe-shell` aus `1bc15e3` | vorige als `niwoe-shell.vor-sicherheit` |
| Splash-Skript (21.12.) | `/etc/runit/shutdown.d/05-niwoe-splash.sh` aus `4b145cd` | vorige als `05-niwoe-splash.sh.vor-sicherheit` (wird nicht gelesen, kein `.sh`) |
| Pakete (21.12.) | `libmd4c` 0.6.0_1, `libpoppler` und `poppler-glib` 26.12.0_1, `ngtcp2` 1.27.0_1, `removed-packages` 0.1.20261219_1 (über den Dienst); `sl`, `cowsay`, `figlet` installiert und wieder entfernt (mit `perl`, `libxcrypt-devel`) | `removed-packages` war kurz auf 0.1.20261127_1 zurückgesetzt; `linux6.18` war kurz gesperrt (`hold`), wieder frei, Update 6.18.70_1 offen |
| Testhilfen (21.12.) | polkit-Testregel, Test-Repo `20-niwoe-test.conf`, Wegwerf-Schlüssel, Stufe-3-Protokoll `04-`/`06-niwoe-debug.sh` | angelegt und wieder entfernt |

## Reste: Hub, Statusmenü, Einstellungen, Boot → Login (20.12.2026)

- Hub: „Alle Programme ›“ und „Alle anzeigen ›“ sind jetzt mit Tab
  erreichbar; die Links folgen ihrem Abschnitt in Lesereihenfolge
  (`7527e83`). In der VM gesehen (Tab, Markierung).
- Statusmenü: Pfeiltasten gehen zum sichtbar benachbarten Element, am Rand
  bleibt der Fokus; Tab bleibt Lesereihenfolge; auf der Lautstärke ändern
  Links/Rechts weiter die Lautstärke (`80d0d4e`). In der VM gesehen.
- Einstellungen: Esc führte nach einem Besuch der Seite „Leiste“ dorthin
  zurück (die Leiste galt als Herkunft). Jetzt führt Esc von jeder Seite
  zum Hub (`664cdd6`). In der VM gesehen. Kein Unit-Test: Die Shell hat
  keinen Zustand, der sich ohne Wayland bauen lässt; geprüft mit echten
  Tasten und Klicks über QMP.
- Hub schloss sich beim schnellen Wechsel Benutzer → Updates: nicht
  nachgestellt (rund 50 Versuche mit Klickabständen 0–400 ms, kurze und
  lange Klicks, Doppelklicks, Tastatur über die Seitenleiste, erster Besuch
  der Updates nach frischem Shell-Start; kein Absturz im Log). Offen.
- Boot → Login: Nach dem Abmelden beginnt der Login in der Grundfarbe des
  Modus des letzten Benutzers statt ~0,5 s im Dunkel (`look.kdl`,
  `a080728`). In der VM nicht gesehen (beide Benutzer dunkel, Abmelden
  nicht erlaubt). Das kurze Bild in niri-Grundfarbe zwischen Plymouth und
  Login liegt an niri und bleibt (Begründung in `login-und-boot.md`).
- Plymouth-Bilder zeichnet jetzt `niwoe_scene::boot_images` aus den Tokens
  (`628c62d`), `generate.sh` ist weg. Beim Neustart in der VM gesehen:
  Splash mit Inter-Wortmarke und Balken, Wortmarke von Plymouth und Login
  bis auf 1 Graustufe gleich, Login mit Breeze-Zeiger (Messwerte in
  `messwerte.md`).

## Bildschirmfoto-Werkzeug neu (Nutzer, 20.12.2026)

„Das Screenshot-Tool von uns ist Mist bzw. hat nicht den richtigen
Funktionsumfang. Ich finde das von GNOME super. Vielleicht können wir den
nachbauen.“ Funktionsumfang nach dem Vorbild von GNOME: Auswahl Bereich,
Bildschirm oder Fenster, Zeiger ein/aus, Foto und Aufnahme, in der
NIWOE-Designsprache. Der Entwurf ist freigegeben („Genau das, was ich
wollte“; privates Artefakt „NIWOE Bildschirmfoto“). Gebaut wird in einem
eigenen Zweig. Video ist freigegeben: `wf-recorder` mit `ffmpeg` aus dem
Void-Repo als neue Laufzeit-Pakete, Ton an/aus schaltbar.

Stand 20.12.2026: gebaut (`d3102a7`) und in der VM abgenommen
(1920×1080, Benutzer eduard angemeldet, dunkel und hell; echte Tasten
und Maus über QMP, Bilder über VNC). In der VM gesehen:

- Druck: eingefrorenes Bild, Schleier, Leiste; Bereich ziehen,
  verschieben, Griffe, Pfeile und Umschalt+Pfeile, Enter speichert unter
  `~/Bilder/Bildschirmfotos/`. Die Datei ist pixelgleich mit dem
  VNC-Bild desselben Bereichs (Farben, Ausrichtung). Die Zwischenablage
  trägt das Bild (in gtk4-demo „Clipboard“ eingefügt).
- Strg+Druck: Bildschirm; Z schaltet den Zeiger ins Bild.
- Alt+Druck: Fensterrahmen genau auf gekachelten und schwebenden
  Fenstern, Tab wechselt; ein Fensterfoto ist pixelgleich mit dem
  Bildschirmausschnitt. niri gibt Lagen nur für schwebende Fenster; die
  gekachelten berechnet das Werkzeug aus Spalten, Lücke und dem Fokusring
  im Bild (`80718d2`). Ohne Fokusring auf einem gekachelten Fenster
  (Fokus auf einem schwebenden) bietet es gekachelte Fenster nur an, wenn
  alle Spalten auf den Bildschirm passen.
- Alt+Druck kommt bei `kernel.sysrq=1` (Void-Vorgabe) nie bei niri an:
  der SysRq-Filter des Kernels schluckt Alt+Druck. In der VM bis zum
  nächsten Neustart mit `sysctl kernel.sysrq=0` geprüft. **Für
  `niwoe-os`: `kernel.sysrq=0` setzen** (oder Alt+Druck umbelegen).
- Video: Bereich und Bildschirm, Ton an/aus; H.264 30 fps, AAC, Ton vom
  Systemausgang (`@DEFAULT_MONITOR@` unter PipeWire-Pulse, Sinuston im
  Video gemessen). Rote Marke zählt, Druck beendet. wf-recorder beendete
  sich mit Damage-Tracking erst beim nächsten Bildwechsel; jetzt `-D -r
  30` (`b63f591`).
- Ohne Shell öffnet Druck das Werkzeug eigenständig (ohne Video),
  Super+Druck niris Werkzeug.
- Sperre: Druck bei laufendem `niwoe-lock` tut nichts (mit einem Prozess
  dieses Namens geprüft). Echtes Sperren bei offenem Werkzeug nicht
  geprüft (ließe sich nur mit dem Passwort des Nutzers lösen).
- Nach dem Foto bleibt der Prozess nur, solange er die Zwischenablage
  anbietet (wie `wl-copy`, ohne Zeitgrenze); kopiert ein anderes
  Programm, endet er. Die Shell wacht ohne Aufnahme nicht auf.
- Benachrichtigungen können jetzt Knöpfe und Bilder (`0e34289`), auch für
  fremde Programme (`notify-send -A`, `image-path`: Knopf meldet
  `ActionInvoked`, Tastatur über Super+N, Tab, Enter). „Öffnen“ und
  „Ordner zeigen“ melden in der VM „Kein Programm zum Öffnen gefunden“,
  weil dort weder Bildbetrachter noch Dateiverwaltung installiert sind.

Laufzeit-Pakete für `niwoe-os`: `wf-recorder` (zieht SDL2, libavdevice6,
libavfilter6, libpostproc6, libswscale6, libvidstab, vmaf, libcddb,
libcdio, libcdio-paranoia, libsndio mit) und `ffmpeg6` (mit `ffplay6`).
Offen: Mikrofon in Videos, gedrehte und skalierte Ausgaben (nur 1:1
gesehen), Vorschaubild für Videos.

## Abnahme mit echten Programmen (Nutzer, 20.12.2026)

„Wir haben bisher nur kitty getestet, keine echten Tools.“ Vor Installer
und Hardware eine Abnahme in der VM mit echten Programmen: Browser,
Dateiverwaltung, GTK- und Qt-Programme, Dialoge (Datei öffnen, polkit),
Vollbild und Video. Dazu gehört die Prüfliste unten.

### Ergebnis (20.12.2026, VM 1920×1080, Benutzer eduard, dunkel und hell)

Nur in der VM gesehen; echte Tasten und Maus über QMP, Bilder über VNC,
Portal-Aufrufe mit `dbus-monitor` belegt. Installierte Programme (offizielles
Void-Repo, bleiben in der VM): firefox, Thunar, loupe, papers, mpv,
FeatherPad, xdg-utils, qbittorrent, qt6-wayland (zusammen 66 Pakete, Platte
4,3 → 5,0 GB). Mit Qt 6 ohne `qt6-wayland` laufen Qt-Programme über
XWayland.

Behoben (je gebaut, in der VM neu geprüft):

- Kacheln „Browser“ und „Dateien“ waren fest chromium und nemo („Programm
  fehlt“); jetzt das installierte Standardprogramm wie Super+B/E (`f1b49ca`).
- Programmnamen in der Sprache des Nutzers (Name[de]), Suche auch über
  Keywords, GenericName und Programmdatei („loupe“, „pdf“); Fenster im Hub
  mit Programmname und Symbol statt roher App-ID, auch bei abweichender
  Groß-/Kleinschreibung (`9409224`).
- Heller Modus: Schrift auf Akzent, Fehler, Warnung, Erfolg in GTK,
  libadwaita, Qt und kitty war dunkel auf dunkler Füllung (rund 3:1, auf
  Rot 2:1); jetzt „Schrift auf Akzent“ aus DESIGN.md (`7f85039`). Laufende
  libadwaita-Programme übernehmen die neue Datei erst nach einem Neustart
  des Programms (einmalig; danach wechseln sie live).
- Qt-Programme nehmen den Dateidialog des Portals statt Qts eigenem
  englischem Dialog (`a1467c7`).
- Dateidialoge von GTK-4-Programmen (Papers, Loupe) erschienen gar nicht:
  niris Portal-Vorgabe schickt sie an xdg-desktop-portal-gnome, das sie an
  Nautilus weiterreicht. Eigene `niri-portals.conf` mit FileChooser aus
  xdg-desktop-portal-gtk (`05b037b`).
- Bildsymbole von Statussymbolen (IconPixmap; Qt, Electron): statt „QB“
  jetzt das Programmsymbol (`c9195a8`).

Prüfliste:

| Prüfpunkt | Ergebnis |
|---|---|
| 1 Start aus Hub, Kacheln, Suche, Namen, Symbole, Fensterrahmen | PASS nach Fix (Bilder 25, 26, 72). Doppelstart nicht beobachtet. Fensterdeko: `prefer-no-csd` bleibt; Firefox, libadwaita zeichnen eigene Kopfleisten (Programmsache). |
| 2 Dunkel/hell live in GTK3, GTK4/libadwaita, Qt6, Firefox; Inter; Zeiger | PASS (18/19-*, 70, 71, 75); Qt live. Zeiger in GTK, Qt, Firefox gleich (Breeze) nur nach Augenschein. |
| 3 Dateidialoge, Menüs, polkit | PASS nach Fix (dialoge-*.png, 24-polkit). Dialoge sind GTK-3-Dialoge, nicht NIWOE (siehe unten). polkit-Dialog noch nicht im Phase-4-Design (offen). Schlüsselbund: nicht prüfbar (kein gnome-keyring installiert). |
| 4 Vollbild mpv/Firefox, Leerlauf, Leerlaufsperre, Lautstärke, MPRIS | PASS (35, 38, 40): Leiste verschwindet, Shell 0 Ticks, Sperre nicht ausgelöst, Lautstärketasten mit Einblendung, Wiedergabetaste hält Firefox an. mpv meldet sich nicht über MPRIS (`mpv-mpris` fehlt, niwoe-os). |
| 5 „Öffnen“/„Ordner zeigen“, xdg-open, Standard-Apps | PASS (27–32). Ohne eigene Zuordnung öffnete xdg-open PNG und PDF in Firefox und Ordner in kitty (siehe Bestandsaufnahme). |
| 6 Bildschirmfreigabe | PASS: Portal-Auswahl (GNOME-Backend) und Bild 1920×1080 30 fps in Firefox (43–45). Kein Hinweis in der Leiste, dass geteilt wird (fehlt als Funktion). |
| 7 Zwischenablage, Ziehen | PASS Text Qt→Firefox→Qt→GTK3 (52–54), Datei Thunar→Firefox (58). Bild einfügen nur mit dem Werkzeug geprüft (früher gtk4-demo). kitty nicht geprüft. |
| 8 Statussymbole, Benachrichtigungen | PASS: qBittorrent-Symbol und -Menü, Firefox-Benachrichtigung, notify-send mit Bild und Knöpfen meldet „ja“ (48–51). Offen: NewIcon/NewStatus werden nicht verfolgt, Häkchen in Menüs fehlen, Verlauf überlebt keinen Shell-Neustart. |
| 9 Arbeitsbereiche, Regeln | PASS: kitty → „Terminal“ von Bereich 3 aus, anderes bleibt; Mod+V, Mod+Strg+2; Firefox-Bild-im-Bild schwebt (46); Dialoge schweben. Schwebend gemachtes Fenster behält Kachelgröße und ragt unten aus dem Bild (60; niri-Vorgabe, offen). |
| 10 Fenstermodus des Werkzeugs | PASS gekachelt und schwebender Dialog (62–65). Beschriftung zeigt die rohe App-ID („firefox“, „xdg-desktop-portal-gtk“) statt Programmname (offen). Sperre nicht geprüft (Passwort des Nutzers). |
| 11 Shell töten/neu starten | PASS: 8 von 8 Fenstern bleiben, Symbol und Benachrichtigungen kommen zurück (66–68). Messwerte in `messwerte.md`. |
| 12 Zweite Inter-Stärke | Nicht begonnen: Die UI-Schrift ist ein einziges globales FreeType-Gesicht (`niwoe-ui/src/effect/text.rs`) mit einem Glyphen-Speicher; eine zweite Stärke braucht eine Stärke im Text-API und einen Speicher je Gesicht – größer als ein kleiner sauberer Schritt. Der Login zeichnet die Wortmarke mit einem eigenen `Font` aus `fontconfig::load("Inter:weight=semibold")` einmal je Größe in ein Bild (`niwoe-scene/src/wordmark.rs`); so ginge es für wenige feste Beschriftungen. |

Nicht geprüft: zweiter Benutzer (ohne Abmelden nicht möglich), echte
Sperre, XWayland-Programme, kitty in Zwischenablage-Tests,
`GTK_USE_PORTAL=1` an einem GTK-3-Programm mit `GtkFileChooserNative`.

Offen in der Shell: polkit-Dialog im Phase-4-Design; Freigabe-Hinweis in
der Leiste; Statussymbole NewIcon/NewStatus und Häkchen; Werkzeug zeigt
Programmnamen; Benachrichtigungsverlauf über Neustart; Größe schwebend
gemachter Fenster (niri-Regel); nach einem Shell-Neustart fehlte einmal das
Loupe-Symbol in der Fensterliste der Hub-Übersicht (70; danach da, nicht
nachgestellt). mpv blieb nach `close-window` im Vollbild hängen und endete
erst mit SIGKILL (Programmsache, beobachtet).

Hinweis: In der VM hat die Abnahme über „Leere Zuordnungen automatisch
ergänzen“ `~/.config/mimeapps.list` des Benutzers eduard angelegt (vorher
keine Datei): Firefox, Thunar, Loupe, mpv, Papers.

### Dateidialoge: woher sie kommen (20.12.2026, belegt)

Portal-Backends installiert: `xdg-desktop-portal` 1.22.2, `-gnome` 48,
`-gtk` 1.15.3 (beide `UseIn=gnome`). `xdg-desktop-portal` läuft mit
`XDG_CURRENT_DESKTOP=niri` und liest `niri-portals.conf`; unsere Datei in
`/etc/xdg-desktop-portal/` geht vor niris in `/usr/share/`. Die Shell
startet Programme mit `XDG_CURRENT_DESKTOP=NIWOE` (nur für Programme, nicht
für das Portal).

| Programm | Dialog in der Voreinstellung | Beleg |
|---|---|---|
| Firefox 162 (GTK 3) | Portal → `xdg-desktop-portal-gtk` (GTK-3-Dialog), Titel englisch | `dialoge-firefox.png`, dbus: `portal.FileChooser.OpenFile` → `impl.portal.FileChooser` |
| Papers (GTK 4/libadwaita) | Portal → `xdg-desktop-portal-gtk` | `dialoge-papers.png`, dbus wie oben |
| GTK 4 ohne Portal (`GDK_DEBUG=no-portals`, gtk4-demo) | GTK-4-eigener Dialog im Programm | `dialoge-gtk4nativ.png`, kein Portal-Aufruf |
| GTK 3 `GtkFileChooserButton`/`-Dialog` (gtk3-demo) | GTK-3-eigener Dialog im Programm, nie Portal | `dialoge-gtk3nativ.png`, kein Portal-Aufruf |
| FeatherPad (Qt 6, qt6ct `standard_dialogs=xdgdesktopportal`) | Portal → `xdg-desktop-portal-gtk` | `dialoge-qt6.png`, dbus wie oben |
| Qt 6 mit `standard_dialogs=default` (vorher) | Qts eigener Dialog, englisch | `22-qt-oeffnen.png` |
| kitty | hat keinen Dateidialog | – |

Folgerung für einen eigenen FileChooser: Ein Backend
`xdg-desktop-portal-niwoe`, eingetragen in `niri-portals.conf`, erreicht
heute Firefox, alle GTK-4-Programme mit `GtkFileDialog` (Voreinstellung) und
Qt über qt6ct. Nicht erreicht werden GTK-3-Programme, die
`GtkFileChooserDialog` direkt benutzen (Thunar-Dialoge, Mousepad, GIMP 2
usw.), und Programme mit eigenem Dialog. `GTK_USE_PORTAL=1` wirkt nur bei
`GtkFileChooserNative` (nicht geprüft). Der GNOME-Dialog des Portals
erscheint 936×994 (Größe der Spalte) als schwebendes Fenster über dem
Elternfenster.

### Systemdialoge und Integration – Bestandsaufnahme (20.12.2026)

Portale, die das Frontend anbietet: Account, Background, Camera, Clipboard,
DynamicLauncher, Email, FileChooser, GameMode, GlobalShortcuts, Inhibit,
InputCapture, Location, MemoryMonitor, NetworkMonitor, Notification,
OpenURI, PowerProfileMonitor, Print, ProxyResolver, Realtime,
RemoteDesktop, ScreenCast, Screenshot, Settings, Trash, Usb, Wallpaper.
Backends (introspiziert): gnome = Access, Account, AppChooser, Background,
DynamicLauncher, FileChooser, GlobalShortcuts, Lockdown, Notification,
Print, ScreenCast, Screenshot, Settings, Usb, Wallpaper; gtk = Access,
Account, AppChooser, DynamicLauncher, Email, FileChooser, Inhibit,
Lockdown, Notification, Print, Settings, Wallpaper. Nach unserer
`niri-portals.conf`: FileChooser, Access, Notification → gtk; Secret →
gnome-keyring (nicht installiert, also ohne Backend); alles Übrige gnome,
dann gtk.

Sortiert nach „stört am meisten“:

| Stelle | Wer liefert heute | In der VM gesehen | Einschätzung | Aufwand |
|---|---|---|---|---|
| Datei öffnen/speichern | Portal → xdg-desktop-portal-gtk (GTK 3); GTK-3-Programme eigener GTK-3-Dialog | ja, `dialoge-*.png` | eigen bauen als Portal (`xdg-desktop-portal-niwoe`, FileChooser) | groß |
| Standardprogramme (Typ → Programm) | ohne Benutzerwahl `mimeinfo.cache` in Paketreihenfolge: PNG und PDF → Firefox, Ordner → `kitty-open`; Shell-Seite „Standard-Apps“ setzt `~/.config/mimeapps.list` | ja, 28–32 (xdg-open PDF → Firefox, Ordner → kitty) | Seite gibt es (9 Gruppen, „automatisch ergänzen“); fehlt: Vorgaben im System (`/usr/share/applications/mimeapps.list` bzw. `/etc/xdg/mimeapps.list`, niwoe-os), Archive ohne Programm, mailto → Firefox | mittel (niwoe-os), klein (Seite) |
| „Öffnen mit“ / Programm wählen | Programme selbst (Thunar-Menü, GTK 3); Portal AppChooser (gnome) ließ sich mit `OpenURI ask=true` nicht sichtbar auslösen | Thunar-Menü ja (`dialoge-thunar-kontextmenue.png`); Portal-Dialog nein | eigen bauen als Portal (AppChooser) zusammen mit FileChooser | mittel |
| Kein Programm für einen Typ | Shell meldet „Kein Programm zum Öffnen gefunden“; `xdg-open` schweigt | Shell-Meldung früher ja | Hinweis mit Weg in den Store (nach Store) | klein |
| Menüs, Meldungen, Kopfleisten der Programme | GTK 3: NIWOE-Dark/Light (theme_export); libadwaita: Farbvariablen; Qt: qt6ct-Palette mit Stil Fusion | ja (74, 53, 71) | über Thema angleichen; Menüs in GTK 3 eckig ohne Schatten, Qt-Fusion fremd (Qt-Stil fehlt) | mittel |
| Bildschirmfreigabe: Auswahl | Portal → xdg-desktop-portal-gnome (GTK 4, „Window/Display“ englisch) | ja (44) | eigen bauen als Portal (ScreenCast-Auswahl), dazu Freigabe-Hinweis in der Leiste | mittel |
| polkit | `niwoe-polkit-agent` (eigen) | ja (24) | ins Phase-4-Design bringen | klein |
| Schlüsselbund (Secret, Entsperren) | niemand (gnome-keyring, gcr, libsecret fehlen) | nein | niwoe-os: gnome-keyring + Prompter; Prompter später eigen | mittel |
| Rückfragen Kamera/Mikrofon/Standort (Access) | Portal → gtk | nein | über Thema angleichen; später eigen | klein |
| Drucken, Drucker hinzufügen | Druckdialog des Toolkits; CUPS fehlt | nein | niwoe-os (CUPS, cups-filters); Verwaltung offen | mittel |
| Wechseldatenträger | niemand (udisks2, gvfs fehlen) | nein | niwoe-os; Einhängen/Auswerfen in der Leiste eigen | mittel |
| Bluetooth-Kopplung | niemand (bluez fehlt) | nein | niwoe-os + Seite im Hub | mittel |
| ssh-askpass, pinentry | pinentry (curses) installiert, kein grafisches askpass | nein | niwoe-os (pinentry-gtk o. ä.); später eigen | klein |
| Farb- und Schriftwähler | Toolkit | gtk3-/gtk4-demo „Pickers“ gesehen | bleibt Sache des Programms | – |
| Emoji- und Zeicheneingabe, Eingabemethoden | GTK-eigene Emoji-Auswahl; ibus/fcitx fehlen | nein | niwoe-os; Emoji-Auswahl im Hub denkbar | mittel |
| Settings (hell/dunkel, Akzent) | Portal → gnome liest unsere gsettings-Schlüsseldatei | ja (color-scheme 1/2) | erledigt; Akzent und Kontrast nicht geprüft | – |
| Screenshot-Portal | Portal → gnome | nein | eigen über unser Werkzeug (Portal-Backend) | mittel |
| Benachrichtigungen | Shell (org.freedesktop.Notifications); Portal Notification → gtk → Shell | ja (48–51) | erledigt | – |
| Inhibit (Leerlauf) | Programme über Wayland idle-inhibit; Portal Inhibit → gtk braucht GNOME-SessionManager | Wayland-Weg ja (Sperre blieb aus) | erledigt am 01.01.2027: `Inhibit=none` | – |
| Lautstärke-/Helligkeitseinblendung | Shell | Lautstärke ja (40) | erledigt; Helligkeit nicht geprüft | – |
| Abmelden/Ausschalten | Shell (Energie im Statusmenü) | früher ja | erledigt | – |
| „Programm reagiert nicht“ | niemand (niri hat keinen) | nein | eigen (Shell) | mittel |
| WLAN-Passwort | Shell | früher ja | erledigt; Captive-Portal-Anmeldung: niemand, nicht geprüft | klein |
| XWayland-Programme | xwayland-satellite 0.8.3 | nicht geprüft | prüfen (Zeiger, Skalierung) | – |
| Account, Wallpaper, Email, GlobalShortcuts, Background, DynamicLauncher | Portal → gnome/gtk | nein | später je nach Bedarf | – |

### Für `niwoe-os` aufgefallen (Abnahme 20.12.2026)

- `system/xdg-desktop-portal/niri-portals.conf` nach
  `/etc/xdg-desktop-portal/` installieren.
- Vorgaben für Standardprogramme (`mimeapps.list` im System); ohne sie
  öffnet `xdg-open` PNG/PDF in Firefox und Ordner in kitty.
- `firefox-i18n-de` (Firefox ist sonst englisch), `qt6-wayland` (+
  `qt5-wayland`), `qt6-translations`.
- `mpv-mpris` (Medientasten für mpv), `wl-clipboard`.
- `gnome-keyring` (Secret-Portal ist eingetragen, Backend fehlt), CUPS,
  udisks2/gvfs, bluez, grafisches pinentry/askpass.
- `xdg-user-dirs` deutsch einheitlich (im Home liegen Bilder und Pictures
  nebeneinander).
- RealtimeKit fehlt (PipeWire warnt bei jedem `wpctl`).
- `kernel.sysrq=0` (siehe Bildschirmfoto-Werkzeug).

## Einsatzfertiges System (Nutzer, 20.12.2026; für `niwoe-os`)

„Die Installation soll ein einsatzfertiges System liefern“, ausdrücklich
mit Medien (Codecs usw.) und Druckern. Paketauswahl des Installers, nur
offizielle Void-Pakete; muss vor der Installation auf dem Arbeitsrechner
stehen und gehört zur Abnahme mit echten Programmen:

- [ ] Audio/Video: Codecs und Wiedergabe (ffmpeg, GStreamer-Plugins,
      PipeWire/WirePlumber)
- [ ] Hardware-Videobeschleunigung: VA-API-Treiber für Intel und AMD;
      NVIDIA klären
- [ ] Bildschirmfreigabe: xdg-desktop-portal samt Backend
- [ ] Drucken: CUPS, cups-filters, treiberloses Drucken über IPP/Avahi,
      gängige Treiberpakete; Verwaltung im Hub oder fertiges Werkzeug
      (Entscheidung offen)
- [ ] Scannen: SANE
- [ ] Bluetooth
- [ ] Schriften samt Emoji und CJK
- [ ] Standardprogramme: Browser, Dateiverwaltung, Bild-, PDF- und
      Medienbetrachter, Archive
- [ ] Vorschaubilder
- [ ] Firmware und Microcode (das Void-Repo `nonfree` ist offiziell;
      Nutzung mit dem Nutzer klären)
- [ ] Rechtschreibung und Sprachpakete Deutsch

## kitty ist das Standard-Terminal, foot ist raus (20.12.2026)

Entscheidung des Nutzers vom 20.12.2026: „Dann raus mit foot. Kitty wird
unser Standard-Terminal.“ Die Shell startet `$TERMINAL`, sonst kitty, ohne
weiteren Rückfall. Fehlt kitty, zeigt sie die Meldung „Kein Terminal“
(Super+Enter, „Terminal“ im Hub, Desktop-Menü). Testdaten nutzen kitty.
Ältere Einträge unten, die foot nennen, sind Verlauf.

In der VM (ohne Abmelden): Shell eingespielt; Super+Enter (echter
Tastendruck) und „Terminal“ im Hub starten kitty; mit einer Shell ohne
kitty im `PATH` erscheint die Meldung. Der Arbeitsbereich „Terminal“ in
`~/.config/niwoe/config.toml` holt jetzt kitty statt foot (Sicherung
`*.vor-kitty-standard`, auch für `generated/workspaces.kdl`); damit öffnet
jedes neue kitty-Fenster auf „Terminal“. Das Paket foot ist mit Zustimmung
des Nutzers entfernt (`xbps-remove -R foot`: foot, foot-terminfo, fcft,
libutf8proc, libutempter). Das unbenutzte Skript
`/usr/local/bin/niwoe-greeter-platzhalter` heißt jetzt
`*.vor-kitty-standard`.

## Zeiger: Breeze (20.12.2026)

**Seit 23.12.2026 erledigt:** Paket `niwoe-cursors`, siehe oben. Das hier
beschreibt den Weg dahin.

Entscheidung des Nutzers vom 20.12.2026: Breeze wird der Zeiger von NIWOE
(DESIGN.md, „Zeiger“). Standard ist `breeze_cursors` (niwoe-config,
`greeter.kdl`), mit Rückfall auf Adwaita, wenn das Thema fehlt. Was die
Shell selbst startet, bekommt den zuletzt geschriebenen Zeiger
(`XCURSOR_*`), auch nach einem Wechsel in den Einstellungen.

Void hat kein eigenes Zeigerpaket: Die Themen liegen nur in `breeze-qt6`,
das 83 Pakete (etwa 367 MiB, KDE-Unterbau) mitzieht. Darum kommt ein
eigenes kleines Paket `niwoe-cursors-breeze` (Arbeitsname) ins signierte
NIWOE-Repo; es gehört nach `niwoe-os`. Inhalt: nur `breeze_cursors` und
`Breeze_Light` aus `breeze-qt6` (je etwa 16 MB). **Lizenzprüfung offen:**
Void gibt für `breeze-qt6` GPL-2.0-or-later an; das Paket enthält keine
Lizenzdatei für die Zeiger, und upstream (KDE `plasma/breeze`, v6.8.4)
hat unter `cursors/` keine eigene Lizenzangabe, nur die Sammlung
`LICENSES/` des ganzen Repos.

In der VM von Hand (beim echten Paket ersetzen): `breeze-qt6-6.8.4_1`
nur heruntergeladen (SHA-256 gegen den signierten Repo-Index geprüft,
nicht installiert), die beiden Themen nach `/usr/share/icons/breeze_cursors`
und `/usr/share/icons/Breeze_Light` gelegt (root, keinem Paket
zugeordnet). `/etc/niwoe/niri/greeter.kdl` eingespielt (Sicherung
`*.vor-breeze`), in `~/.config/niwoe/config.toml` Adwaita durch
`breeze_cursors` ersetzt (Sicherung `*.vor-breeze`, ebenso
`generated/cursor.kdl`). In der Sitzung gesehen: Zeiger über Fenster,
Leiste und Hintergrund ist Breeze (verglichen mit den Bildern beider
Themen). Der Login-Zeiger zeigt sich erst beim nächsten Anmelden.

## Nacharbeit Boot, Login, Sperre und kitty (20.12.2026)

Umgesetzt: Sperre und Login in Inter (Uhr Inter Light, Ziffern gleicher
Breite), Sperre tippt keine Kürzel mehr, Fokusrahmen folgt dem Modus
(`generated/appearance.kdl`), Boot-Zeilen und Wortmarke aus den Tokens,
Ausschalten im Statusmenü wieder rot, Weiter/Zurück behalten den Fokus,
Sperren auf der Energie-Seite sofort, kitty als Terminal
(`system/kitty/kitty.conf`, Farben von der Shell in
`~/.config/kitty/niwoe-theme.conf`, Umschalten per `SIGUSR1`).

In der VM gesehen: Tastenkürzel-Seite, Statusmenü mit Neustart-Hinweis,
Hintergrund-Seite, Sperre in Inter, Login in Inter (nach Abmelden, hell),
Fokusrahmen in beiden Modi, kitty in beiden Modi mit Umschalten bei
offenem Fenster, Splits und Tabs; Sperre und Login gleich (Messwerte in
`messwerte.md`). Pakete in der VM: brightnessctl, playerctl, kitty,
nerd-fonts-symbols-ttf.

Offen: Helligkeit und Medientasten in der VM nicht prüfbar. (kitty-Schrift: jetzt
DejaVu Sans Mono, siehe unten.)

## kitty als Glas (20.12.2026)

Auf Wunsch des Nutzers ist das Terminal Glas: Das aktive kitty-Fenster
trägt dieselbe Tönung und Deckung wie Hub und Karten (über dem hellen
Standardbild 59 %, über dem dunklen 80 %), niri zeichnet das Bild dahinter
mit derselben globalen Unschärfe weich (Fensterregel nur für kitty).
Inaktive kitty-Fenster werden über niris `opacity` dünner (dunkel ×0,72,
hell ×0,66); tiefer ging es nicht, ohne dass normaler Text unter 4,5:1
fällt. Alle 16 Farben halten mindestens 3:1. Schrift DejaVu Sans Mono 11.
In der VM gesehen: zwei Fenster aktiv/inaktiv und neben dem offenen Hub in
beiden Modi, Wechsel des Designs bei offenen Fenstern; Kontrast am Bild
gemessen (`messwerte.md`). kitty-Fenster, die mit der alten Vorlage
gestartet wurden, bleiben deckend, bis sie neu geöffnet werden
(`dynamic_background_opacity` gilt nur ab Start).

## Fenster mit Schatten, schwebende Fenster (20.12.2026)

Auf Hinweis des Nutzers („die Fenster sind flach“, „aktive Fenster kommen
nicht nach vorn“): Alle Fenster werfen einen niri-Schatten aus den Tokens
(`Elevation::WINDOW`, schwebend `Elevation::CARD`, inaktiv 60 %), nur
außerhalb des Fensters. niri legt schwebende Fenster immer über die
gekachelten (nicht einstellbar), der Fokus hebt nur innerhalb der
schwebenden Ebene. Schwebende kitty-Fenster zeigen jetzt die Fenster
darunter weichgezeichnet (`xray false`) statt eines Lochs aufs
Hintergrundbild und werden inaktiv nicht mehr dünner. In der VM gesehen,
hell und dunkel, gekachelt und schwebend aktiv, maximiert und Vollbild.
Schwebende Fenster haben jetzt eine feine Kante wie die Karten (inaktiv
heller Saum bzw. Konturfarbe, aktiv Akzent, zusammen mit dem schmaleren
Fokusring 2 px); so heben sie sich auch im dunklen Modus über dunklen
Fenstern ab. In der VM gesehen, dunkel und hell.


**Phase 0: Neues Repo**, abgeschlossen am 18.12.2026.

- Die 9 Crates sind aus `niwoe-desktop` `9e5b035` übernommen (siehe
  `HERKUNFT.md`). Der Workspace baut ohne Compositor und ohne Smithay.
- CI auf GitHub Actions im Void-glibc-Container ist grün (Commit `cd42485`):
  fmt, check, clippy `-D warnings`, Tests mit allen Guards, Smithay-Prüfung.
- Lokal unter WSL Ubuntu grün: 760 Tests bestanden, 0 fehlgeschlagen.
- Ausgangswerte stehen in `messwerte.md`.
- Unter niri wurde die Shell **noch nicht** gestartet.

## Entscheidungen des Nutzers aus Phase 0

- Herkunft ist `9e5b035`, nicht `9e3431c`, weil nur `9e5b035` die
  vereinheitlichte Einstellungs-App enthält.
- `themes/light` ist vorübergehend übernommen und wird in einem eigenen Commit
  vollständig ausgebaut.
- Remote nur GitHub, kein Codeberg.
- Der Entwicklungsrechner wechselt von Windows auf Fedora als Host.

## Testumgebung auf Fedora (18.12.2026)

Host: Fedora 45, Intel mit VT-x, 32 Threads, 62 GB RAM, NVIDIA RTX 4070 SUPER
mit proprietärem Treiber (RPM Fusion), KDE Plasma unter Wayland.

Erledigt:

1. Build-Pakete aus `fedora`/`updates`: `clang-devel`, `pam-devel`,
   `wayland-devel`, `libxkbcommon-devel`, `freetype-devel`, `fontconfig-devel`,
   dazu `gh`. Fedora liefert `libclang.so` unversioniert, der CI-Symlink ist
   hier nicht nötig. Rust per Fedora-Paket `rustup` (`rustup-init`), Toolchain
   1.100.1.
2. Lokal grün: `cargo fmt --check`, `clippy -D warnings`, `cargo test`
   mit 760 bestanden, 0 fehlgeschlagen, 1 ignoriert; alle fünf Guards laufen.
3. Virtualisierung: `@virtualization`, `virt-manager`, `edk2-ovmf`,
   `libvirtd` aktiv, Nutzer in Gruppe `libvirt` (gilt nach Neuanmeldung).
   KVM ist verfügbar (`kvm_intel` geladen).

Seit 19.12.2026 läuft die VM in Full HD (1920×1080, Wunsch des Nutzers,
näher an echten Monitoren); eingestellt per `output "Virtual-1"` in der
niri-Konfiguration der VM.

Stabilitätstest: `tools/vm/zyklen.sh` wiederholt jeden Weg rund um Sperre,
Leerlauf und Aufwachen in der VM und prüft danach, ob niri wirklich entsperrt
ist, der Monitor an ist (DPMS des Kernels), die Shell derselbe Prozess ist,
niri ein Bild mit Leiste zeigt und das Log sauber ist. Dazu gehören Fälle,
in denen die Maus genau beim Sperren oder Abschalten bewegt wird, der echte
Leerlaufweg über swayidle und Abstürze von Sperre und Shell während der
Sperre. Aufruf: `NIWOE_VM_PASS=… tools/vm/zyklen.sh [RUNDEN] [ZYKLUS…]`.
Grenzen: In der VM sieht der Test niris Bild, nicht das Signal am Monitor.
Ob ein echter Monitor nach dem Aufwachen Bild zeigt, prüft erst echte
Hardware. Suspend fehlt noch.

Hinweis: virgl auf einem NVIDIA-Host mit proprietärem Treiber ist weniger
erprobt als auf AMD/Intel. Grafikfehler in der VM erst gegen den Host prüfen,
bevor sie NIWOE zugeschrieben werden.

## Phase 1: Läuft in der VM (18.12.2026)

**In der VM gesehen:** Leiste und Hub erscheinen unter niri 26.04. Die Shell
ist unverändert (Commit `1ee5fc5`). Auf echter Hardware noch nicht geprüft.

### Testumgebung

- VM `niwoe-void` in **`qemu:///session`** (libvirt als Benutzer), nicht in
  `qemu:///system`. Grund: Unter `qemu:///system` scheitert virgl auf dem
  NVIDIA-Host mit `eglInitialize failed`, weil QEMU dort abgeschottet läuft
  (eigenes `/dev`, SELinux) und `/dev/nvidia*` nicht erreicht. Als Benutzer
  funktioniert es ohne Änderungen an der Systemkonfiguration.
- 8 vCPU, 8 GB RAM, Platte `~/VMs/niwoe-void.qcow2` (40 GB), UEFI ohne Secure
  Boot, virtio-gpu mit 3D. In der VM meldet `eglinfo`:
  `virgl (NVIDIA GeForce RTX 4070 SUPER)`.
- Netz über passt, Host-Port 2222 auf SSH in der VM. Zugang: `ssh niwoe-vm`
  (Eintrag in `~/.ssh/config`, eigener Schlüssel `~/.ssh/niwoe-vm`).
  `eduard` hat in der VM sudo ohne Passwort (`/etc/sudoers.d/zz-niwoe-vm`).
- Konsole: `virt-manager --connect qemu:///session --show-domain-console niwoe-void`
- Void aus `void-live-x86_64-20250202-base.iso`, Quelle Netz, glibc 2.41,
  Kernel 6.18.
- Pakete: `dbus elogind polkit mesa-dri niri xwayland-satellite foot pipewire
  wireplumber NetworkManager xdg-desktop-portal-gnome xdg-desktop-portal-gtk
  swayidle dejavu-fonts-ttf noto-fonts-ttf mesa-demos`.
- runit-Dienste: `dbus`, `elogind`, `NetworkManager`, `sshd`, `udevd`;
  `dhcpcd` und `dhcpcd-eth0` entfernt.
- niri startet beim Anmelden auf tty1 aus `~/.bash_profile` mit
  `dbus-run-session niri --session`, Log in `~/niri.log`. Konfiguration:
  Beispielkonfiguration von niri mit `layout "de"`, `prefer-no-csd`, `foot`
  und `spawn-at-startup "pipewire"` (WirePlumber und Pulse über
  `/etc/pipewire/pipewire.conf.d/`).
- Gebaut wird auf dem Host im Podman-Container `niwoe-void-build` (Basis
  `ghcr.io/void-linux/void-glibc-full`, Pakete wie in der CI), Ziel
  `target/void/`. Programme nach `/usr/local/bin`, Themes nach
  `/usr/local/share/niwoe/themes`. Die Shell wurde für den Test per SSH in
  die laufende niri-Sitzung gestartet, noch nicht über `spawn-at-startup`.

### Probleme und Beobachtungen

1. **Polling:** `niwoe IPC event source unavailable at shell startup; falling
   back to tick polling`. Ohne den alten Compositor-Socket läuft die Shell im
   Takt. Im Leerlauf 0,8 % CPU statt praktisch 0 %. Verstößt gegen Regel 5,
   wird in Phase 2 mit dem niri-Ereignisstrom ersetzt.
2. **Räume und Loge** sind noch sichtbar (Leiste „Raum 1 … +6“, Hub „Loge · 9
   Räume“, „Räume verwalten“). Die Leiste zeigt nicht die niri-Arbeitsbereiche.
   Erwartet, Phase 2.
3. **Hintergrund:** Die Hintergrundfläche wird ohne Bild committet, zu sehen
   ist das Grau von niri. Erwartet, laut Übergabe zeichnet künftig die Shell.
4. **Schrift:** Das Log meldet `UI font set from family "Inter"`, Inter ist in
   der VM aber nicht installiert; fontconfig liefert DejaVu Sans. Die Meldung
   ist irreführend. Klären, welche Schrift verbindlich ist und woher sie kommt.
5. **RSS** 94 MB nach dem Start, 96 MB nach einer Minute Leerlauf (Ausgangswert
   unter sway 82 MB, Ziel unter 60 MB).
6. Der Build erzeugt `niwoe-openbsd-auth` und es gibt `openbsd_sandbox.rs` in
   `niwoe-lock` und `niwoe-polkit`. BSD-Code ist laut `CLAUDE.md`
   ausgeschlossen, in Phase 2 entfernen.
7. VM-Einrichtung: niri findet kein Cursor-Theme (`xcursor default@24`), und
   `org.freedesktop.locale1` fehlt (harmlos). elogind darf nicht im laufenden
   Betrieb nachgestartet werden, sonst bekommt niri das DRM-Gerät nicht
   (`Failed to add session … File exists`); ein Neustart behebt es.
8. `niwoe-lock` und `niwoe-polkit-agent` sind installiert, aber noch nicht
   ausprobiert.

9. **Herunterfahren hängt mit laufender niri-Sitzung:** Weder ACPI noch
   `poweroff` kamen in über drei Minuten zum Ende, die VM musste hart
   ausgeschaltet werden. Ohne niri-Sitzung ist sie nach 6 s aus. Ursache noch
   offen (Kandidaten: `dbus-run-session`, PipeWire, xwayland-satellite oder
   niri selbst beim Beenden durch runit). Vor Phase 5 klären.

### Snapshot

`phase1-niri-laeuft` (offline, VM sauber heruntergefahren, ohne angemeldete
Sitzung). Zurück mit
`virsh -c qemu:///session snapshot-revert niwoe-void phase1-niri-laeuft`.

## Phase 2: Räume raus, niri rein (18.12.2026, vom Nutzer freigegeben am 19.12.2026)

Freigaben des Nutzers: Phase 2 begonnen; neue Abhängigkeit `niri-ipc =26.4.0`
erlaubt (bringt nur `serde`/`serde_json` mit, beide schon im Projekt).
Aufräumen und Refactoring laufen in eigenen kleinen Commits mit.

Erledigt: `pam-sys` ersetzt (`00b1689`), CI ohne clang (`04748d6`), BSD-Code
entfernt (`d228cb2`, `2e86b84`, `5bb1517`, dabei auch der
ConsoleKit-Rückfall im Polkit-Agenten).

Plan (Teil B, Räume raus): 1 zufällige „room“-Namen umbenennen; 2 Rahmen der
Einstellungen aus dem Raum-Code lösen; 3 Einstellungsseite „Leiste“ lösen
(danach VM-Prüfung); 4 `MAX_ROOMS` → `MAX_WORKSPACES`; 5 neutrales Modell
der Arbeitsbereiche; 6 Hub auf Arbeitsbereiche/Fenster (nur Aufbau);
7 Einführungs-Assistent raus; 8 Layout-Wiederherstellung raus;
9 Raumverwaltung und -Editor raus; 10 IPC-/Config-Typen raus;
11 Schlusssuche `room|raum|räum|loge|lodge` leer.

Plan (Teil C, niri rein): 12 Crate `niwoe-niri` mit Ereignisstrom;
13 niri-Aktionen; 14 `shell.sock` und `niwoe-ctl`; 15 Programmstart in der
Shell mit Abräumen beendeter Prozesse; 16 Polling raus (genaue Zeitgeber,
Kanäle, kein 500-ms-Aufwachen); 17 Void-Anpassungen (`systemctl --user`,
`xbps` statt `apt`); 18 Abnahme in der VM inklusive Neustart der Shell ohne
Fensterverlust.

Teil B ist abgeschlossen (alle Schritte 1–11, in der VM geprüft):

- Schritte 1–4 (`f8f6c93`, `c59b454`, `4e14797`, `08a6bf5`): Die Leiste ist
  eine eigene Seite des Einstellungsrahmens. Dabei zwei ältere Fehler behoben:
  Absturz beim zweiten Toast unter niri (`3b68f2d`, Layer-Fläche nach dem
  Ausblenden neu anmelden) und die Fensterliste, die nach „Zurück zum Hub“
  aufging (`6c38b31`).
- Schritt 12 vorgezogen (`34d2887`): Crate `niwoe-niri` mit Ereignisstrom und
  Aktionen, gegen das echte niri in der VM geprüft.
- Schritt 5 (`afdc3e1`, `f7061d0`): Die Shell folgt niri. Arbeitsbereiche,
  Fenster und Fokus kommen aus dem Ereignisstrom; Wechseln, Fokussieren,
  Verschieben und Abmelden laufen über niri. Eine einzige Liste
  `WorkspaceEntry` speist Leiste, Popup, Fensterliste und Hub.
- Schritt 6 (`9fd477c`): Der Hub zeigt die Arbeitsbereiche von niri. Statt
  „Räume verwalten“ gibt es „Einstellungen“.
- Schritt 7 (`ae97067`): Einführungs-Assistent entfernt.
- Schritte 8 und 9 (`9182d96`, zusammengelegt, weil die Wiederherstellung in
  der Raumkonfiguration steckte): Raumverwaltung, Raum-Editor (F2 und
  Rechtsklick im Popup), gespeicherte Layouts und die Seite „Räume“ entfernt.
  Die Schnelleinstellungen zeigen den Arbeitsbereich.
- Schritt 10 (`e0b9c5a`): Raum-, Layout- und Einführungstypen aus `niwoe-ipc`
  und `niwoe-config` entfernt, ebenso `MoveWindowToRoom` und
  `LaunchApp.room_id`.
- Schritt 11 (`1ba30b8`): Die Suche nach `room|raum|räum|loge|lodge` im Code
  ist leer.

Zusammen etwa 11.000 Zeilen weniger. Letzter Lauf: fmt, clippy grün,
699 Tests bestanden (weniger als vorher, weil die Tests der gelöschten Module
wegfallen).

Teil C ist abgeschlossen (Schritte 12–18, in der VM geprüft, CI grün bis
`2730578`). **Phase 2 ist damit fertig und wartet auf Freigabe.**

- Schritt 13: niri-Aktionen schon mit Schritt 5; Bildschirmfoto über niri
  (`1dcd4d6`).
- Schritt 14 (`80745e6`): Steuer-Socket `$XDG_RUNTIME_DIR/niwoe/shell.sock`
  (Verzeichnis 0700, Socket 0600) und Crate `niwoe-ctl` (nur std). Befehle:
  `hub toggle`, `quick-settings toggle`, `settings open`, `volume +N|-N|mute`,
  `lock`, `launch terminal|browser|files`.
- Schritt 15 (`41544df`): Die Shell startet Programme mit Doppel-Fork; sie
  hängen an PID 1, es bleiben keine Zombies.
- Schritt 16: Polling raus. Workers wecken die Schleife per Ping
  (`246c21c`), ein einziger Termin-Zeitgeber statt Tick (`7e879d1`),
  `nmcli monitor` statt Netz-Abfrage (`5f5d35a`), Zeichenpuffer werden
  wiederverwendet (`837835b`). Die Schleife läuft mit `dispatch(None)`.
- Schritt 17: kein `systemctl --user` mehr (`6f8fd08`), Updates über
  `xbps-install -Mun` (`2730578`).
- Altes IPC entfernt: Leiste speichert direkt nach `panel.toml` (`28de3c2`),
  kein `ReloadConfig` (`3c9fa99`), IPC-Client (`a25abb9`) und Crate
  `niwoe-ipc` (`6180ee4`) entfernt. Die Übergabe sah vor, nur nötige
  Datentypen zu behalten; es gab keine Nutzer mehr, die zwei
  Ausgabe-Typen liegen jetzt in der Shell.
- Fensterbilder entfernt: Hub ohne Vorschaubilder (`27895ff`),
  Vorschau-Popup der Leiste weg (`a6a5d3a`).
- Fehler behoben: Der Hub war nach dem ersten Schließen unsichtbar, weil
  niri ausgeblendete Layer-Flächen auf Background setzt (`24768cd`).

Abnahme in der VM (Schritt 18, 18.12.2026):

- Arbeitsbereiche wechseln per Klick in der Leiste (niri meldet 1 → 2 → 1).
- Fensterliste im Hub fokussiert das gewählte Fenster (niri meldet den
  Fokus).
- Tastenkürzel über `niwoe-ctl` in der niri-Konfiguration der VM:
  `Mod+Space` öffnet und schließt den Hub, die Lautstärketasten zeigen das
  OSD. Die bisherige Konfiguration liegt als
  `~/.config/niri/config.kdl.vor-niwoe-ctl` in der VM.
- Shell mit `kill -9` beendet: beide Fenster bleiben offen. Neustart
  übernimmt den verwaisten Socket, `niwoe-ctl` antwortet sofort wieder.
- Leerlauf: 0 CPU-Ticks in 60 s, 2 Aufwachvorgänge in 60 s. RSS 104 MB
  (siehe `messwerte.md`).
- Nicht geprüft: Sperre (`niwoe-ctl lock`), weil das VM-Passwort für das
  Entsperren fehlt. Auf echter Hardware nichts geprüft.

Offene Befunde aus Phase 2:

- Mauszeiger, Leerlauf und Monitore werden in den Einstellungen nur
  gespeichert und nicht angewendet. Gehört in die niri-Konfiguration bzw.
  swayidle, die NIWOE ausliefert.
- Das Hintergrundbild zeichnet die Shell noch nicht (die Desktop-Fläche wird
  nicht angezeigt). Damit ist auch das Desktop-Kontextmenü nicht erreichbar.
- Bei mehreren Bildschirmen werden die Arbeitsbereiche der Ausgaben noch
  vermischt.
- Der Akku wird höchstens einmal pro Minute gelesen (mit der Uhr).
- Nach dem Aufwachen aus dem Ruhezustand kann die Uhr bis zu einer Minute
  nachgehen, weil die Zeitgeber monoton laufen.
- RSS 104 MB statt unter 60 MB.
- Die Leiste baut ihren Widget-Baum bei jedem Zeichnen neu (Boxen, Texte).
  Das geschieht nur bei Änderungen, nie im Leerlauf, ist aber nicht
  allokationsfrei.
- Im Laufzeitverzeichnis sammeln sich `first-login-hub-shown-*`-Dateien.
- Die Übergabe nennt `Mod+Ctrl+L` als Beispiel; mit `niwoe-ctl lock` geht
  das jetzt über die Shell.

## Phase 3: Einstellungen, die wirken (19.12.2026, vom Nutzer abgenommen)

Auftrag des Nutzers: „ja setz phase 3 komplett um“ (zugleich Freigabe von
Phase 2). Gepusht ist nur `9a80358`; die übrigen 16 Commits liegen lokal,
weil die Push-Freigabe aus Phase 2 nur für Teil C galt.

Wie die Einstellungen wirken (§7 der Übergabe):

- Die `config.kdl` des Nutzers wird nie umgeschrieben. NIWOE schreibt nur
  `~/.config/niri/generated/{outputs,input,cursor}.kdl`, die die
  `config.kdl` mit `include optional=true` einbindet. Vor jedem Schreiben
  prüft `niri validate -c` eine Kopie der ganzen Konfiguration in einem
  Temp-Verzeichnis; geschrieben wird atomar (`.partial` und rename)
  (`da3ba48`). Die Shell schreibt die Dateien beim Start aus der
  `config.toml` neu, damit beides übereinstimmt.
- Die `config.toml` wird jetzt ebenfalls atomar geschrieben (`5b13af6`).

Seiten:

- **Hintergrund**: Die Shell zeichnet das Bild auf der Background-Ebene
  (fill/fit/center/tile, Worker-Thread) (`9a80358`). Katalog mit den
  Theme-Bildern „NIWOE dunkel“/„NIWOE hell“; „Eigenes Bild“ nur mit zenity
  (`46f2b21`). Desktop-Rechtsklickmenü geht wieder.
- **Mauszeiger**: Thema und Größe über `cursor.kdl` (`ad3814b`).
- **Anzeige**: liest die Bildschirme von niri. Auflösung, Skalierung und
  Drehung wirken sofort als Probe über niri-IPC, mit „Änderung behalten?“
  und Countdown; ohne „Behalten“ nach 15 s zurück, mit „Zurücknehmen“
  sofort. „Behalten“ schreibt `config.toml` und `outputs.kdl`.
  Primäranzeige (`focus-at-startup`) und Blättern erst ab 2 Bildschirmen
  (`f161fc3`, `25da327`).
- **Ton**: wpctl läuft jetzt im Hintergrund statt bis zu 2 s im
  Event-Loop (`a6e070f`).
- **Netzwerk, Bluetooth**: Nach jeder Aktion und jedem
  NetworkManager-Ereignis wird die offene Seite neu eingelesen statt
  optimistisch geraten (`7d3da46`).
- **Bluetooth, Drucker**: ausgeblendet ohne bluetoothctl/Adapter bzw. ohne
  lpstat (`68ef8b9`).
- **Eingabe** (neu): Tastaturlayout, Wiederholverzögerung und -rate,
  Maus- und Touchpad-Tempo, Tippen, natürliches Scrollen über `input.kdl`
  (`aeeb16a`, `b8baccf`). Touchpad-Zeilen nur mit Touchpad.
- **Energie**: Bildschirm-Leerlauf über swayidle
  (`niri msg action power-off-monitors`), stirbt mit der Shell
  (`PR_SET_PDEATHSIG`); „Aus“ übersteht einen Neustart (`7482603`,
  `9ba26b6`).
- **Standardprogramme**: lesen und schreiben `mimeapps.list` direkt, ohne
  xdg-mime (`4d7f49b`).
- **Benutzer, Updates**: nur Anzeige, keine Einstellungen.

Aufgeräumt: `SettingsState` statt 38 Parameter (`235caa4`), der
Tastenkürzel-Parser des alten Compositors samt `xkbcommon 0.7` und
`bitflags` entfernt (`07da6f9`).

In der VM gesehen (niri 26.04, Release-Build):

- Hintergrund hell/zentriert gewählt, nach Shell-Neustart erhalten.
- Tastatur „Englisch (US)“ wirkt in niri sofort; Verzögerung und Maus
  landen in `input.kdl`; über Neustart erhalten, auch bei gelöschter Datei.
- Anzeige: 125 % als Probe, nach genau 15 s zurück; „Zurücknehmen“ sofort;
  1920×1080 behalten bleibt nach Ablauf; Änderung an `outputs.kdl` wirkt
  in niri sofort.
- Leerlauf 1 min startet `swayidle … timeout 60`; nach `kill -9` der Shell
  bleibt kein swayidle übrig.
- Ton 75 %, stumm, 50 % kommen bei PipeWire an und stehen auf der Seite.
- Netzwerk: abgelehnte Aktivierung fällt auf „Zum Verbinden auswählen“
  zurück; Verbindung im Terminal hoch, runter, gelöscht erscheint auf der
  offenen Seite.
- Standardprogramm gewählt, `gio mime` meldet es.
- Leerlauf: 0 CPU-Ticks und 2 Aufwachvorgänge in 60 s, RSS 114 MB.

Nicht geprüft: Bluetooth und Drucker (in der VM nicht vorhanden), Touchpad,
zwei Bildschirme, die Drehung, der größere Mauszeiger im Bild. Auf echter
Hardware nichts geprüft.

Offene Befunde aus Phase 3:

- Die dunkle Leiste ist auf hellem Hintergrund schlecht lesbar → Phase 4.
- Touchpad-Schalter lassen sich nicht abschalten, wenn die `config.kdl`
  des Nutzers sie setzt (niri lehnt `tap false` in Includes ab).
- Bei gebrochener Skalierung zeichnet die Shell unscharf (kein
  fractional-scale).
- Eine Bildschirm-Probe geht verloren, wenn währenddessen niri seine
  Konfiguration neu lädt; stürzt die Shell während einer Probe ab, bleibt
  sie bis zum nächsten Neuladen bestehen.
- Die Theme-Seite ist versteckt (Phase 4).
- Die Update-Abfrage läuft einmal pro Shell-Start.
- RSS 114 MB (Hintergrundbild +10 MB), Ziel unter 60 MB offen.
- Kleinkram in der VM: Das Hub öffnet sich beim Shell-Start von selbst
  (Erststart-Logik), `first-login-*`-Dateien sammeln sich weiter.

Abgenommen und gepusht bis `a3f77e7`.

## Nächster Schritt: großer Audit (vor Phase 5)

Phase 4 ist vom Nutzer am 19.12.2026 freigegeben, gepusht bis `a3ab240`.
Der Audit kommt jetzt, vor Phase 5 (Wunsch des Nutzers: auf dem Modell
Fable). Ziel: Codebasis und Sicherheit so sauber wie möglich, alle
bekannten Sicherheitslücken berücksichtigt. Umfang (Vorschlag, mit dem
Nutzer abgestimmt):

1. Sicherheit
   - Bekannte Lücken der Rust-Crates gegen RustSec (`cargo-audit` oder
     `cargo-deny`: Werkzeug vorher mit dem Nutzer klären, Regel 6).
   - Void-Pakete gegen CVEs: niri, greetd, tuigreet, elogind, polkit, PAM,
     Plymouth (22.02 von 2022, läuft als root).
   - Eigener Code: Sperre (PAM, Passwort im Speicher, `unsafe`, Absturz),
     polkit-Agent (gefälschte Dialoge), Steuer-Socket von `niwoe-ctl`
     (Rechte), Programmstart aus `.desktop` (Einschleusen), nmcli mit
     fremden WLAN-Namen, Inhalte von Benachrichtigungen, Dateischreiben
     (Rechte, Symlinks, atomar).
   - Anmeldung: tuigreet `--asterisks` (zeigt Passwortlänge) und
     `--remember` (speichert den Namen) entscheiden.
2. Stabilität: siehe „Geplant: großer Audit nach Runde 5“ unten.
3. Optimieren (Speicher 78 MB, Ziel unter 60 MB) und Code sparen.

Befunde nach Schwere ordnen, dem Nutzer vorlegen, dann in kleinen Commits
beheben.

### Audit: Stand der Behebung (19.12.2026)

Freigabe des Nutzers: alles der Reihe nach beheben (Sperre, Eingaben von
außen, Stabilität, Abhängigkeiten, Speicher, Refactoring). Seit dem Abend
des 19.12.2026 gilt: nach jedem Fix committen und pushen (Nutzer). Gepusht, CI grün bis `7ff90b3`.

Entscheidungen des Nutzers: Sperre im Leerlauf zusammen mit dem Abschalten
der Monitore (`[general] lock_on_idle`, Standard an, zuerst nur in `config.toml`,
seit `d9da41b` auch als Schalter auf der Energie-Seite);
tuigreet merkt Benutzer und Sitzung, Cache 0700, Passwort ganz verdeckt
(steht in `login-und-boot.md`, in der VM umgestellt); `cargo-deny` kommt in
die CI; `ruzstd` auf 0.9. Lizenz der Crates: `GPL-3.0-or-later`
(Nutzer, 19.12.2026). Refactoring als eigener Schritt: ein Zustand für
die Popups der gemeinsamen Ebene (vorgezogen in die Stabilität), gemeinsamer
Helfer für Karten, `NiwoeShell` (rund 214 Felder) in Teilzustände, die vier
längsten Funktionen zerlegen (`press_key`, `draw_launcher`, `configure`,
`dispatch_settings_action`), Doppelungen zusammenführen.

Schritt 1, Sperre (`6e42e22` bis `e9d3c6a`):

- swayidle läuft immer mit `-w`, `before-sleep 'niwoe-lock -f'` und
  `lock 'niwoe-lock -f'`; der Leerlauf sperrt erst und schaltet dann ab.
  `niwoe-lock -f` (`detach.rs`) kehrt zurück, sobald niri gesperrt hat
  (0), die Sperre abgelehnt wurde (2) oder 5 s um sind (1). Die Shell
  überwacht swayidle per pidfd und startet es neu (Abbruch nach drei
  schnellen Enden). Voraussetzung: swayidle mit elogind gebaut (im
  Void-Paket prüfen).
- Passwort in festem 256-Byte-Puffer, wird überschrieben; keine
  Core-Dumps; PAM-Benutzer aus der uid; Hintergrundbild mit Grenzen
  (16384 px, 256 MiB) und höchstens einmal dekodiert; abgelehnte Neusperre
  nach Absturz wird bis zu fünfmal wiederholt; Exit 3 „kein Compositor“
  beendet den Wächter; Enter vor `Locked` wird ignoriert.
- Nicht gemacht: gemeinsame Wächterlogik (Regeln zu verschieden).

Schritt 2, Eingaben von außen (`546a62c` bis `9c77da9`, polkit `ca40c3e`
bis `b4471e0`):

- Symboldateien nur als reguläre Dateien bis 2 MiB, keine `..`-Namen, PNG
  bis 1024 px (`icons/untrusted.rs`).
- Benachrichtigungen: Grenzen 64/256/4096 Bytes, Steuerzeichen raus,
  `replaces_id` nur für den eigenen Absender, Log nur mit Längen.
- Absturzprotokolle in `~/.local/state/niwoe/` (0700/0600) statt `/tmp`.
- Ein atomarer Schreiber `niwoe_config::atomic_file::write_atomic`;
  `niwoe-niri` behält eine eigene kleine Fassung.
- WLAN-Namen mit führendem `-` werden nicht mehr verbunden (nmcli liest
  sie als Option); Bluetooth-Adressen müssen MAC-Format haben; KDL maskiert
  Steuer- und Bidi-Zeichen.
- polkit-Dialog zeigt „Befehl“ (ganze Befehlszeile, ab 6 Zeilen in der
  Mitte gekürzt) und „Aktion“; Steuer- und Bidi-Zeichen als Escapes. Nur
  der Besitzer von `org.freedesktop.PolicyKit1` darf den Agenten aufrufen;
  400 ms Tastensperre beim Erscheinen; Enter während der Prüfung
  ignoriert; fester Passwortpuffer; Cookie nicht mehr im Log; kein
  60-s-Aufwachen; bis zu 8 Anfragen warten in einer Schlange.
- Bewusst doppelt: `password.rs` und `panic_log.rs` in polkit (kein
  gemeinsames Crate mit `zeroize` bzw. `libc`).

Schritt 3, Stabilität (`9c33569` bis `1f965fb`, `e7debee` bis `5414b32`):
Zeitgrenzen für niri-Aufrufe; unlesbare Ereignisse lösen einen Neuabgleich
aus, `Model::apply` kann nicht mehr abstürzen; der Ereignisstrom verbindet
sich neu; Minutentakt über timerfd auf der echten Uhrzeit; der Wächter gibt
nach fünf Abstürzen nicht auf, sondern wartet 5 bis 60 s; eine
Bildschirm-Probe wird nach einem Absturz zurückgenommen
(`$XDG_RUNTIME_DIR/niwoe/display-trial`); Steuer-Socket mit Gesamtfrist.
Ein Zustand `SharedPopup` für Netzwerk, Audio, Tray-Menü und OSD;
`bluetoothctl`, `lpstat`, `xbps-install` mit Zeitgrenze; die Leiste startet
ohne auf Hilfsprogramme zu warten; kein nmcli-Polling mehr; Tray-Einträge
verschwinden mit ihrem Programm; D-Bus-Dienste versuchen es erneut.

Schritt 4, Abhängigkeiten (`3c036a2` bis `361d790`): `cargo audit` ohne
Lücken; `ruzstd` 0.9.1 mit 16-MiB-Grenze; `deny.toml` und `cargo-deny` in
der CI (grün). Ausnahmen mit Begründung in `deny.toml`: `ttf-parser`,
`zvariant`, `zvariant_derive`, `zbus_names` (unbetreut), `memmap2` 0.8.0
(hängt an `smithay-client-toolkit` 0.19).

Schritt 5, Speicher: siehe `messwerte.md`, Abschnitt Audit. Leerlauf 30 MB
RSS statt 80 MB, Sperre 34 statt 80 MB.

Schritt 6, Refactoring: neues internes Crate `niwoe-sys` (Passwortpuffer,
Absturzprotokoll, shm, atomarer Schreiber, Einzelinstanz-Sperre, Heap);
ein `Exec`-Parser nach Spezifikation in `niwoe-app-catalog`; Programmliste
nach Desktop-ID; `present_popup_card`; `NiwoeShell` von 210 auf 37 Felder
(Teilzustände unter `wayland/shell/`, Flächen als `LayerSlot` in
`wayland/layer_slot.rs`); `press_key`, `draw_launcher`,
`dispatch_settings_action`, `configure`, `Layers::create` und
`draw_calendar_popup` in benannte Schritte zerlegt. Noch lang:
`draw_panel` (166), `handle_panel_click` (145), `control_center_key` (122),
`draw_desktop_menu` (110), `poll_settings_refresh` (101).

In der VM geprüft (drei Runden, Builds `361d790`, `8ef627d`, `7ff90b3`,
ohne Passwort, also ohne Entsperren und ohne `zyklen.sh`): Sperren über
`loginctl lock-session`, vor Suspend (s2idle, nach dem Aufwachen gesperrt)
und im Leerlauf (erst sperren, dann Monitore aus); Neusperre nach
`kill -9`; swayidle-Neustart; Benachrichtigungsgrenzen; Tray mit
Objektpfad (nm-applet) samt Linksklick; polkit-Dialog mit „Befehl“ und
„Aktion“; zweite Shell endet mit Exit 4; alle 14 Einstellungsseiten mit je
einer Aktion; Bildschirm-Probe nach Absturz zurückgenommen; Monitor aus und
an (auch mit offenem Hub und gesperrt); Wächter; Uhr nach Zeitänderung.
In der ersten Runde gefunden und behoben: Absturzschleife der Sperre bei
geschlossenem Terminal (Log-Schreibfehler), Tray mit Objektpfad, fehlende
Befehlszeile im polkit-Dialog (polkit 127 schickt sie nicht, jetzt aus
`/proc/<caller-pid>/cmdline`), zweite Shell.

Danach behoben (`7987157`, `2dd48d2`): Der Kalender und das
Arbeitsbereich-Popup schließen bei einem Klick daneben, bei Fensterfokus
und beim Wechsel des Arbeitsbereichs (Tastatur jetzt „on-demand“ statt
exklusiv); die Reiter-Symbole bleiben nach einem Designwechsel. In der VM
gesehen: Kalender öffnet, Esc ohne vorherigen Klick und ein Klick auf den
Hintergrund schließen ihn. Nicht in der VM geprüft: Reiter-Symbole nach
Designwechsel, Pfeiltasten im Arbeitsbereich-Popup.

Nachlauf am 19.12.2026 abends (`a0617bb`, `77bae18`, `1838ddb`):

- `tools/vm/zyklen.sh 2` mit dem Stand `1838ddb`: 28 Zyklen, 0 mit Fehler
  (sperren, falsches Passwort, Monitor aus, Leerlauf, Absturz von Sperre und
  Shell, Maus beim Sperren und Abschalten, echter Leerlauf über swayidle).
  Das VM-Passwort liegt auf dem Host in `~/.config/niwoe-vm.env`.
- Grafikfehler `GL_INVALID_VALUE in glTexSubImage2D`: Ursache ist niri
  26.04 (smithay begrenzt gesammelten Schaden nicht auf die neue
  Puffergröße; upstream im Juli 2026 behoben). Die Shell löst ihn bei
  gebrochener Skalierung aus, weil ihre Puffer die Größe wechseln; ihre
  Angaben sind korrekt. Keine Änderung im Repo.
- Hängendes Herunterfahren (Punkt 9): ohne Suspend sechs Neustarts ohne
  Hänger. Nach s2idle hängt virtio-gpu/virgl in der VM (auch ohne
  NIWOE-Prozesse). Suspend ist in der VM abgeschaltet
  (`/etc/elogind/sleep.conf.d/niwoe-vm.conf`, siehe `login-und-boot.md`)
  und nur auf echter Hardware prüfbar.
- Wächter: Endet niri, endet die Shell mit Exit 3 und der Wächter hört auf
  (vorher Neustarts mit Pausen bis 60 s).
- WLAN-Namen, die nmcli als Option läse, werden über die BSSID verbunden.
  Nicht gegen ein echtes Netz geprüft: Der Void-Kernel hat kein
  `mac80211_hwsim`, WLAN bleibt in der VM untestbar.
- Geprüft: Reiter-Symbole nach Designwechsel; Arbeitsbereich-Popup (öffnet
  über den „+N“-Chip bei Überlauf) mit Tastatur; Kalender schließt bei
  Fensterklick und Arbeitsbereichswechsel.
- Entscheidung des Nutzers: Die Spitze von rund 100 MB beim Verkleinern
  eines 4K-Hintergrundbilds ist in Ordnung.

Nachlauf am 20.12.2026 (`d9da41b` bis `a5a8070`):

- Schalter „Sperren im Leerlauf“ auf der Energie-Seite (`d9da41b`): Chips
  An/Aus wie die übrigen Einstellungen, gespeichert als `[general]
  lock_on_idle`, swayidle startet sofort neu. Damit die Seite noch in die
  kleinste Fläche (1040×700) passt, stehen die fünf Sitzungsaktionen jetzt
  in zwei Spalten, ihre Hinweise sind kürzer („Zweimal wählen zum
  Ausführen“, „Erneut wählen zum Bestätigen“). In der VM gesehen: Schalter
  sichtbar, per Maus aus und per Tastatur (Umschalt+Tab, Enter) wieder an,
  `config.toml` ändert sich, swayidle läuft danach ohne bzw. mit
  `niwoe-lock -f` im Leerlaufbefehl. Steht wieder auf an.
- Überschrift des Arbeitsbereich-Popups (`08f888b`): Ursache war
  `draw_card_title`, das jeden Titel auf die Standardbreite 280 statt auf
  die Breite der Karte (320) beschnitt. In der VM gesehen: Popup über „+3“
  zeigt „Arbeitsbereiche · Pfeile wählen, Enter öffnet“ vollständig. Der
  Titel ist 278 von 288 möglichen Pixeln breit; eine breitere
  Theme-Schrift könnte ihn wieder kürzen.
- Lange Funktionen in benannte Schritte zerlegt, ohne Verhaltensänderung:
  `draw_panel` 166 → 34 Zeilen (`dd6fa3b`), `handle_panel_click` 145 → 59
  (`263e90b`), `control_center_key` 122 → 44 (`a31facc`),
  `draw_desktop_menu` 110 → 32 (`04936ed`), `poll_settings_refresh` 101 →
  13 (`a5a8070`); längster neuer Teilschritt 53 Zeilen (`paint_panel`).
  Neue Tests für die herausgelöste Logik. In der VM gesehen: Leiste mit
  Uhr, Statusgruppe und Arbeitsbereichen; Klicks auf Uhr, Status, Sitzung,
  Glocke, Arbeitsbereich, Hub, Suche, Fensterchip und „+3“ samt Blättern
  und Wechsel; Kontrollzentrum mit F8, Pfeilen, Tab, Umschalt+Tab, Enter
  und Esc (auch Esc schließt erst die Modusliste der Anzeige);
  Desktop-Menü per Rechtsklick, Pfeilen, Untermenü und Esc; Audio-Seite
  folgt `niwoe-ctl volume`; Anzeige- und Hintergrund-Seite laden. Eine
  Tray-Anwendung lief nicht, Tray-Klicks sind daher nicht erneut geprüft.
  `tools/vm/zyklen.sh 1`: 14 Zyklen, 0 mit Fehler.
- Lautstärke, die außerhalb der Shell (`wpctl`) geändert wird, zeigt die
  Audio-Seite erst beim nächsten Öffnen; das war vorher genauso (kein
  Polling).

Offen nach dem Audit:

- Echte Hardware: Aufwachen der Monitore, Suspend, NVIDIA, mehrere
  Bildschirme, WLAN (Liste, Passwortdialog, Netz mit führendem `-`),
  Touchpad, Bluetooth, Drucker.
- Void: polkit 127 gegen die gemeldeten CVEs im Helfer prüfen; Plymouth,
  greetd und die übrigen Pakete sind nicht gegen CVEs geprüft.
- Kleinkram: `outputs_changed` zeichnet die
  Anzeige-Seite einmal in alter Größe; Signalstärke im WLAN-Menü nur so
  frisch wie das letzte Öffnen (nmcli meldet Änderungen nicht).
- Speicher, nicht nötig für das Ziel: Vollbildflächen von Hub und Menü nur
  zum Abfangen von Klicks; Symbole im Hub legen pro Bild ein Pixmap an.
- Lesbarkeit: Der Code ist im Audit gewachsen (62.999 → rund 68.400
  Rust-Zeilen), nicht geschrumpft.
- In der VM: Programme unter `/usr/local/bin` sind der Stand `7b88a27`,
  ältere liegen als `*.vor-audit`, `*.audit-1`, `*.audit-2`, `*.audit-3`
  (Stand `1838ddb`) und `*.audit-4` (Stand vor `de732e8`) daneben;
  `libnotify` installiert; tuigreet umgestellt (alte Datei
  `/etc/greetd/config.toml.vor-audit`); Suspend abgeschaltet.

Boot und Login (Entscheidung des Nutzers, 20.12.2026):

- Der Entwurf „NIWOE Boot und Login“ ist abgenommen und steht in
  `DESIGN.md`, Abschnitt „Boot und Login“. Gebaut ist davon nichts: In der
  VM laufen weiter tuigreet und das Plymouth-Thema `spinner`.
- Dazu gehört der Bootmanager wie bei Fedora: kein Menü, stiller Start,
  keine Kernelausgaben. Offen ist dabei runit (Meldungen der Stufen 1 und
  3 hinter dem Boot-Bild) und das Menü nach einem fehlgeschlagenen Start.
- Zu bauen: Plymouth-Thema, dessen Bilder aus `niwoe-tokens` erzeugt
  werden; eigener Login über greetd mit dem Zeichencode der Sperre
  (tuigreet bleibt Notlösung); GRUB-Einstellungen. Danach Test in der VM
  (Wunsch des Nutzers). Der Übergang von der Firmware ohne Flackern lässt
  sich nur auf echter Hardware mit UEFI prüfen.

Einstellungen: Inhaltskarte immer gleich groß (Entscheidung des Nutzers,
20.12.2026):

- Die getönte Karte einer Einstellungsseite war so hoch wie ihr Inhalt und
  sprang beim Wechsel der Seite. Jetzt füllt sie auf jeder Seite die ganze
  Fläche unter dem Kopf, unten mit demselben Abstand wie seitlich
  (`content_pad`, 32) (`de732e8`). Jede Seite hat genau eine Karte; die
  Design-Seite nutzt jetzt denselben Baustein, das Token
  `appearance_group_height` ist entfernt.
- Folge: Listen mit Seiten zählen ihre Zeilen gegen die feste Karte und
  zeigen auf 1040×700 eine Zeile weniger als bisher (z. B. Anzeige-Modi 1
  statt 2, Standard-Apps 3 statt 4, Hintergründe 4 statt 6); auf
  1200×820 nur Bluetooth und Audio je eine weniger. Vorher reichten diese
  Listen bis an den unteren Rand der Hub-Karte. Die Energie-Seite rückt
  ihre Abschnitte 8 statt 16 Pixel auseinander, sonst passt sie nicht in
  die kleinste Fläche.
- Tests: alle Seiten haben in 1200×820 und 1040×700 dasselbe Rechteck,
  unten derselbe Abstand wie rechts; kein Element verlässt die Karte oder
  wird gestaucht (auch auf allen Seiten der vollen Listen); leere Fläche
  der Karte nimmt keinen Klick an.
- Nebenbei (`7b88a27`): Zeilen und Fußlink der kleinen Popups richten sich
  nach der Breite ihrer Karte statt nach 280; im 380 breiten Netzwerk-Popup
  sitzt „Netzwerkeinstellungen ›“ jetzt am rechten Rand.
- Gebaut und getestet (fmt, clippy, `cargo test`). In der VM gesehen
  (1920×1080, Karte 1200×820): alle 14 Seiten in hell und dunkel, Karte
  überall gleich, unten wie seitlich rund 32 Pixel. Energie: Leerlauf-Chip
  per Klick auf 10 min, Klick in die leere Karte ohne Wirkung, per Tab und
  Enter zurück auf 5 min. Anzeige: Modusliste per Klick auf und zu, per
  Tab und Enter auf, Esc zu. Die Leiste-Seite hat keine getönte Karte und
  bleibt wie sie ist. Das Netzwerk-Popup ist in der VM nicht angesehen.
- Beobachtet, nicht behoben: Esc auf einer Einstellungsseite führte in der
  VM zur Leiste-Seite statt zum Hub, nachdem die Leiste-Seite vorher
  besucht war. Einmal schloss sich der Hub beim schnellen Wechsel
  Benutzer → Updates; danach nicht wieder.

Stand Boot und Login am 20.12.2026 mittags:

- `niwoe-greeter` ist gebaut (Commits `cc46091` bis `ebeff8d`): eigener
  Login über greetd, Zeichencode mit der Sperre geteilt im neuen Crate
  `niwoe-scene`, Tokens `Boot` und `Login`. 898 Tests grün, Bilder aller
  Zustände offscreen erzeugt und angesehen. **Unter einem Compositor und
  unter greetd noch nie gelaufen**; der Test in der VM steht aus.
- Abweichungen und Annahmen des Logins: Karte nur auf dem ersten Ausgang
  (die Sperre zeichnet sie auf jedem); ohne Benutzer in der Liste keine
  Anmeldung (keine Namenseingabe); Text außer der Wortmarke in Adwaita Sans
  wie die Sperre, nicht Inter wie die Shell; Verhalten von greetd 0.10.3
  nach `start_session` aus den Quellen gelesen, nicht gemessen.
- In Arbeit (eigener Zweig, VM): NIWOE-`config.kdl` für niri mit deutschen
  Titeln an jedem Tastenkürzel, `greeter.kdl`, Plymouth-Thema, stiller
  Start mit GRUB und runit.
- Entscheidungen des Nutzers: niri ist der Compositor des Logins; niri
  bekommt bei der Installation eine Konfiguration von NIWOE; Seite
  „Tastenkürzel“ im Hub unter „Eingabe“ (nur anzeigen), mit Treffern in der
  Hub-Suche und Einstieg auf der Startseite, gelesen aus der geltenden
  niri-Konfiguration mit einem eigenen Leser für `binds` (keine neue
  Abhängigkeit); niris eigene Kürzel-Übersicht bleibt aus.

Stand am 20.12.2026 nachmittags:

- Systemteil ist in `main` (`d465120`): `system/niri/config.kdl` und
  `greeter.kdl`, `system/session/`, Plymouth-Thema, stiller Start mit GRUB
  und runit. In der VM gesehen, vom Nutzer im Viewer gesehen („der Boot
  sieht sehr gut aus“). Einzelheiten in `login-und-boot.md`. Die VM hat
  eine VNC-Ausgabe (127.0.0.1:5977) nur zum Aufnehmen von Bildfolgen; sie
  bleibt in der VM und gehört nicht in den Installer.
- Seite „Tastenkürzel“ (`2ec5929`, `c8d44b1`, `5765898`): gebaut, Tests
  grün, Bilder offscreen angesehen; **in der VM noch nicht gesehen**.
- Statusmenü mit allen fünf Sitzungsaktionen und Kennzeichnung eines
  wartenden Neustarts (`7e80aa7`, `59db5d5`, `cc1bafb`): gebaut, Tests
  grün (943), Bilder offscreen angesehen; **in der VM noch nicht
  gesehen**. Offen: Ausschalt-Symbol ohne Rot bestätigen lassen; Vergleich
  bei absichtlich älterem (LTS-)Kernel.
- In Arbeit (eigener Zweig, VM): erster echter Lauf von `niwoe-greeter`
  unter greetd; Login folgt dem Modus des Benutzers; eigenes
  Hintergrundbild im Login.

Entscheidungen des Nutzers vom 20.12.2026:

- Pakete `brightnessctl` und `playerctl` dürfen dazu (Helligkeits- und
  Medientasten). Die Shell schreibt `generated/appearance.kdl`, damit der
  Fokusrahmen dem Modus folgt. `boot_success` gilt ab dem Login-Bildschirm.
  Noch nicht umgesetzt.
- Sperre und Login nutzen Inter wie die Shell (Ersatz Adwaita Sans). Noch
  nicht umgesetzt.
- Der Login folgt dem Modus des Benutzers ohne Rückfrage. Das eigene
  Hintergrundbild zeigt er nur nach getrennter Bestätigung: Schalter auf
  der Seite „Hintergrund“, dauerhaft, anfangs aus, ohne Root-Passwort.
  Abgelegt wird nur die weichgezeichnete, kleine Fassung. Sonst gilt ein
  Bildwechsel überall gemeinsam.
- Updates installieren bleibt in Phase 5 (mit Snapshot).
- Grafischer Paketmanager: neu in Rust, als Bereich des Hubs („der Hub ist
  die Zentrale“), optisch aus `niwoe-ui` und den Tokens. Vorlage ist der
  eigene Meridian Store des Nutzers (github.com/quompacc/meridian-store):
  übernommen werden Rechte-Modell und der kleine Rust-Dienst mit polkit und
  D-Bus (auf xbps umgestellt), nichts vom C++/QML-Teil, kein Flatpak, kein
  AUR. Reihenfolge: in Phase 5 der Dienst für Updates, danach der Store als
  eigene Phase, der Katalog (Symbole, Kategorien, Beschreibungen; Void
  liefert keine AppStream-Daten, ungeprüft) in `niwoe-os`. Vor dem Bau ein
  Entwurf zur Abnahme.

Store im Hub (Entscheidungen des Nutzers, 20.12.2026):

- Der Entwurf „NIWOE Store im Hub“ ist abgenommen („sieht gut aus“): ein
  Bereich „Programme“ in der breiten Hub-Karte wie die Einstellungen, mit
  Entdecken, Installiert, Aktualisierungen und Kategorien links; Detailseite
  mit Quelle und „signiert“; Treffer „Im Store“ in der Hub-Suche. Gebaut
  ist davon nichts.
- Aktualisierungen ziehen ganz in diesen Bereich um. Der Eintrag „Updates“
  in den Einstellungen entfällt, sobald der Bereich gebaut ist (bis dahin
  bleibt die heutige Seite). Die Hub-Suche führt bei „update“ dorthin; die
  markierte Kachel „Neu starten“ und der Punkt in der Leiste bleiben
  Hinweise.
- kitty ist das Terminal, mit dem Verhalten aus den Dotfiles des Nutzers,
  die Farben aber aus dem Shell-Design (umgesetzt, siehe oben).
- Offen: JetBrains Mono gibt es in den Void-Repos nicht als eigenes Paket
  (nur im sehr großen `nerd-fonts-ttf`); kitty nutzt in der VM DejaVu Sans
  Mono. Das Boot-Bild mit Inter ist inzwischen gebootet gesehen (oben,
  „Reste“).

### Audit: Befunde (19.12.2026, vor der Behebung)

Sechs Prüfläufe über den Code, dazu `cargo audit` und `cargo deny`
(beide vom Nutzer freigegeben und auf dem Host installiert). „Bestätigt“
heißt: im Code oder in der VM nachgesehen. Alles andere ist ein Befund aus
dem Prüflauf und vor dem Beheben nachzuprüfen. Die Freigabe zum Beheben
steht aus.

Hoch:

- H1 Keine Sperre vor dem Schlafen und keine im Leerlauf: nichts hört auf
  `PrepareForSleep` oder `Lock` von logind; swayidle schaltet nur die
  Monitore ab (`system_power.rs`, `idle.rs`). Bestätigt.
- H2 Tray-Symbole: `IconName` mit absolutem Pfad wird ungeprüft und ohne
  Größengrenze im Hauptfaden gelesen (`icons/cache.rs:49`,
  `icons/loader.rs:285`); Namen mit `../` verlassen den Symbolordner.
  Bestätigt.
- H3 niri-IPC ohne Zeitgrenze im Hauptfaden (`niwoe-niri/src/lib.rs`,
  `send_on`): hängt niri, hängt die Shell. Bestätigt.
- H4 Übersprungene niri-Ereignisse (`lib.rs:135-143`) können später in
  `EventStreamState::apply` von niri-ipc eine Panik auslösen
  (Versionsabstand). Das Überspringen ist bestätigt, die `expect` in
  niri-ipc nicht.
- H5 Uhr geht nach dem Aufwachen bis zu einer Minute nach
  (`wayland/tick.rs:63`, Zeitgeber auf `Instant`). Bestätigt, schon bekannt.

Mittel, Sperre: Passwort wird bei Esc und nach Fehlversuch nicht
überschrieben (`main.rs:388`, `runtime.rs:114`, bestätigt); kein Schutz
gegen Core-Dumps; PAM-Benutzer aus `$USER`; Hintergrundbild ohne
Größengrenze im Sperrprozess; abgelehnte Neusperre nach Absturz beendet den
Wächter (Reihenfolge bei niri ungeprüft).

Mittel, Eingaben von außen: Absturzprotokolle unter festem Namen in `/tmp`
(Shell und polkit-Agent, bestätigt; in der VM `fs.protected_symlinks=1`,
`fs.protected_regular=0`); Benachrichtigungen ohne Längengrenze,
Zeilenumbruch quadratisch, `replaces_id` fremder Programme; der
polkit-Dialog zeigt weder Befehlszeile noch Aktions-ID.

Mittel, Stabilität: Tray-Menü, OSD und Schnelleinstellungen teilen eine
Ebene ohne gegenseitigen Ausschluss; `bluetoothctl`/`lpstat` ohne
Zeitgrenze (Seite bleibt hängen, `lpstat` läuft beim Start im Hauptfaden);
Wächter gibt nach fünf Abstürzen oder einem Fehler vor `report()` endgültig
auf (`guard.rs`, bestätigt); der niri-Ereignisstrom verbindet sich nicht
neu; eine Bildschirm-Probe überlebt einen Absturz; der Tray-Watcher
entfernt nie Einträge; nmcli-Abfrage alle 2 s im Hauptfaden bei offenem
Netzwerk-Popup (auch Regel 5).

Niedrig: polkit-Agent prüft den Absender nicht (in der VM erlaubt die
D-Bus-Richtlinie nur `polkitd` das Senden an die Agenten-Schnittstelle,
also nur Absicherung), Dialog nimmt sofort Tasten an, Cookie im Log;
Steuer-Socket: langsamer Client hält die Shell an, Startwettlauf; zwei
abweichende `Exec`-Parser; `Hidden=true` im Benutzerordner wirkt nicht;
Enter vor `Locked`; temporäre Dateien ohne `O_EXCL`/fsync; Dekodieren ohne
Größengrenzen; swayidle wird nach einem Ende nicht neu gestartet.

Abhängigkeiten (`cargo audit`, bestätigt): `serde_json` 1.0.149 (3,
niri-Ereignisstrom), `ruzstd` 0.7.3 (1, `icons/rcc.rs`), `quick-xml`
0.39.3 (2, nur beim Bauen über `wayland-scanner`). Unsound mit Korrektur:
`anyhow`, `event-listener`, `memmap2`, `rustix`, `tokio`. Unbetreut:
`ttf-parser`, `zvariant`, `zvariant_derive`, `zbus_names`.

Void-Pakete: polkit 127_1 (aktuell 128; zwei gemeldete CVEs im Helfer,
Void hat keinen Patch dafür, Stand von 127 offen), pam 1.5.3_4 (aktuell
1.7.4; `pam_access` steht in `/etc/pam.d/system-login`). niri und tuigreet
aktuell. Plymouth, greetd und die übrigen Pakete (NetworkManager, PipeWire,
dbus, Portale, freetype, fontconfig, swayidle, xwayland-satellite) sind
nicht geprüft.

Speicher (Schätzungen, nicht gemessen): Zeichenpuffer in Bildschirmgröße
bleiben nach dem Schließen liegen (`render_scratch.rs`), der shm-Pool
schrumpft nie, Hintergrundbild in 4K dekodiert, Schriften mehrfach geladen.

Code sparen: shm-Puffer in Sperre und polkit-Agent doppelt, Wächterlogik
doppelt, `write_atomic` doppelt, ähnliche Popup-Module.

In Ordnung: kein `sh -c`; WLAN-Passwort über stdin; KDL-Maskierung;
`niri validate` vor dem Ersetzen; Exit 0 der Sperre nur nach echter
Entsperrung; Monitor abziehen hält gesperrt; Vorschau der Sperre nur im
Testcode; Steuer-Socket mit festen Befehlen; Doppel-Fork.

## Phase 4: Neues Design (19.12.2026, freigegeben)

Gepusht bis `7c877d3`, danach nur lokal. In der VM gesehen, in Dunkel und
Hell, nicht auf echter Hardware.

Fertig:

1. Blaue Paletten für Dunkel und Hell, Auswahl in den Einstellungen
   (Darstellung › Design), Start im gespeicherten Modus.
2. Glas: Tönung aus den Tokens, Unschärfe über `ext-background-effect-v1`
   von niri. Für das Protokoll ist bei `wayland-protocols` das Feature
   `staging` an (gleiches Crate wie vorher).
3. Leiste als drei Inseln (Hub, Pillen, Titel · Uhr · Status, Glocke,
   Sitzung). Fehlende Bluetooth- und Leistungskacheln sind ausgeblendet.
4. Benachrichtigungen: Glocke mit Zahl, Toasts als Glaskarten mit
   Restzeitbalken, Verlauf mit „Nicht stören“ und „Alle löschen“.
5. Hub nach Runde 4 (`368164f`): Suche, Programme, offene Fenster, „Dieses
   Gerät“. Die alte Befehlspalette und das Landschaftsbild sind entfernt.
   Standard-Programme heißen jetzt Terminal (foot), Browser, Dateien.

In der Test-VM geändert: Autologin auf tty1 (alte Datei
`/etc/sv/agetty-tty1/conf.vor-autologin`), `papirus-icon-theme` installiert.

6. GTK und Qt angeglichen (siehe `DESIGN.md`, „GTK- und Qt-Programme“). In
   der VM gesehen: gtk3-widget-factory, adwaita-1-demo, qt5ct und qt6ct in
   Dunkel und Hell; GTK3 und libadwaita wechseln den Modus im Lauf mit.
   Die Shell setzt die Umgebung über `generated/environment.kdl`, die
   D-Bus-Aktivierung und für alles, was sie selbst startet.

Für die NIWOE-niri-Konfiguration (später in `niwoe-os`):
`include optional=true "generated/environment.kdl"` und
`spawn-at-startup "niwoe-shell"`. Pakete, die dafür gebraucht werden und
vom Nutzer am 19.12.2026 als feste Abhängigkeiten freigegeben: `qt5ct`,
`qt6ct`, `font-inter`, `papirus-icon-theme` (kommen ins Metapaket).

In der Test-VM geändert (zusätzlich): `/etc/pam.d/niwoe-lock` aus dem
Repo installiert. `qt5ct`, `qt6ct`, `font-inter` und die
GTK-Demos installiert; niri startet die Shell selbst. tty1 wartet jetzt auf
elogind (`/etc/sv/agetty-tty1/conf`): Ohne das hängte elogind `/run/user`
nach dem Autologin neu ein und verdeckte `/run/user/1000`, die Shell fand
den Wayland-Socket nicht. Gilt genauso für greetd.

7. Sperrbildschirm geprüft (VM, 19.12.2026): falsches Passwort, Monitor
   aus und wieder an, zweite Sperre, Absturz (`kill -9`). Die Sitzung blieb
   in jedem Fall gesperrt, das richtige Passwort entsperrte danach.
   Gefunden und behoben:
   - Beim Abschalten eines Monitors beendete sich `niwoe-lock` (EAGAIN
     beim Lesen galt als Fehler). Die Sitzung blieb gesperrt, aber ohne
     Passwortfeld.
   - Ein Monitor, der während der Sperre dazukam, bekam keine Sperrfläche;
     ein entfernter wurde nicht aufgeräumt.
   - Die Hauptschleife fragte alle 20 ms ab. Jetzt weckt der PAM-Faden sie
     über eine Pipe; im Leerlauf 0 Aufwachvorgänge.
   - Nach einem Absturz half nur eine Konsole. Jetzt startet ein kleiner
     Wächterprozess (`guard.rs`) die Sperre neu, bis entsperrt ist; eine
     abgelehnte zweite Sperre (Exit 2) wird nicht wiederholt.
   - PAM-Dienst `assets/pam.d/niwoe-lock` (`auth include login`, wie
     swaylock auf Void); ohne ihn galt die Regel `other`. Gehört später ins
     Paket nach `/etc/pam.d/`.
   Nicht geprüft: echter zweiter Monitor, Suspend, echte Hardware. Das
   Aussehen ist noch das alte (Karte „NIWOE Desktop“, feste Maße im Code).

8. Bildschirm aus und wieder an (VM, `niri msg output … off/on`, auch
   gesperrt): Vorher schloss niri alle Flächen der Shell, und die Shell
   beendete sich (beim ersten Mal nach einem Protokollfehler, danach
   absichtlich, weil die Leiste geschlossen war). Jetzt legt sie alle
   Flächen neu an, sobald wieder ein Bildschirm da ist, und zeichnet auch
   das Hintergrundbild neu. Zweimal hintereinander und mit Sperre davor
   geprüft. Nicht geprüft: echter Monitor abziehen, mehrere Monitore.

9. Shell und Sperre laufen unter einem Wächterprozess (Crate `niwoe-guard`):
   Stürzt die Shell ab, startet er sie neu (ohne Autostart erneut zu
   starten); gewolltes Beenden (SIGTERM) und fünf schnelle Abstürze in Folge
   beenden ihn. Kalender, Arbeitsbereiche, Desktop-Menü und WLAN-Dialog
   warten nach dem Schließen auf niris Configure (vorher Protokollfehler
   bei schnellem Wechsel Hub → Kalender). In der VM geprüft.

Entscheidungen des Nutzers vom 19.12.2026 (Runde 5 im Vergleichs-Artifact,
Seite „Runde 5“): Sperrbildschirm, Einstellungen und Statusmenü bekommen die
Optik des Hubs (Glaskarte, Pillen-Suche, Großbuchstaben-Überschriften,
Kacheln). Die Einstellungen werden eine große Glaskarte statt Vollbild.
Glas und der leichte Schatten aus den Entwürfen fehlen in der Shell und
sollen kommen.

Offen in Phase 4:

- Runde 5 umsetzen: Einstellungen als Glaskarte. Statusmenü nach Entwurf
  erledigt am 19.12. (in der VM geprüft, hell nur in der Vorschau). Dabei
  behoben: Sitzung blieb nach Bildschirmwechsel in niri gesperrt, Sperren
  nach geschlossenem Hub beendete die Shell, Einstellungen aus dem
  Statusmenü schlossen sich sofort.
  Erledigt am 19.12.: Sperrbildschirm nach Entwurf (weichgezeichnetes Bild,
  Uhr mit Minutentakt, Glaskarte, Zustände), in der VM geprüft. Netz und Akku
  stehen seit dem 19.12. rechts unten in der Fußzeile wie im Entwurf
  („Verbunden“ · „Netzbetrieb“ bzw. „72 % · lädt“). Gelesen aus `/sys`
  (Crate `niwoe-sysfs`, nur std, gemeinsam mit der Shell) beim Minutentakt
  der Uhr, also ohne weiteres Aufwachen. „Verbunden“ heißt: eine echte
  Schnittstelle ist laut Kernel oben; ob es eine Adresse oder Internet gibt,
  sieht die Sperre bewusst nicht (kein nmcli, kein D-Bus in der Sperre).
  Bild über die Vorschau geprüft (die VM macht derzeit keine Bildschirmfotos
  der Sperre), Sperren und Entsperren in der VM mit 14 von 14 Zyklen.
  Erledigt am 19.12.: weiche Schatten nach den Entwürfen (`Elevation`
  ISLAND/CARD), dünneres Glas (Leiste getrennt gemessen, gedämpfter Text auf
  Glas angehoben): über dem Bergsee Leiste 78 %, Karten 87 % statt 95 %.
  Annahme: Der Nutzer hatte zwischen „Messung pro Fläche + hellerer Text“
  und „dunkleres Standardbild“ nicht gewählt; umgesetzt ist das Erste.
- Runde 6 (Nutzer, 19.12.2026, Variante B aus dem Vergleichs-Artifact,
  Seite „Runde 6“): Der Hub ist die Zentrale. Die Einstellungen sind keine
  eigene Karte mehr, sondern Seiten des Hubs. Erledigt am 19.12., in der VM
  geprüft (Full HD und 1280 × 800):
  - Der Hub wird für die Einstellungen breiter (1040 bei 1280 × 800, höchstens
    1200 × 820) und bleibt unter der Leiste. Kein zweiter Layer-Aufbau mehr;
    ein Seitenwechsel ist nur Neuzeichnen.
  - Kopf jeder Seite: „‹ Hub“, die Suchpille des Hubs, Ortszeile
    („Einstellungen · Geräte“) und Titel. Esc und „‹ Hub“ führen zur
    Startseite.
  - Startseite: Zeile EINSTELLUNGEN mit Design, Hintergrund, Anzeige,
    Netzwerk, Audio, Energie und „Alle Einstellungen ›“ (auch mit Tastatur);
    die eigene Einstellungskachel unter den Programmen entfällt.
  - Alle Seiten zeichnen auf dem Glas des Hubs: durchscheinende Flächen,
    Glasrand, Gruppentitel in kleinen Großbuchstaben. Durchscheinende
    Flächen zeigen Hover, Gedrückt und Auswahl über mehr Deckkraft.
  - Die Leiste-Seite teilt Kopf, Glas und Zurück-Knopf mit den
    Einstellungen (`glass_kit::page_head`).
  - Stabilität: `tools/vm/zyklen.sh` nach jedem Schritt, 14 von 14 Zyklen
    ohne Fehler.
  Beobachtet, für den Audit: Direkt nach dem Start der Shell fehlte in der
  Leistenvorschau einmal die Uhr (Vorschau vermutlich vor dem ersten Takt
  zwischengespeichert); beim nächsten Öffnen war sie da.
- Helle Variante geprüft am 19.12.: Hub, Unterseiten, Statusmenü und
  Programmliste in der VM, Sperrbildschirm über die Vorschau
  (`NIWOE_LOCK_THEME=light`, niri macht gesperrt keine Bildschirmfotos;
  `NIWOE_LOCK_WALLPAPER` braucht einen absoluten Pfad, sonst zeigt die
  Vorschau das Ersatzbild).
  Lesbar, Glas sichtbar, keine Änderung nötig. Dabei behoben: die
  Hub-Listen nannten Esc „schließen“, es führt aber zurück.
- Sperrbildschirm: Name der Belegung jetzt deutsch („Deutsch“,
  „Deutsch (ohne Akzenttasten)“); unbekannte Namen bleiben wie von xkb.
  In der VM installiert, 14 von 14 Zyklen ohne Fehler.
- Hintergründe (Nutzer, 19.12.2026): Standard sind jetzt die Quompass-Bilder
  (TwistGreen) aus den Entwürfen, dunkel und hell, dazu die helle invertierte
  Fassung als Auswahl (`assets/wallpapers/README.md`). In der VM über Hub,
  Einstellungen, Statusmenü und Sperrbildschirm in beiden Modi geprüft.
- Behoben (Nutzer, 19.12.2026): Das Kontextmenü des Desktops ging bei einem
  Klick daneben nicht zu. Offen deckt seine Fläche jetzt den ganzen
  Bildschirm ab wie der Hub; ein Klick neben die Karte schließt es, auch
  über Fenstern und der Leiste, ein Rechtsklick daneben setzt es um.
  Ebenso schließt es, wenn ein Fenster den Fokus bekommt oder der
  Arbeitsbereich wechselt. Dabei gelernt: niri vergisst beim Ausblenden einer
  Ebene Tastatur und Exclusive Zone, die Shell setzt beides bei jedem
  Öffnen; das Menü nimmt die Tastatur, darum meldet niri dann kein
  fokussiertes Fenster. In der VM geprüft (Desktop, Leiste, Fenster,
  Pfeiltasten, Esc, Untermenü, Einträge), 14 von 14 Zyklen ohne Fehler.
- Arbeitsbereiche (Nutzer, 19.12.2026, Entwurf Runde 7 mit kompakter
  Leiste abgenommen), gebaut und in der VM geprüft:
  - Seite „Arbeitsbereiche“ unter PROGRAMME: hinzufügen („Bereich N“),
    umbenennen (tippen, Enter/Esc), nach vorn, löschen; Programme zuweisen
    und herausnehmen, Auswahl seitenweise. Ein Programm gehört zu höchstens
    einem Bereich; höchstens 9 Bereiche mit je 6 Programmen; reine Zahlen
    als Namen sind gesperrt (niri läse sie als Position).
  - Gespeichert in `config.toml` (`[workspaces]`), für niri in
    `generated/workspaces.kdl` (`workspace "…"` plus Fensterregeln
    `match app-id="(?i)^…$"` / `open-on-workspace`). app-id = StartupWMClass
    der .desktop-Datei, sonst ihr Name.
  - Die niri-Konfiguration muss `include optional=true
    "generated/workspaces.kdl"` enthalten (in der VM ergänzt, Sicherung
    `config.kdl.vor-workspaces`); fehlt sie, warnt die Shell im Log.
  - niri setzt Bereiche, die beim Neuladen einen Namen bekommen, nach vorn;
    die Shell schiebt die benannten danach per IPC in die Reihenfolge der
    Seite. Umbenennen geht zuerst per IPC an niri, damit die Fenster im
    Bereich bleiben. Gelöschte Bereiche verlieren nur den Namen.
  - Leiste: Reiter mit Nummer und Programmsymbol statt der Pillen.
  - Nicht gebaut aus dem Entwurf: die Schalter „Zum Programm wechseln“
    (niri wechselt beim Öffnen bereits auf den Bereich) und „Leere behalten“
    (benannte Bereiche bleiben bei niri ohnehin). Ziehen zum Umsortieren ist
    durch „Nach vorn“ ersetzt. Esc auf der Detailansicht führt zur
    Übersicht zurück (Nutzer, 19.12.2026), ein zweites Esc zum Hub.
  - In der VM sind weder Firefox noch Thunar installiert; geprüft mit foot,
    GTK-Demo und Icon Editor. 14 von 14 Zyklen ohne Fehler.
- Ursprünglicher Plan (Nutzer, 19.12.2026): Seite „Arbeitsbereiche“ in den Einstellungen.
  Arbeitsbereiche hinzufügen und löschen, und einem Arbeitsbereich Programme
  zuweisen (z. B. 2 = Firefox, 3 = Dateimanager), die dort immer öffnen.
  Plan: niri kennt benannte Arbeitsbereiche (`workspace "…"`) und
  Fensterregeln (`match app-id=…` mit `open-on-workspace "…"`). Die Shell
  schreibt beides nach `generated/workspaces.kdl`, eingebunden wie die
  übrigen `generated/*.kdl`. Programme werden aus der App-Liste gewählt
  (app-id aus der .desktop-Datei, `StartupWMClass` falls vorhanden).
  Vorher ein Entwurf im Vergleichs-Artifact. Reihenfolge: nach der hellen
  Variante.
- greetd mit tuigreet, Plymouth und runit: in der VM eingerichtet und
  gesehen (19.12.2026), Details in `docs/login-und-boot.md`. Plymouth
  vorerst mit dem Thema „spinner“; ein eigenes NIWOE-Thema ist offen.
- Hub: Rechtsklick auf Programme (Anheften) fehlt noch, wie schon vorher
  im Hub.
- Messwerte: für Phase 4 in `docs/messwerte.md` nachgetragen (19.12.2026).
  Abnahme durch den Nutzer steht aus.

## Technik-Test Glas (18.12.2026, in der VM gesehen)

Wegwerf-Programm außerhalb des Repos (smithay-client-toolkit 0.19,
wayland-protocols 0.32.12 mit `staging`, tiny-skia, also nur vorhandene
Abhängigkeiten), unter niri 26.04 in der VM mit virgl.

- **`ext-background-effect-v1` wird von niri angeboten**, Fähigkeit `blur`.
  Die Shell kann die Unschärfe also selbst und genau für ihre Flächen
  anfordern; eine niri-Regel für die Unschärfe ist nicht nötig.
- **Runde Ecken:** Die Blur-Fläche ist eine `wl_region` aus Rechtecken. Mit
  eckiger Region ragt die Unschärfe sichtbar über die Rundung hinaus. Mit
  einem Rechteck-Kern plus einer 1-px-Zeile je Pixelreihe in den Ecken
  (Radius 22/24 → rund 45 Rechtecke je Fläche) sind die Ecken auch bei
  6-facher Vergrößerung sauber.
- **Mehrere Inseln auf einer Fläche gehen:** Eine Layer-Fläche über die volle
  Breite mit drei Inseln; nur die Inseln werden weichgezeichnet, die Lücken
  bleiben scharf. Eingaben über `set_input_region` nur auf den Inseln. Für
  Phase 2 heißt das: Die Leiste bleibt eine Fläche.
- **Xray:** Standardmäßig zeigt niri hinter der Unschärfe nur das Wallpaper,
  Fenster dahinter werden ausgeblendet. Mit
  `layer-rule { match namespace="…"; background-effect { xray false } }`
  wird der echte Inhalt dahinter weichgezeichnet. Für die Leiste reicht Xray,
  für Hub, Verlauf und Toasts sollte `xray false` gelten. Das muss in die
  niri-Konfiguration, die NIWOE ausliefert.
- **Last (niri, CPU in der VM, je 10 s):** Leerlauf mit und ohne Unschärfe
  praktisch 0. Bei Fensterwechsel alle 0,1 s hinter dem Hub (ohne Xray):
  0,82 s ohne, 0,92 s mit Unschärfe, also rund 12 % mehr. GPU-Last auf dem
  Host nicht gemessen (`nvidia-smi` fehlt).
- **VM-Anzeige umgestellt:** SPICE mit 3D hat die VM einmal komplett hängen
  lassen (`No virgl contexts available on host`, im QEMU-Log `spice: no
  gl-draw-done within one second`). Jetzt `egl-headless` plus SPICE ohne 3D;
  seitdem stabil. Wahrscheinlich war das auch die Ursache für das Hängen beim
  Herunterfahren (Punkt 9 oben), noch nicht erneut geprüft.
- Zum Testen läuft `swaybg` mit dem dunklen Wallpaper (Paket `swaybg`).

## Designrichtung (abgenommen, steht in `DESIGN.md`)

Entscheidungen des Nutzers vom 18.12.2026, Vergleichsseite „NIWOE Farbvergleich:
Leiste und Hub“ (privates Artifact):

- Farbrichtung: kaltes Blau, fast schwarz, mit abgedämpftem Weiß als Schrift,
  dazu ein helles Gegenstück. Grün gilt nicht als neutral. Regel 2 in
  `CLAUDE.md`, `DESIGN.md` und Regel 2 in `UEBERGABE.md` sind angepasst.
- Glas mit Unschärfe über niri. Im hellen Stil kräftiger (weniger Deckung,
  mehr Sättigung, Lichtkante); die Deckung muss vom Modus und von der
  Helligkeit des Hintergrunds abhängen, damit der Kontrast hält.
- Leiste soll nicht wie GNOME aussehen, gern verspielter (Entwurf: schwebende
  Inseln).
- Ruhig halten: keine Live-Anzeigen von CPU, RAM o. Ä. Leiste und Hub zeigen
  nur, was sich durch Ereignisse ändert (Netz, Ton). Hardware steht statisch
  im Hub. Wer Live-Werte will, installiert btop. Regel 5 bleibt ohne Ausnahme.
- Wallpaper des Nutzers (Quompass TwistGreen) als Richtung. Zwei helle
  Fassungen liegen zum Vergleich in `~/Bilder/wallpaper/`: die des Nutzers
  (`Quompass_TwistGreen_hell_16x10.png`) und eine mit umgekehrter Helligkeit
  (`Quompass_TwistGreen_Wallpaper_4K_hell_invertiert.png`). Welche besser
  wirkt, ist offen.
- Benachrichtigungen (Glocke, Toast, Verlauf, Nicht stören) sind als Runde 3
  abgenommen und stehen in `DESIGN.md`. Helles Wallpaper: das des Nutzers
  (`Quompass_TwistGreen_hell_16x10.png`), es wirkt ruhiger.

## Pflicht: Bildschirme wachen zuverlässig auf (Nutzer, 19.12.2026)

Anlass: Unter KDE auf dem Host gehen die Bildschirme in den Stromsparmodus und
wachen danach oft nicht mehr auf, zu sehen ist nur der Mauszeiger. Das darf
unter NIWOE nicht passieren („Das muss sitzen“).

Stand des Wegs: swayidle ruft nach der Leerlaufzeit
`niri msg action power-off-monitors` auf (`idle.rs`); das Aufwecken bei
Eingabe übernimmt niri selbst, nicht die Shell. Ein Absturz der Shell
beendet nur swayidle, das Aufwecken bleibt also bei niri.

Vor Phase 5 auf echter Hardware prüfen (NVIDIA RTX 4070 SUPER, mehrere
Monitore), nicht nur in der VM:
- Leerlauf → aus → Maus, Taste, Klick weckt; jeder Monitor kommt mit Bild
  zurück, nicht nur der Zeiger.
- Dasselbe mit Sperrbildschirm davor und danach (niwoe-lock bleibt oben).
- Lange aus (über eine Stunde), Monitor währenddessen getrennt und wieder
  angesteckt, Monitor selbst im Standby.
- Suspend und Resume über elogind.
- Was passiert, wenn die Shell im ausgeschalteten Zustand abstürzt.
- Ergebnisse und Abhilfen (z. B. niri-Einstellungen, NVIDIA-Treiberoptionen
  wie `nvidia-drm.modeset=1`, Preserve-Video-Memory) hier festhalten.

## Geplant: großer Audit nach Runde 5 (Nutzer, 19.12.2026)

Wenn die Shell halbwegs fertig ist, folgt ein großer Audit mit drei Teilen:

1. Stabilität zuerst. Es darf keine Laufzeitfehler geben bei Sperre, Dimmen,
   Abschalten und Aufwachen; Maßstab sind Windows und macOS.
   - Jeden Weg auflisten, auf dem Shell, Sperre und Leerlauf mit niri
     zusammenspielen.
   - Jeden Weg als wiederholbaren Dauertest in der VM ausführen
     (sperren, Monitor aus und an, entsperren, Leerlauf, Absturz währenddessen).
   - Geprüft wird jedes Mal, ob niri wirklich entsperrt und ob die Shell noch
     läuft, nicht nur, ob der Prozess endet.
   - Danach dieselben Wege auf echter Hardware.
   - Anlass: Heute fand ich zwei solche Fehler (Sitzung blieb gesperrt;
     Sperren beendete die Shell). Beide fielen erst beim Testen anderer
     Arbeit auf.
2. Optimieren: Leerlauf, Speicher, Zeichenzeiten messen und verbessern.
3. Code sparen: Doppeltes zusammenführen, alte Wege entfernen.

## Offen für später

- `actions/checkout` und `actions/cache` auf eine Version mit Node.js 24
  anheben (bisher nur eine Warnung).
- Void liefert Rust 1.99, gebaut wird mit 1.100. Wichtig für die XBPS-Pakete
  in Phase 5.

## Sicherung

Vor dem Wechsel auf Fedora wurde eine Sicherung angelegt (Git-Bundles beider
Repos, die nie eingecheckte Übergabe aus `niwoe-desktop`, das Claude-Gedächtnis).
Wo sie liegt, weiß der Nutzer.
