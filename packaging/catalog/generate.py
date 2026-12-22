#!/usr/bin/env python3
"""Builds the store's catalogue data from the packages of the Void repos.

    generate.py --katalog katalog.tsv --cache DIR --out DIR

Runs inside a Void container (packaging/catalog/generate.sh) after
`xbps-install -S`, so xbps-query answers from the synced repository index.
For every package of katalog.tsv it

1. downloads the .xbps and its .sig2 from the official repository into the
   cache (kept between runs),
2. checks the package before reading a byte of it: its SHA256 must be the
   one in the repository index, and its .sig2 must be a valid RSA
   signature by one of the keys xbps trusts in this image
   (/var/db/xbps/keys), the check xbps-install itself makes before
   unpacking,
3. reads the zstd tar in memory and takes the metainfo, the desktop entry
   and the icon; nothing is installed, unpacked to disk or executed,
4. writes catalog/details.tsv, catalog/icons/ and catalog/QUELLEN.md.

xbps-install -D (download only) is not used: it resolves and downloads all
dependencies as well, gigabytes of libraries nobody reads.

Only the Python standard library (3.14: tarfile reads zstd).
"""

import argparse
import base64
import hashlib
import os
import plistlib
import shutil
import subprocess
import sys
import tarfile
import tempfile
import time

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import appstream  # noqa: E402
from appstream import Refused  # noqa: E402

KEYS = "/var/db/xbps/keys"
OFFICIAL = "https://repo-default.voidlinux.org/"
WANTED = (
    "usr/share/metainfo/",
    "usr/share/appdata/",
    "usr/share/applications/",
    "usr/share/icons/hicolor/",
    "usr/share/pixmaps/",
)
MAX_FILE = 2 << 20
ICON_MAX_PX = 256
ICON_MIN_PX = 64

# Where a catalogue package's data lives when not in the package itself:
# meta packages and programs whose metainfo sits in a subpackage.
# "packages": read these too, in order; "metainfo": False when the
# metainfo found describes only a part (LibreOffice has one per module, none
# for the suite); "icon": the icon name to use.
DATA_PACKAGES = {
    "libreoffice": {
        "packages": ["libreoffice-common"],
        "metainfo": False,
        "icon": "libreoffice-startcenter",
    },
    "audacious": {"packages": ["audacious-base"]},
    "wireshark-qt": {"packages": ["wireshark"]},
    "transmission-gtk": {"packages": ["transmission"]},
    "deluge-gtk": {"packages": ["deluge"]},
}
# Not read: 0ad-data and xonotic-data (1.6 and 1.1 GB, for one metainfo
# file each).


def log(*args):
    print(*args, file=sys.stderr, flush=True)


def read_katalog(path):
    packages = []
    with open(path, encoding="utf-8") as f:
        for line in f:
            if line.strip() and not line.startswith("#"):
                packages.append(line.split("\t", 1)[0].strip())
    return packages


def repo_info(package):
    """Properties of a package in the repository index, or None."""
    run = subprocess.run(
        ["xbps-query", "-R", "-S", package], capture_output=True, text=True
    )
    if run.returncode != 0:
        return None
    info, key = {}, None
    for line in run.stdout.splitlines():
        if line.startswith("\t") and key:
            info.setdefault(key, []).append(line.strip())
        elif ": " in line:
            key, value = line.split(": ", 1)
            info[key] = value.strip()
        elif line.endswith(":"):
            key = line[:-1]
            info[key] = []
    return info


def trusted_keys(tmp):
    paths = []
    for name in sorted(os.listdir(KEYS)):
        with open(os.path.join(KEYS, name), "rb") as f:
            pem = plistlib.load(f)["public-key"]
        path = os.path.join(tmp, name + ".pem")
        with open(path, "wb") as f:
            f.write(pem if pem.startswith(b"-----") else base64.b64decode(pem))
        paths.append(path)
    if not paths:
        sys.exit("generate.py: no trusted xbps keys in " + KEYS)
    return paths


def sha256(path):
    digest = hashlib.sha256()
    with open(path, "rb") as f:
        for block in iter(lambda: f.read(1 << 20), b""):
            digest.update(block)
    return digest.hexdigest()


def fetch(url, dest):
    part = dest + ".part"
    run = subprocess.run(
        ["xbps-fetch", "-o", part, url], capture_output=True, text=True
    )
    if run.returncode != 0 or not os.path.exists(part):
        raise Refused(f"download failed: {url}: {run.stderr.strip()[:200]}")
    os.replace(part, dest)


