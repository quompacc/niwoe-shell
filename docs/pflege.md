# Pflege: bekannte Lücken

Updates kommen direkt von Arch und immer als Ganzes, mit Snapshot davor
([update-dienst.md](update-dienst.md)). Diese Seite sagt, wie wir merken, dass
Arch eine Lücke offen lässt, und was dann zu tun ist.

## Was geprüft wird

Jeden Tag um 05:17 UTC (`.github/workflows/security.yml`):

- **Rust-Crates** von Shell, Kompositor und Stralar gegen die Datenbank von
  RustSec (`cargo deny`, Ausnahmen mit Grund in `deny.toml`).
- **Arch-Pakete** einer NIWOE-Installation (`tools/cve/check.sh`):
  `packages.txt` nennt die Programme, pacman löst sie mit allen Abhängigkeiten
  gegen den frischen Index auf. `arch_cve.py` vergleicht die Versionen mit
  Debians Sicherheitsliste, die zu jeder CVE die reparierte Version nennt. Bei
  `linux` und OpenSSL zählt die neueste Fassung ihres eigenen Zweigs beim
  Hersteller.

Ein Treffer ist ein Hinweis, kein Beweis: Arch kann den Fix als Patch haben,
oder der betroffene Teil wird bei uns nicht benutzt.

- **Zed** (`tools/zed/check.py`): ob die Fassung in Arch Sprachhilfen mitbringt, die
  unsere Vorgaben noch nicht kennen ([zed.md](zed.md)). `NEW`: in `zed.rs` eintragen.

Von Hand: `python3 -B tools/cve/test_arch_cve.py` und `tools/cve/check.sh`,
beides auf Arch; am System ändert sich nichts.

## Was ein roter Lauf heißt

GitHub schickt eine Mail. Der Lauf wird am selben Tag angesehen, sonst gehen
neue Funde darin unter.

| Ausgabe | Bedeutung | Zu tun |
|---|---|---|
| `NEW` | noch nicht beurteilt | ansehen, Zeile in `reviewed.tsv` |
| `DECIDE` | länger als drei Tage offen | entscheiden: warten oder selbst bauen |
| `NAME` | Debian kennt das Paket unter diesem Namen nicht | in `arch_cve.py` bei `ALIASES` oder `ALONE` eintragen |
| `OPEN` | bekannt und noch frisch, nicht rot | nichts |
| `DONE` | erledigt, nicht rot | Zeile aus `reviewed.tsv` löschen |

Rot wird der Lauf auch, wenn sich Daten nicht holen lassen: Keine Antwort
heißt nicht „alles in Ordnung“.

## Wie man urteilt

Eine Zeile in `tools/cve/reviewed.tsv`, mit Tabulatoren: CVE, Quellpaket bei
Debian, Urteil, Datum (`JJJJ-MM-TT`), Grund. `BEHIND-<Version>` statt einer CVE
heißt: Der Hersteller hat unseren Zweig bis dahin repariert, Arch nicht.

- `open`: Wir haben die Lücke, Arch hat noch keinen Fix. Gilt drei Tage.
- `wait`: Wir warten auf Arch, mit Grund.
- `unaffected`: Der betroffene Teil wird in NIWOE nicht benutzt, mit Grund.

**In der Regel anzeigen und warten.** Selbst gebaut wird nur, wenn sich die
Lücke ausnutzen lässt und das Programm Kontakt mit dem Netz hat. Dafür bräuchte
es ein zweites eigenes Repo, das vor denen von Arch steht und nur so lange
etwas enthält, wie Arch hinterherhinkt. Das gibt es noch nicht
([pakete.md](pakete.md), „Repo auf einem Rechner einbinden“).
