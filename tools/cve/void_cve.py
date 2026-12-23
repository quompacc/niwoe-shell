#!/usr/bin/env python3
"""Compare the Void packages of a NIWOE installation with known CVEs.

Void has no security tracker. Debian's says for every CVE in which version it
was fixed; a package whose Void version is older is reported. That is a hint,
not proof: Void may carry the fix as a patch, or the affected part may not be
used here. So each reported CVE is looked at once and entered in reviewed.tsv;
the run fails only for CVEs that are not in there.

    void_cve.py --debian debian.json < packages     (one pkgver per line,
                                                     "pkgver source")
"""
import argparse
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).parent

# Void source name -> Debian source name, where they differ.
ALIASES = {
    "NetworkManager": "network-manager", "glib": "glib2.0", "gtk+3": "gtk+3.0",
    "grub": "grub2", "libpng": "libpng1.6", "polkit": "policykit-1",
    "python3": "python3.14", "sqlite": "sqlite3", "tiff": "tiff",
    "wpa_supplicant": "wpa", "xorg-server-xwayland": "xwayland", "xz": "xz-utils",
    "gstreamer1": "gstreamer1.0", "gst-plugins-base1": "gst-plugins-base1.0",
    "gst-plugins-good1": "gst-plugins-good1.0",
    "gst-plugins-bad1": "gst-plugins-bad1.0", "libcurl": "curl",
}
# Kept on an older branch that upstream still repairs: Debian's version says
# nothing about it. check.sh compares these with upstream's newest tag.
BRANCHES = {"linux", "linux6.18", "openssl", "ffmpeg", "ffmpeg6", "libxml2"}


def parts(version):
    return [(1, int(p)) if p.isdigit() else (0, p)
            for p in re.findall(r"\d+|[a-z]+", version.lower())]


def upstream(debian):
    """1:2.4.21+dfsg-3 -> 2.4.21"""
    version = debian.split(":", 1)[-1].rsplit("-", 1)[0]
    return re.sub(r"[+~](dfsg|ds|repack|really|git|deb).*", "", version)


def older(a, b):
    a, b = parts(a), parts(b)
    for x, y in zip(a, b):
        if x != y:
            return x < y
    rest = b[len(a):]
    return bool(rest) and rest[0][0] == 1 and any(p[1] != 0 for p in rest)


def split_pkgver(pkgver):
    name, version = pkgver.rsplit("-", 1)
    return name, version.rsplit("_", 1)[0]


def findings(packages, tracker):
    lower = {name.lower(): name for name in tracker}
    found, unknown = {}, []
    for source, version in sorted(packages.items()):
        name = ALIASES.get(source, source)
        name = name if name in tracker else lower.get(source.lower())
        if source in BRANCHES:
            continue
        if name is None:
            unknown.append(source)
            continue
        for cve, entry in tracker[name].items():
            state = entry["releases"].get("sid", {})
            fixed = state.get("fixed_version", "0")
            if (cve.startswith("CVE-") and state.get("status") == "resolved"
                    and fixed != "0" and older(version, upstream(fixed))):
                text = " ".join(entry.get("description", "").split())
                found[cve, source] = (version, upstream(fixed), text)
    return found, unknown


def reviewed(text):
    """cve <TAB> source <TAB> verdict <TAB> reason; verdict: open | unaffected"""
    result = {}
    for number, line in enumerate(text.splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        fields = line.split("\t")
        if len(fields) != 4 or fields[2] not in ("open", "unaffected"):
            raise SystemExit(f"reviewed.tsv:{number}: malformed line")
        result[fields[0], fields[1]] = (fields[2], fields[3])
    return result


def main():
    options = argparse.ArgumentParser()
    options.add_argument("--debian", required=True, type=pathlib.Path)
    args = options.parse_args()
    packages = {}
    for line in sys.stdin:
        pkgver, source = line.split()
        packages[source] = split_pkgver(pkgver)[1]
    # An empty answer must not look like "no holes".
    tracker = json.loads(args.debian.read_text())
    if len(packages) < 100 or len(tracker) < 1000:
        raise SystemExit("package list or tracker data is incomplete")
    found, unknown = findings(packages, tracker)
    known = reviewed((HERE / "reviewed.tsv").read_text())
    new = {k: v for k, v in found.items() if k not in known}
    waiting = {k: v for k, v in found.items() if known.get(k, "?")[0] == "open"}
    gone = [k for k in known if k not in found]
    print(f"{len(packages)} sources, {len(unknown)} not in Debian's tracker, "
          f"{len(found)} hints: {len(new)} new, {len(waiting)} open")
    for title, group in (("NEW", new), ("OPEN", waiting)):
        for (cve, source), (version, fixed, text) in group.items():
            print(f"{title}\t{cve}\t{source} {version} < {fixed}\t{text[:200]}")
    for cve, source in gone:
        print(f"DONE\t{cve}\t{source}\tno longer reported, remove from reviewed.tsv")
    return 1 if new else 0


if __name__ == "__main__":
    sys.exit(main())