def signed_by(path, sig, keys):
    for key in keys:
        run = subprocess.run(
            ["openssl", "dgst", "-sha256", "-verify", key, "-signature", sig, path],
            capture_output=True,
        )
        if run.returncode == 0:
            return os.path.basename(key).removesuffix(".plist.pem")
    return None


def get_package(info, cache, keys, stats):
    """The verified .xbps in the cache (downloaded if needed)."""
    repository = info["repository"].rstrip("/")
    if not (repository + "/").startswith(OFFICIAL):
        raise Refused(f"not from the official repository: {repository}")
    name = f"{info['pkgver']}.{info['architecture']}.xbps"
    path = os.path.join(cache, name)
    sig = path + ".sig2"
    expected = info["filename-sha256"]
    if not (os.path.exists(path) and sha256(path) == expected and os.path.exists(sig)):
        for leftover in (path, sig):
            if os.path.exists(leftover):
                os.remove(leftover)
        fetch(f"{repository}/{name}", path)
        fetch(f"{repository}/{name}.sig2", sig)
        stats["downloaded"] += os.path.getsize(path) + os.path.getsize(sig)
    if sha256(path) != expected:
        os.remove(path)
        raise Refused(f"{name}: SHA256 differs from the repository index")
    signer = signed_by(path, sig, keys)
    if not signer:
        os.remove(path)
        raise Refused(f"{name}: no valid signature by a trusted key")
    return path, signer


def wanted_files(path):
    """{path: bytes} of the regular files the catalogue may need, read from
    the archive in memory. A link among them is followed inside the
    package (vscode links its desktop entry and icon from /usr/lib); a
    second pass reads link targets outside the wanted directories."""
    files, links = {}, {}

    def read(names):
        with tarfile.open(path, "r:zst") as archive:
            for member in archive:
                name = member.name.removeprefix("./")
                if not names(name):
                    continue
                if member.issym():
                    target = member.linkname
                    if not target.startswith("/"):
                        target = os.path.join(os.path.dirname(name), target)
                    links[name] = os.path.normpath("/" + target).lstrip("/")
                elif member.isfile() and member.size <= MAX_FILE:
                    files[name] = archive.extractfile(member).read()

    def resolve():
        for _ in range(5):
            for name, target in list(links.items()):
                if target in files:
                    files[name] = files[target]
                    del links[name]

    read(lambda name: name.startswith(WANTED))
    resolve()
    missing = set(links.values()) - set(files)
    if missing:
        read(lambda name: name in missing)
        resolve()
    return files


class Result:
    def __init__(self, package):
        self.package = package
        self.version = ""
        self.license = ""
        self.homepage = ""
        self.homepage_from = ""
        self.metadata_license = ""
        self.description = ""
        self.language = ""
        self.description_from = ""
        self.icon = ""
        self.icon_from = ""
        self.notes = []


def find_metainfo(files, package, wanted_id, result):
    entries = []
    for path in sorted(files):
        if path.startswith(("usr/share/metainfo/", "usr/share/appdata/")) and path.endswith(".xml"):
            try:
                entries.append(appstream.read_metainfo(path, files[path]))
            except Refused as why:
                result.notes.append(f"{path} nicht gelesen: {why}")
    chosen = appstream.pick_metainfo(entries, package, wanted_id)
    if chosen and sum(m.is_application() for m in entries) > 1:
        others = [m.id for m in entries if m is not chosen and m.is_application()]
        result.notes.append(f"Metainfo {chosen.id} statt {', '.join(others)}")
    return chosen


def find_desktop(files, metainfo, package):
    ids = list(metainfo.launchables) if metainfo else []
    if metainfo and metainfo.id.endswith(".desktop"):
        ids.append(metainfo.id)
    if metainfo:
        ids.append(metainfo.id + ".desktop")
    for ident in ids:
        path = "usr/share/applications/" + ident
        if path in files:
            return path, appstream.desktop_entry(files[path])
    candidates = []
    for path in sorted(files):
        if path.startswith("usr/share/applications/") and path.endswith(".desktop"):
            entry = appstream.desktop_entry(files[path])
            if entry.get("Type", "Application") == "Application" and appstream.visible(entry):
                base = path.rsplit("/", 1)[-1].lower()
                candidates.append((package.lower() in base, -len(base), path, entry))
    if candidates:
        _, _, path, entry = max(candidates)
        return path, entry
    return None, {}


