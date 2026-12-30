#!/usr/bin/env python3
"""Builds the store's catalogue data from Arch's AppStream data.

    generate.py --katalog katalog.tsv --out DIR

Runs inside an Arch container (packaging/catalog/generate.sh) after
`pacman -Syu archlinux-appstream-data`: pacman checked that package's
signature. It holds, for the programs of core and extra, the descriptions
and icons Arch took from the programs' own packages. For every package of
katalog.tsv this script

1. asks pacman for its version, licence and web page,
2. takes the program's component out of core.xml.gz and extra.xml.gz,
3. turns its largest icon (JPEG XL) into a PNG with djxl,
4. writes catalog/details.tsv, catalog/icons/ and catalog/QUELLEN.md.

A package of katalog.tsv that the repositories do not have ends the run
with an error: the store would offer nothing for that line.

Only the Python standard library.
"""

import argparse
import gzip
import os
import shutil
import subprocess
import sys
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import appstream  # noqa: E402
from appstream import Refused  # noqa: E402

DATA = "/usr/share/swcatalog"
DATA_PACKAGE = "archlinux-appstream-data"
REPOSITORIES = ("core", "extra")
ICON_MIN_PX = 64

# Packages with several programs where the name alone does not say which
# one stands for the package.
COMPONENTS = {
    "calibre": "calibre-gui.desktop",
    "libreoffice-fresh": "libreoffice-startcenter.desktop",
}


def log(*args):
    print(*args, file=sys.stderr, flush=True)


def read_katalog(path):
    packages = []
    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.strip() and not line.startswith("#"):
                packages.append(line.split("\t", 1)[0].strip())
    return packages


def repo_infos(packages):
    """{package: {key: value}} from the index of core and extra."""
    run = subprocess.run(
        ["pacman", "-Si", "--", *packages],
        capture_output=True, text=True, env={**os.environ, "LC_ALL": "C"},
    )
    infos, info = {}, {}
    for line in run.stdout.splitlines():
        if not line.strip():
            info = {}
            continue
        key, separator, value = line.partition(" : ")
        if not separator or line[0].isspace():
            continue
        info[key.strip()] = "" if value.strip() == "None" else value.strip()
        if key.strip() == "Name" and info.get("Repository") in REPOSITORIES:
            infos.setdefault(info["Name"], info)
    return infos


def read_data(root):
    """{package: [(origin, Component)]} of core and extra."""
    out = {}
    for name in REPOSITORIES:
        with gzip.open(os.path.join(root, "xml", name + ".xml.gz")) as f:
            origin, components = appstream.read_components(f.read())
        for component in components:
            out.setdefault(component.package, []).append((origin, component))
    return out


class Result:
    def __init__(self, package):
        self.package = package
        self.version = ""
        self.license = ""
        self.homepage = ""
        self.homepage_from = ""
        self.description = ""
        self.language = ""
        self.component = ""
        self.icon = ""
        self.icon_from = ""
        self.notes = []


def draw_icon(path):
    """The icon as PNG bytes; None if djxl cannot read it."""
    with tempfile.TemporaryDirectory() as tmp:
        png = os.path.join(tmp, "out.png")
        run = subprocess.run(["djxl", path, png], capture_output=True)
        if run.returncode != 0 or not os.path.exists(png):
            return None
        with open(png, "rb") as f:
            return f.read()


def choose_icon(result, root, origin, component, out_dir):
    for size in sorted(component.icons, reverse=True):
        if size < ICON_MIN_PX:
            break
        name = component.icons[size]
        path = os.path.join(root, "icons", origin, f"{size}x{size}", name)
        data = draw_icon(path) if os.path.isfile(path) else None
        if not data or not appstream.png_size(data):
            result.notes.append(f"Symbol {size}x{size}/{name} nicht lesbar")
            continue
        result.icon = f"icons/{result.package}.png"
        result.icon_from = f"{size}x{size}/{name}"
        with open(os.path.join(out_dir, result.icon), "wb") as f:
            f.write(data)
        return
    result.notes.append("kein Symbol")


def unfree(info):
    lic = info.get("Licenses", "").lower()
    return "proprietary" in lic or "custom:commercial" in lic or "eula" in lic


