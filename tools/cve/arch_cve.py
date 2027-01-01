#!/usr/bin/env python3
"""Compare the Arch packages of a NIWOE installation with known CVEs.

Arch's own tracker names few of the newer CVEs. Debian's says for every CVE in
which version it was fixed; a package whose Arch version is older is reported.
That is a hint, not proof: Arch may carry the fix as a patch, or the affected
part may not be used here. So each reported CVE is looked at once and entered in
reviewed.tsv. The run fails for a CVE that is not in there, and for one that is
"open" for more than three days: then it has to be decided whether we wait for
Arch ("wait") or build the package ourselves (docs/pflege.md).

    arch_cve.py --debian debian.json < packages     (one "base version" per line)
"""
import argparse
import datetime
import json
import pathlib
import re
import sys

HERE = pathlib.Path(__file__).parent

# Arch pkgbase -> Debian source name, where they differ.
ALIASES = {
    "boost": "boost1.90",
    "networkmanager": "network-manager", "glib2": "glib2.0", "gtk3": "gtk+3.0",
    "gtk2": "gtk+2.0", "grub": "grub2", "libpng": "libpng1.6",
    "polkit": "policykit-1", "python": "python3.14", "sqlite": "sqlite3",
    "libtiff": "tiff", "wpa_supplicant": "wpa", "xorg-xwayland": "xwayland",
    "xmlsec": "xmlsec1", "xz": "xz-utils", "gstreamer": "gstreamer1.0",
    "libfdk-aac": "fdkaac", "gd": "libgd2", "gnupg": "gnupg2", "gnutls": "gnutls28",
    "gpgme": "gpgme1.0", "graphite": "graphite2", "gcc": "gcc-14",
    "linux-firmware": "firmware-nonfree", "lm_sensors": "lm-sensors",
    "mpfr": "mpfr4", "pcre": "pcre3", "intel-ucode": "intel-microcode",
    "libaom": "aom", "libcap": "libcap2", "libgcrypt": "libgcrypt20",
    "libjxl": "jpeg-xl", "libsasl": "cyrus-sasl2", "libtasn1": "libtasn1-6",
    "libusb": "libusb-1.0", "libuv": "libuv1", "libxfont2": "libxfont", "lua": "lua5.4",
    "cracklib": "cracklib2", "lzo": "lzo2", "oniguruma": "libonig", "pango": "pango1.0",
    "procps-ng": "procps", "qt5-base": "qtbase-opensource-src",
    "raptor": "raptor2", "sane": "sane-backends", "slang": "slang2",
    "xorg-xkbcomp": "x11-xkb-utils", "zstd": "libzstd", "sdl2": "libsdl2",
    "gdk-pixbuf2": "gdk-pixbuf", "freetype2": "freetype", "fuse2": "fuse",
    "libcgif": "cgif", "libnewt": "newt", "libnghttp2": "nghttp2",
    "libngtcp2": "ngtcp2", "libnl": "libnl3", "libvips": "vips",
    "mbedtls3": "mbedtls", "neon": "neon27", "pcsclite": "pcsc-lite",
    "qt5-declarative": "qtdeclarative-opensource-src",
    "qt5-svg": "qtsvg-opensource-src", "tcl": "tcl8.6", "zeromq": "zeromq3",
    "vte3": "vte2.91", "webkit2gtk-4.1": "webkit2gtk", "llvm": "llvm-toolchain-22",
}
# Looked at by hand: Debian has no entry that says anything about these.
ALONE = {"base", "gtk4", "libcbor", "libnghttp3", "libraw1394", "lv2", "nvidia-open",
         "nvidia-utils", "sdl3"}
# Another branch than Debian's, which upstream repairs as well: Debian's version
# says nothing about it. check.sh compares these with upstream's newest tag.
BRANCHES = {"linux", "openssl", "openssl-3"}
# After this long a hole that is still open asks for a decision.
LIMIT = datetime.timedelta(days=3)


def parts(version):
    return [(1, int(p)) if p.isdigit() else (0, p)
            for p in re.findall(r"\d+|[a-z]+", version.lower())]