def choose_icon(files, names, result, out_dir, free):
    for name in names:
        for path in appstream.icon_candidates(files, name):
            data = files[path]
            if path.endswith(".svg"):
                try:
                    appstream.check_svg(data)
                except Refused as why:
                    result.notes.append(f"Symbol {path} abgelehnt: {why}")
                    continue
                ext = "svg"
                if appstream.has_picture(data):
                    data = draw_svg(data, path, result)
                    if data is None:
                        continue
                    ext = "png"
            else:
                size = appstream.png_size(data)
                if not size:
                    result.notes.append(f"Symbol {path} ist kein PNG")
                    continue
                if max(size) < ICON_MIN_PX:
                    continue
                if max(size) > ICON_MAX_PX:
                    data = shrink_png(data, size, result)
                    if data is None:
                        continue
                ext = "png"
            if not free:
                result.notes.append("Programm unfrei: kein Symbol")
                return
            with open(os.path.join(out_dir, "icons", f"{result.package}.{ext}"), "wb") as f:
                f.write(data)
            result.icon = f"icons/{result.package}.{ext}"
            result.icon_from = "/" + path
            return


def draw_svg(data, path, result):
    """An SVG around an embedded picture, drawn as PNG: the shell leaves
    pictures inside an SVG out (niwoe-icons, svg_guard) and would show
    only what is drawn around them. Only in the build container."""
    size = str(ICON_MAX_PX)
    run = subprocess.run(
        ["rsvg-convert", "-w", size, "-h", size, "--keep-aspect-ratio", "-f", "png"],
        input=data, capture_output=True,
    )
    if run.returncode != 0 or not appstream.png_size(run.stdout):
        result.notes.append(f"Symbol {path} nicht gezeichnet")
        return None
    return run.stdout


def shrink_png(data, size, result):
    """A PNG larger than ICON_MAX_PX, scaled down with ImageMagick (only
    in the build container, installed from the Void repos)."""
    with tempfile.TemporaryDirectory() as tmp:
        src = os.path.join(tmp, "in.png")
        dst = os.path.join(tmp, "out.png")
        with open(src, "wb") as f:
            f.write(data)
        run = subprocess.run(
            ["magick", "png:" + src, "-resize", f"{ICON_MAX_PX}x{ICON_MAX_PX}",
             "-strip", "png:" + dst],
            capture_output=True,
        )
        if run.returncode != 0 or not os.path.exists(dst):
            result.notes.append(f"PNG {size[0]}×{size[1]} nicht verkleinert")
            return None
        with open(dst, "rb") as f:
            return f.read()


def unfree(info):
    lic = info.get("license", "").lower()
    return "/nonfree" in info.get("repository", "") or "proprietary" in lic or "eula" in lic


def process(package, cache, keys, out_dir, stats):
    result = Result(package)
    info = repo_info(package)
    if not info:
        result.notes.append("nicht in den Paketquellen")
        return result
    result.version = info.get("pkgver", "")
    result.license = info.get("license", "")
    special = DATA_PACKAGES.get(package, {})
    data_packages = special.get("packages", [])
    files = {}
    for name in [package] + data_packages:
        pinfo = info if name == package else repo_info(name)
        if not pinfo:
            result.notes.append(f"{name} nicht in den Paketquellen")
            continue
        path, signer = get_package(pinfo, cache, keys, stats)
        stats["packages"] += 1
        stats["signers"].add(signer)
        got = wanted_files(path)
        for key, value in got.items():
            files.setdefault(key, value)
        if name != package:
            result.notes.append(f"Daten aus {pinfo['pkgver']}")

    metainfo = None
    if special.get("metainfo", True):
        metainfo = find_metainfo(files, package, "", result)
    desktop_path, desktop = find_desktop(files, metainfo, package)
    if metainfo:
        result.metadata_license = metainfo.metadata_license
        if metainfo.description:
            result.description = appstream.shorten(metainfo.description)
            result.language = metainfo.language
            result.description_from = "/" + metainfo.path
        if appstream.web_page(metainfo.homepage):
            result.homepage = appstream.web_page(metainfo.homepage)
            result.homepage_from = "Metainfo"
    elif special.get("metainfo", True):
        result.notes.append("keine Metainfo")
    else:
        result.notes.append("Metainfo nur für Teile, nicht übernommen")
    if not result.homepage and appstream.web_page(info.get("homepage", "")):
        result.homepage = appstream.web_page(info["homepage"])
        result.homepage_from = "Void-Vorlage"

    names = [special["icon"]] if "icon" in special else []
    if desktop.get("Icon"):
        names.append(desktop["Icon"])
    if metainfo and metainfo.stock_icon:
        names.append(metainfo.stock_icon)
    names.append(package)
    if not desktop_path:
        result.notes.append("kein Desktop-Eintrag")
    choose_icon(files, dict.fromkeys(names), result, out_dir, not unfree(info))
    if not result.icon:
        result.notes.append("kein Symbol gefunden (Icon=" + (desktop.get("Icon") or "–") + ")")
    return result