def process(package, info, components, root, out_dir):
    result = Result(package)
    result.version = info["Version"]
    result.license = ", ".join(info.get("Licenses", "").split("  "))
    found = appstream.pick([c for _, c in components], package, COMPONENTS.get(package, ""))
    if found:
        result.component = found.id
        result.description = appstream.shorten(found.description)
        result.language = found.language if result.description else ""
        origin = next(o for o, c in components if c is found)
        if unfree(info):
            result.notes.append("Programm unfrei: kein Symbol")
        else:
            choose_icon(result, root, origin, found, out_dir)
    else:
        result.notes.append("nicht in den AppStream-Daten")
    for homepage, source in (
        (found.homepage if found else "", "AppStream"),
        (info.get("URL", ""), "Paket"),
    ):
        if appstream.web_page(homepage):
            result.homepage, result.homepage_from = appstream.web_page(homepage), source
            break
    return result


def write_details(results, out_dir):
    with open(os.path.join(out_dir, "details.tsv"), "w", encoding="utf-8") as f:
        for r in results:
            if not r.description:
                continue
            # The third field, the metadata's own licence, is not in
            # Arch's data.
            row = [r.package, r.homepage, "", r.description, r.language]
            assert all("\t" not in c and "\n" not in c for c in row)
            f.write("\t".join(row) + "\n")


def md(text):
    return text.replace("|", "\\|")


def write_sources(results, out_dir, version):
    de = sum(r.language == "de" for r in results)
    en = sum(r.language == "en" for r in results)
    icons = sum(bool(r.icon) for r in results)
    lines = [
        "# Quellen des Store-Katalogs",
        "",
        "Erzeugt von `packaging/catalog/generate.py` (NIWOE) aus dem Paket",
        f"`{DATA_PACKAGE}` {version} der offiziellen Arch-Paketquellen; pacman hat",
        "dessen Signatur geprüft. Arch sammelt darin Beschreibungen und Symbole aus",
        "den Paketen der Programme. Die Symbole stehen unter der Lizenz des",
        "Programms. Unter welcher Lizenz eine Beschreibung steht, sagt die",
        "AppStream-Metainfo des Programms; Archs Daten geben sie nicht weiter.",
        "",
        f"Stand: {time.strftime('%Y-%m-%d')}. {len(results)} Pakete; Beschreibung deutsch "
        f"{de}, englisch {en}, ohne {len(results) - de - en}; mit Symbol {icons}, "
        f"ohne {len(results) - icons}.",
        "",
        "`details.tsv`: Paket, Webseite, Metadaten-Lizenz (leer), Beschreibung",
        "(Absätze durch `\\n` getrennt, Aufzählung mit „• “), Sprache (`de`/`en`).",
        "Pakete ohne Beschreibung fehlen dort.",
        "",
        "| Paket | Version | Lizenz des Programms | Komponente | Beschreibung | Symbol | Webseite | Hinweise |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for r in results:
        component = f"`{r.component}`" if r.component else "–"
        icon = f"`{r.icon_from}`" if r.icon else "–"
        lines.append(
            f"| {r.package} | {r.version} | {md(r.license) or '–'} | {component} | "
            f"{r.language or '–'} | {icon} | {r.homepage_from or '–'} | {md('; '.join(r.notes))} |"
        )
    with open(os.path.join(out_dir, "QUELLEN.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--katalog", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--data", default=DATA)
    parser.add_argument("--only", nargs="*", help="only these packages")
    args = parser.parse_args()
    packages = read_katalog(args.katalog)
    if args.only:
        packages = [p for p in packages if p in args.only]
    infos = repo_infos(packages)
    missing = [p for p in packages if p not in infos]
    if missing:
        sys.exit("generate.py: not in core or extra: " + ", ".join(missing))
    version = subprocess.run(
        ["pacman", "-Q", DATA_PACKAGE], capture_output=True, text=True, check=True
    ).stdout.split()[1]
    try:
        data = read_data(args.data)
    except Refused as why:
        sys.exit(f"generate.py: {why}")
    work = tempfile.mkdtemp(prefix="catalog-", dir=args.out)
    os.chmod(work, 0o755)
    os.makedirs(os.path.join(work, "icons"))
    results = [process(p, infos[p], data.get(p, []), args.data, work) for p in packages]
    write_details(results, work)
    write_sources(results, work, version)
    final = os.path.join(args.out, "catalog")
    if os.path.exists(final):
        shutil.rmtree(final)
    os.replace(work, final)
    de = sum(r.language == "de" for r in results)
    en = sum(r.language == "en" for r in results)
    icons = sum(bool(r.icon) for r in results)
    log(
        f"catalog: {len(results)} packages, {DATA_PACKAGE} {version}; "
        f"German {de}, English {en}, none {len(results) - de - en}; "
        f"icons {icons}, none {len(results) - icons}"
    )
    for r in results:
        if r.notes:
            log(f"   {r.package}: {'; '.join(r.notes)}")


if __name__ == "__main__":
    main()
