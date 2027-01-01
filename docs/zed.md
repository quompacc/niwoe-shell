# Zed

Stand 01.01.2027. Entwicklungsumgebung von NIWOE (Wunsch des Nutzers), **unverändert** aus `extra`; wir bauen
nichts daran. Die Shell schreibt nach `~/.config/zed` (`theme_export/zed.rs`):

- `themes/niwoe.json`: helle und dunkle Seite der Farbwelt. Ein laufendes Zed folgt sofort.
- `global_settings.json`: Vorgaben. Was jemand in Zed selbst einstellt, steht in `settings.json` und geht vor.
- `settings.json`: nur wenn sie fehlt, und dann nur mit unserem Farbschema. Zed legte sie sonst aus einer Vorlage mit
  seinem eigenen an, und auch sein Schalter „Light/Dark/System“ trägt seines ein, wenn dort keines steht. Danach gehört sie dem Nutzer.

## Was die Vorgaben ändern

| Ab Werk | Bei uns |
|---|---|
| Nutzungsdaten an Zed | aus |
| Erweiterung „HTML“ kommt ungefragt | Zed bietet sie an, wenn eine HTML-Datei aufgeht |
| Sprachhilfen kommen ungefragt von GitHub und npm (gemessen: 209 MB nach drei Dateien) | die aus Arch, sonst keine |
| Formatierer Prettier kommt ungefragt von npm | aus |
| Vorschläge beim Tippen über Zeds Server | aus |
| Anmeldeknopf und Werbung in der Titelleiste | aus |
| Zed zeichnet den Fensterrahmen | unsere Fensterknöpfe |

Selbstaktualisierung und Absturzberichte hat schon Arch abgeschaltet.

**Was bleibt:** Erweiterungen gehen wie von ihren Autoren gedacht, auch wenn sie dabei etwas laden; wer sie installiert,
will es. Ebenso lädt das Debuggen beim ersten Mal seinen Adapter. Zed fragt beim Start nach neuen Fassungen der
Erweiterungen (`api.zed.dev`) und holt die Liste der KI-Agenten (`cdn.agentclientprotocol.com`), beides ohne Programme.
Claude und andere Agenten liefern wir nicht mit: Das entscheidet jeder selbst.

## Sprachhilfen

Fehler im Text, Springen zur Definition und Vervollständigen brauchen je Sprache ein Hilfsprogramm. Ist es
installiert, benutzt Zed es ab der nächsten Anmeldung (die Shell sieht beim Start nach), sonst gibt es nur die Färbung:

| Sprache | Paket |
|---|---|
| Rust | `rust-analyzer`; mit rustup: `rustup component add rust-analyzer` |
| Python | `pyright`, `ruff` |
| JavaScript, TypeScript | `typescript-language-server` |
| C, C++ | `clang` |
| Go | `gopls` |
| JSON, CSS, YAML | `vscode-json-languageserver`, `vscode-css-languageserver`, `yaml-language-server` |
| Shell | `bash-language-server` |
| Tailwind | `tailwindcss-language-server` |

## Wenn Zed sich ändert

Einen Schalter „nichts nachladen“ hat Zed nicht; jede Sprachhilfe wird mit Namen abgeschaltet. `tools/zed/check.py`
vergleicht täglich die Namen und Einstellungen mit dem Quelltext der Fassung in Arch. Findet es etwas Neues, wird der
Lauf rot und GitHub schickt eine Mail ([pflege.md](pflege.md)).