def upstream(debian):
    """1:2.4.21+dfsg-3 -> 2.4.21"""
    version = debian.split(":", 1)[-1].rsplit("-", 1)[0]
    # Intel's microcode: 3.20260925.1 is Arch's 20260925.
    version = re.sub(r"^3\.(20\d{6})\b.*", r"\1", version)
    # 1.4+really1.3.50: Debian went back, 1.3.50 is what it holds.
    version = version.rsplit("+really", 1)[-1]
    return re.sub(r"[+~](dfsg|ds|repack|git|deb).*", "", version)


def older(a, b):
    a, b = parts(a), parts(b)
    for x, y in zip(a, b):
        if x != y:
            return x < y
    rest = b[len(a):]
    return bool(rest) and rest[0][0] == 1 and any(p[1] != 0 for p in rest)


def plain_version(version):
    """1:9.4.r3.gabc-2 -> 9.4; 7.3.11.arch1-2 -> 7.3.11"""
    version = version.split(":", 1)[-1].rsplit("-", 1)[0]
    return re.sub(r"[.+](arch\d+|r\d+(\.g?[0-9a-f]+)?)$", "", version)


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


def plain(name):
    return re.sub(r"[^a-z]", "", name.lower()).removeprefix("lib")


def lookalikes(unknown, tracker):
    """Unknown sources that Debian seems to have under another name. Each
    belongs into ALIASES or ALONE, otherwise its holes stay unseen."""
    names = {}
    for name in tracker:
        names.setdefault(plain(name), name)
    return {s: names[plain(s)] for s in unknown
            if s not in ALONE and plain(s) in names}


def behind(lines):
    """"source ours newest" -> one finding per newest version of the branch."""
    result = {}
    for line in lines:
        source, ours, newest = line.split()
        result[f"BEHIND-{newest}", source] = (ours, newest, "upstream's branch is newer")
    return result


def reviewed(text):
    """cve <TAB> source <TAB> verdict <TAB> since <TAB> reason"""
    result = {}
    for number, line in enumerate(text.splitlines(), 1):
        if not line or line.startswith("#"):
            continue
        fields = line.split("\t")
        try:
            if len(fields) != 5 or fields[2] not in ("open", "wait", "unaffected"):
                raise ValueError
            since = datetime.date.fromisoformat(fields[3])
        except ValueError:
            raise SystemExit(f"reviewed.tsv:{number}: malformed line") from None
        result[fields[0], fields[1]] = (fields[2], since, fields[4])
    return result


def overdue(known, found, today):
    """Open for longer than LIMIT without a decision."""
    return [k for k, (verdict, since, _) in known.items()
            if k in found and verdict == "open" and today - since > LIMIT]


def main():
    options = argparse.ArgumentParser()
    options.add_argument("--debian", required=True, type=pathlib.Path)
    options.add_argument("--behind", type=pathlib.Path)
    args = options.parse_args()
    packages = {}
    for line in sys.stdin:
        source, version = line.split()
        packages[source] = plain_version(version)
    # An empty answer must not look like "no holes".
    tracker = json.loads(args.debian.read_text())
    if len(packages) < 100 or len(tracker) < 1000:
        raise SystemExit("package list or tracker data is incomplete")
    found, unknown = findings(packages, tracker)
    if args.behind:
        found |= behind(args.behind.read_text().splitlines())
    names = lookalikes(unknown, tracker)
    known = reviewed((HERE / "reviewed.tsv").read_text())
    today = datetime.date.today()
    new = [k for k in found if k not in known]
    late = overdue(known, found, today)
    left = [k for k in found if k in known and known[k][0] != "unaffected" and k not in late]
    gone = [k for k in known if k not in found]
    print(f"{len(packages)} sources, {len(unknown)} not in Debian's tracker, "
          f"{len(found)} hints: {len(new)} new, {len(late)} to decide, {len(left)} open")
    for title, group in (("NEW", new), ("DECIDE", late), ("OPEN", left)):
        for cve, source in group:
            version, fixed, text = found[cve, source]
            days = f" for {(today - known[cve, source][1]).days} days" if title != "NEW" else ""
            print(f"{title}\t{cve}\t{source} {version} < {fixed}{days}\t{text[:200]}")
    for cve, source in gone:
        print(f"DONE\t{cve}\t{source}\tno longer reported, remove from reviewed.tsv")
    for source, name in sorted(names.items()):
        print(f"NAME\t{source}\tDebian has {name}: add to ALIASES or ALONE")
    return 1 if new or late or names else 0


if __name__ == "__main__":
    sys.exit(main())
