#!/bin/sh
# packaging/cups/fetch.sh <folder>: the source of CUPS for
# packaging/cups/build-in-void.sh, pinned by the SHA-256 Void's template
# has, kept in target/cups-cache (NIWOE_CUPS_CACHE) between runs.
set -eu
version=2.4.20
sha256=ab4d9cd7f3e58060091d2b24972223d6401675f11c49b65abf4f6ef31dea22ff
url=https://github.com/OpenPrinting/cups/releases/download/v$version/cups-$version-source.tar.gz

root=$(cd "$(dirname "$0")/../.." && pwd)
dest=${1:?usage: fetch.sh <folder>}
cache=${NIWOE_CUPS_CACHE:-$root/target/cups-cache}
file=$cache/cups-$version-source.tar.gz

intact() { echo "$sha256  $file" | sha256sum --check --status 2>/dev/null; }

mkdir -p "$cache" "$dest"
if ! intact; then
    curl -fsSL --retry 3 -o "$file.part" "$url"
    mv "$file.part" "$file"
    intact || { rm -f "$file"; echo "fetch.sh: $url has another SHA-256" >&2; exit 1; }
fi
cp "$file" "$dest/source.tar.gz"