def write_details(results, out_dir):
    with open(os.path.join(out_dir, "details.tsv"), "w", encoding="utf-8") as f:
        for r in results:
            if not r.description:
                continue
            row = [r.package, r.homepage, appstream.clean(r.metadata_license),
                   r.description, r.language]
            assert all("\t" not in c and "\n" not in c for c in row)
            f.write("\t".join(row) + "\n")


def md(text):
    return text.replace("|", "\\|")


def write_sources(results, out_dir, stats):
    de = sum(r.language == "de" for r in results)
    en = sum(r.language == "en" for r in results)
    icons = sum(bool(r.icon) for r in results)
    lines = [
        "# Quellen des Store-Katalogs",
        "",
        "Erzeugt von `packaging/catalog/generate.py` (NIWOE) aus den Paketen der",
        "offiziellen Void-Paketquellen. Jedes Paket wurde vor dem Lesen gegen die",
        "SHA256-Summe im Index und seine Signatur (`.sig2`, von xbps vertrauter",
        "Schlüssel) geprüft. Beschreibungen stammen aus der AppStream-Metainfo des",
        "Programms und stehen unter deren Metadaten-Lizenz; Symbole stammen aus dem",
        "Paket und stehen unter der Lizenz des Programms.",
        "",
        f"Stand: {time.strftime('%Y-%m-%d')}. {len(results)} Pakete; Beschreibung deutsch "
        f"{de}, englisch {en}, ohne {len(results) - de - en}; mit Symbol {icons}, "
        f"ohne {len(results) - icons}.",
        "",
        "`details.tsv`: Paket, Webseite, Metadaten-Lizenz, Beschreibung (Absätze",
        "durch `\\n` getrennt, Aufzählung mit „• “), Sprache (`de`/`en`). Pakete",
        "ohne Beschreibung fehlen dort.",
        "",
        "| Paket | Version | Lizenz des Programms | Metadaten-Lizenz | Beschreibung | Symbol | Webseite | Hinweise |",
        "|---|---|---|---|---|---|---|---|",
    ]
    for r in results:
        desc = f"`{r.description_from}` ({r.language})" if r.description else "–"
        icon = f"`{r.icon_from}`" if r.icon else "–"
        lines.append(
            f"| {r.package} | {r.version} | {md(r.license) or '–'} | "
            f"{md(r.metadata_license) or '–'} | {desc} | {icon} | "
            f"{r.homepage_from or '–'} | {md('; '.join(r.notes))} |"
        )
    with open(os.path.join(out_dir, "QUELLEN.md"), "w", encoding="utf-8") as f:
        f.write("\n".join(lines) + "\n")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--katalog", required=True)
    parser.add_argument("--cache", required=True)
    parser.add_argument("--out", required=True)
    parser.add_argument("--only", nargs="*", help="only these packages")
    args = parser.parse_args()
    started = time.monotonic()
    packages = read_katalog(args.katalog)
    if args.only:
        packages = [p for p in packages if p in args.only]
    os.makedirs(args.cache, exist_ok=True)
    work = tempfile.mkdtemp(prefix="catalog-", dir=args.out)
    os.makedirs(os.path.join(work, "icons"))
    stats = {"downloaded": 0, "packages": 0, "signers": set()}
    results = []
    with tempfile.TemporaryDirectory() as tmp:
        keys = trusted_keys(tmp)
        for package in packages:
            log(f"== {package}")
            try:
                results.append(process(package, args.cache, keys, work, stats))
            except Refused as why:
                r = Result(package)
                r.notes.append(str(why))
                results.append(r)
                log(f"   {why}")
    write_details(results, work)
    write_sources(results, work, stats)
    final = os.path.join(args.out, "catalog")
    if os.path.exists(final):
        shutil.rmtree(final)
    os.replace(work, final)
    seconds = time.monotonic() - started
    de = sum(r.language == "de" for r in results)
    en = sum(r.language == "en" for r in results)
    icons = sum(bool(r.icon) for r in results)
    log(
        f"catalog: {len(results)} packages ({stats['packages']} archives read), "
        f"German {de}, English {en}, none {len(results) - de - en}; "
        f"icons {icons}, none {len(results) - icons}; "
        f"downloaded {stats['downloaded'] / 1e6:.1f} MB; {seconds:.0f} s; "
        f"signed by {', '.join(sorted(stats['signers']))}"
    )
    for r in results:
        if r.notes:
            log(f"   {r.package}: {'; '.join(r.notes)}")


if __name__ == "__main__":
    main()
