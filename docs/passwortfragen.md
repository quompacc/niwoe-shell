# Eine Passwortabfrage für alles

Wunsch des Nutzers vom 31.12.2026: Wo ein Passwort gefragt wird, fragt der eigene Dialog, nicht der von GTK, Qt oder GNOME.
Alle Fragen zeigt `niwoe-polkit-agent`, eine nach der anderen.

| Wer fragt | Weg | Code |
|---|---|---|
| Rechte (polkit) | Agent am Systembus | `dbus.rs`, `auth.rs` |
| gpg | `/usr/bin/pinentry` liest `/etc/pinentry/preexec` und startet `niwoe-pinentry` (Link auf den Agenten) | `pinentry.rs` |
| Schlüsselbund, SSH-Schlüssel über gcr | Der Agent hält den Busnamen `org.gnome.keyring.SystemPrompter` | `prompter.rs`, `exchange.rs` |

- **Verschlüsselung:** Zum Schlüsselbund geht das Passwort verschlüsselt über den Bus. Das macht Archs `libgcr-4`, zur
  Laufzeit geladen. Fehlt sie, fragt der Schlüsselbund wie früher.
- **Rückfall:** Ohne Wayland oder Layer-Shell übergibt `niwoe-pinentry` an das übliche `pinentry` (Variable
  `NIWOE_NO_PINENTRY`).
- **Fremder Text:** Unsichtbare Zeichen werden sichtbar gemacht. Beim Schlüsselbund steht das fragende Programm darunter.
- **Neues Passwort:** zweimal eingeben. Ein leeres nimmt der Dialog nicht.
- **Nicht dabei:** Ein Häkchen wie „beim Anmelden automatisch entsperren“; es bleibt, wie der Schlüsselbund es vorgibt.
- **Geprüft (31.12.2026)** in der Probe-Sitzung mit echtem gnome-keyring und gpg: neu anlegen, sperren, entsperren,
  verschiedene Eingaben, falsches Passwort. Nicht geprüft: SSH-Schlüssel, installiertes System.
