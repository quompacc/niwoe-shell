#!/usr/bin/env python3
"""Is what theme_export/zed.rs knows of Zed still true for the version Arch has?

    check.py            compares with the version in Arch's `extra`
    check.py 1.34.0     with another one

Zed fetches the helpers of its built-in languages unasked. NIWOE turns them
off by name, so a new one has to be told of before it fetches anything. Needs
git and a network; changes nothing."""
import json, re, subprocess, sys, tempfile, time, tomllib, urllib.request
from pathlib import Path

OURS = Path(__file__).parents[2] / "crates/niwoe-shell/src/theme_export/zed.rs"
ARCH = "https://archlinux.org/packages/extra/x86_64/zed/json/"
# In the source, but no helper: the placeholder for all others.
NOT_ONE = {"..."}


def patient(step):
    """One broken connection is no finding: try again before the run fails."""
    for pause in (5, 20, 60):
        try:
            return step()
        except (OSError, subprocess.CalledProcessError) as error:
            print(f"again in {pause} s: {error}", file=sys.stderr)
            time.sleep(pause)
    return step()


def arch_version():
    with urllib.request.urlopen(ARCH, timeout=30) as answer:
        return json.load(answer)["pkgver"]


def plain(text):
    """JSON with comments and trailing commas as JSON."""
    text = re.sub(r'("(?:\\.|[^"\\])*")|//[^\n]*', lambda m: m[1] or "", text)
    return json.loads(re.sub(r",(\s*[}\]])", r"\1", text))


def table(source, name):
    """The first string of every entry of a constant in zed.rs."""
    body = re.search(rf"const {name}: .*?= \[(.*?)\n\];", source, re.S)[1]
    pairs = re.findall(r'\(\s*"([^"]+)"', body)
    return set(pairs or re.findall(r'"([^"]+)"', body))


def helpers(folder):
    found = set()
    for file in folder.glob("*.rs"):
        code = file.read_text()
        constants = dict(re.findall(r'const (\w+): &(?:\'static )?str\s*=\s*"([^"]+)"', code))
        found |= set(re.findall(r'LanguageServerName(?:::new_static)?\(\s*"([^"]+)"', code))
        found |= {constants[c] for c in re.findall(r"LanguageServerName::new_static\(\s*Self::(\w+)", code)}
    return found - NOT_ONE


def differences(source, zed):
    defaults = plain((zed / "assets/settings/default.json").read_text())
    native = {}
    for file in (zed / "crates/grammars/src").glob("*/config.toml"):
        config = tomllib.loads(file.read_text())
        native[config["name"]] = config
    own = {n: v for n, v in defaults["languages"].items() if n in native}
    now = {
        "helpers": helpers(zed / "crates/languages/src"),
        "PRETTIER": {n for n, v in own.items() if v.get("prettier", {}).get("allowed")},
        "OWN_LIST": {n for n, v in own.items() if "language_servers" in v},
    }
    known = {
        "helpers": table(source, "HELPERS") | table(source, "FETCHED"),
        "PRETTIER": table(source, "PRETTIER"),
        "OWN_LIST": table(source, "OWN_LIST"),
    }
    for what in now:
        for name in sorted(now[what] - known[what]):
            yield f"NEW   {what}: {name}"
        for name in sorted(known[what] - now[what]):
            yield f"GONE  {what}: {name}"
    presets = source[source.index("fn presets") : source.index("fn colours")]
    for key in re.findall(r'^        "(\w+)":', presets, re.M):
        if key not in defaults:
            yield f"GONE  setting: {key}"


def main():
    version = sys.argv[1] if len(sys.argv) > 1 else patient(arch_version)
    with tempfile.TemporaryDirectory() as folder:
        git = ["git", "-c", "advice.detachedHead=false"]
        url = "https://github.com/zed-industries/zed.git"
        patient(lambda: subprocess.run([*git, "clone", "-q", "--depth=1", "--filter=blob:none", "--sparse", "-b", f"v{version}", url, folder], check=True))
        wanted = ["assets/settings", "crates/languages/src", "crates/grammars/src"]
        patient(lambda: subprocess.run([*git, "-C", folder, "sparse-checkout", "set", *wanted], check=True))
        found = list(differences(OURS.read_text(), Path(folder)))
    print(*found, f"Zed {version}: {len(found)} differences", sep="\n")
    sys.exit(bool(found))


if __name__ == "__main__":
    main()
