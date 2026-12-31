# YubiKey statt Passwort: sudo und Rechte-Dialog

Wunsch des Nutzers vom 31.12.2026. `sudo niwoe-yubikey add` meldet den eingesteckten Stick an, für einen Ersatzstick noch
einmal; `sudo niwoe-yubikey off` stellt alles wieder her. Ab Werk ist es aus.

- **Ablauf:** Stick steckt: berühren genügt. Kein Stick, der falsche oder keine Berührung: Es gilt das Passwort.
- **Wo:** `/etc/pam.d/sudo` und `/etc/pam.d/polkit-1`, je eine Zeile `auth sufficient pam_u2f.so` vor den übrigen. Nicht
  bei der Anmeldung (der Schlüsselbund bliebe zu) und nicht am Sperrbildschirm.
- **Angemeldete Sticks:** `/etc/niwoe/yubikeys`, gehört root. Im Benutzerordner könnte jedes Programm einen eigenen Stick
  eintragen. Auf dem Stick wird nichts gespeichert, seine beiden Plätze bleiben frei.
- **polkit:** Der Helfer `polkit-agent-helper@.service` sieht ab Werk keine Geräte. Eine Zusatzdatei erlaubt ihm nur
  `hidraw`. Der Dialog fragt PAM sofort, wenn für den Benutzer ein Stick angemeldet ist, aber erst, wenn er zu sehen ist.
- **Grenze:** Wer am entsperrten Rechner sitzt und den Stick hat, bekommt Rechte ohne Passwort. So gewollt: ohne Berührung
  geht nichts, auch nicht aus der Ferne. Ein Programm kann `sudo` aber genau dann starten, wenn eine Berührung erwartet
  wird: nur berühren, was man selbst ausgelöst hat.
