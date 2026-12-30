# NIWOE-Pakete für Arch

Bau, Signatur und Einbindung unter Arch. `docs/pakete.md` beschreibt die eingefrorene Void-Fassung.

## Bauen, signieren, prüfen

```
NIWOE_COMPOSITOR=../niwoe-compositor packaging/arch/build.sh    # target/arch/repo, unsigniert
packaging/arch/sign.sh SCHLÜSSELORDNER                          # Pakete und Datenbank
packaging/arch/verify.sh                                        # Installation und Gegenproben
```

- Ein Paket ist immer ein Commit; mit offenen Änderungen baut `build.sh` nicht.
- `packaging/arch/lock` legt das Container-Abbild und den Tag des Arch-Archivs fest. Mit jeder Ausgabe bewusst erneuern.
- Netz gibt es nur, während Quellen geholt werden (Prüfsummen in den `Cargo.lock`); gebaut wird ohne.
- Alle Programme einer Ausgabe hängen genau an derselben Version von `niwoe-shell`, soweit sie zusammengehören. Für einen zweiten Bau derselben Version `NIWOE_PKGREL=2`.
- `niwoe-catalog` entsteht nur mit `NIWOE_CATALOG_DIR`, `niwoe-keyring` nur, wenn ein öffentlicher Schlüssel in `packaging/arch/keys` liegt.

## Dienste

Pakete schalten nichts selbst ein. `80-niwoe.preset` (Paket `niwoe-desktop`) sagt, was läuft; der Installer
wendet es mit `systemctl preset-all` im Zielsystem an. Von selbst täte systemd das nur, wenn `/etc/machine-id` fehlt oder
`uninitialized` enthält; eine leere Datei gilt nicht als erster Start.

## Einbindung

`niwoe-keyring` bringt `/etc/pacman.d/niwoe` mit `SigLevel = Required`: Pakete **und** Datenbank müssen signiert sein.
Der Installer schreibt ans Ende von `/etc/pacman.conf`:

```
Include = /etc/pacman.d/niwoe
```

Vor der ersten Installation muss der Schlüssel bekannt sein: `pacman-key --add niwoe.gpg`, dann
`pacman-key --lsign-key FINGERABDRUCK`. Danach pflegt ihn das Paket.

Das Repo steht hinter denen von Arch, ersetzt also nie ein Paket von Arch. Ein selbst gebautes Sicherheitsupdate (die
vereinbarte Ausnahme) braucht deshalb ein zweites Repo davor, das nur so lange etwas enthält, wie Arch hinterherhinkt.

## Der Schlüssel

Der RSA-Schlüssel für xbps passt nicht zu pacman. Es braucht einen neuen, der noch nicht angelegt ist:

1. `packaging/arch/keygen.sh ORDNER` fragt ein Passwort ab und legt zwei Schlüssel an: den Hauptschlüssel, der nur
   beglaubigt, und darunter einen zum Signieren, der nach zwei Jahren endet.
2. Den ganzen Ordner und das Passwort verschlüsselt sichern, am besten an zwei Orten, einer davon ohne Netz.
   `revoke.asc` getrennt davon: damit lässt sich der Schlüssel zurückziehen, auch wenn er verloren ist.
3. Den Hauptschlüssel vom Rechner nehmen: `gpg --export-secret-subkeys FINGERABDRUCK` in einen zweiten Ordner einspielen und
   nur mit dem signieren. Gerät der Rechner in fremde Hände, tauscht der Hauptschlüssel den Unterschlüssel aus.
4. Den Inhalt von `ORDNER/public` nach `packaging/arch/keys` legen und committen. Das ist der öffentliche Teil.

Der Schlüssel gehört nie in git, einen Container, eine VM oder zu GitHub. Signiert wird nur auf dem eigenen Rechner.
Verlängern oder wechseln: `niwoe-keyring` mit dem neuen Stand ausliefern, bevor der alte Unterschlüssel endet. Danach
nimmt kein System mehr etwas an, was noch damit signiert wird.
