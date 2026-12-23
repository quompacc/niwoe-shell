#!/bin/sh
# packaging/cursors/fetch.sh <folder>: the Breeze mouse pointers for the
# package niwoe-cursors, out of KDE's own release of Breeze.
#
# Void ships them only inside breeze-qt6, which brings much of KDE along.
# The release holds the finished pointers next to their SVG sources, so
# nothing is built. It is pinned by its SHA-256 and kept in
# target/cursors-cache (NIWOE_CURSORS_CACHE) between runs.
#
# Update on purpose: new version and the hash KDE publishes beside it
# (<url>.sha256), then look at the pointers in the settings.
set -eu
version=6.8.4
sha256=ebda867fc134719273291839ae05ea1e678989b5c822d724549d59612be907c5
url=https://download.kde.org/stable/plasma/$version/breeze-$version.tar.xz

root=$(cd "$(dirname "$0")/../.." && pwd)
dest=${1:?usage: fetch.sh <folder>}
cache=${NIWOE_CURSORS_CACHE:-$root/target/cursors-cache}
file=$cache/breeze-$version.tar.xz

intact() { echo "$sha256  $file" | sha256sum --check --status 2>/dev/null; }

mkdir -p "$cache"
if ! intact; then
    curl -fsSL --retry 3 -o "$file.part" "$url"
    mv "$file.part" "$file"
    intact || { rm -f "$file"; echo "fetch.sh: $url has another SHA-256" >&2; exit 1; }
fi
rm -rf "$dest"
mkdir -p "$dest"
top=breeze-$version/cursors
tar -xJf "$file" -C "$dest" --strip-components=2 \
    "$top/Breeze/Breeze" "$top/Breeze/COPYING" "$top/Breeze/AUTHORS" \
    "$top/Breeze/COPYING-ICONS" \
    "$top/Breeze_Light/Breeze_Light"
echo "$url" >"$dest/SOURCE"
