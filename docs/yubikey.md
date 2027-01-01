# YubiKey statt Passwort: sudo und Rechte-Dialog

Wünsche des Nutzers vom 31.12.2026 und 01.01.2027. Einstellungen → Benutzer → YubiKey: Sticks mit Namen hinzufügen und
einzeln entfernen, je ein Schalter für sudo und für den Rechte-Dialog. Ab Werk ist es aus. Dasselbe im Terminal:
`niwoe-yubikey status`, `sudo niwoe-yubikey add [NAME]`, `remove ID`, `switch sudo|rights on|off`; `off` stellt alles
wieder her und vergisst alle Sticks.

- **Ablauf:** Stick steckt: berühren genügt. Kein Stick, der falsche oder keine Berührung: Es gilt das Passwort.
- **Hinzufügen verlangt immer das eigene Passwort**, nie nur eine Berührung (Entscheidung des Nutzers). Sonst könnte ein
  Programm einen eigenen Stick anmelden, während jemand den seinen für etwas anderes berührt. polkit fragt dabei nichts,
  weil dort eine Berührung genügen würde; das Programm prüft das Passwort selbst über `/etc/pam.d/niwoe-yubikey`, als
  Allererstes. Nach drei falschen sperrt `pam_faillock` wie bei sudo.
- **Entfernen** bestätigt man selbst, **die Schalter** ein Administrator (polkit, hier genügt die Berührung).
- **Kein Stick zweimal:** Sonst öffnete ein verlorener noch alles, nachdem man ihn einmal entfernt hat.
- **Wo:** `/etc/pam.d/sudo` und `/etc/pam.d/polkit-1`, je eine Zeile `auth sufficient pam_u2f.so` vor den übrigen. Nicht
  bei der Anmeldung (der Schlüsselbund bliebe zu) und nicht am Sperrbildschirm.
- **Angemeldete Sticks:** `/etc/niwoe/yubikeys`, Namen in `/etc/niwoe/yubikey-names`, beide gehören root. Im
  Benutzerordner könnte jedes Programm einen eigenen Stick eintragen. Auf dem Stick wird nichts gespeichert, seine beiden
  Plätze bleiben frei.
- **Zurück zu einem Snapshot:** Es gelten die Sticks von heute, nicht die von damals (`niwoe-rollback`). Ein verlorener,
  den man entfernt hat, kommt so nicht wieder. Passwörter sind dagegen die von damals.
- **Code:** `crates/niwoe-yubikey` (läuft als root, nur das), Dateien und Regeln in `niwoe-sys/src/yubikey.rs`, die Karte
  in `niwoe-shell/src/yubikeys.rs`. Wem der Stick gehört, sagt pkexec oder sudo, nie ein Argument.
- **polkit:** Der Helfer `polkit-agent-helper@.service` sieht keine Geräte außer `hidraw`; das liefert Arch schon so. Der
  Dialog fragt PAM sofort, wenn für den Benutzer ein Stick angemeldet ist, aber erst, wenn er zu sehen ist.
- **Abgebrochen:** Der Helfer von polkit merkt das erst, wenn der Stick aufhört zu warten. So lange blinkt er weiter;
  eine Berührung bewirkt nichts mehr, und der nächste Dialog nimmt die Berührung erst danach an.
- **Grenze:** Wer am entsperrten Rechner sitzt und den Stick hat, bekommt Rechte ohne Passwort. So gewollt: ohne Berührung
  geht nichts, auch nicht aus der Ferne. Ein Programm kann `sudo` aber genau dann starten, wenn eine Berührung erwartet
  wird: nur berühren, was man selbst ausgelöst hat. Ein Stick, der eine PIN verlangt, lässt sich hier nicht anmelden.
