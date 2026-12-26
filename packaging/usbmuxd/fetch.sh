#!/bin/sh
# packaging/usbmuxd/fetch.sh <folder>: the source of usbmuxd for
# packaging/usbmuxd/build-in-void.sh, pinned by the SHA-256 Void's template
# has, kept in target/usbmuxd-cache (NIWOE_USBMUXD_CACHE) between runs.
set -eu
version=1.1.1
sha256=e7ce30143e69d77fc5aa6fb0cb5f0cfcdbeff47eb1ac7fd90ac259a90de9fadd
url=https://github.com/libimobiledevice/usbmuxd/archive/$version.tar.gz

root=$(cd "$(dirname "$0")/../.." && pwd)
dest=${1:?usage: fetch.sh <folder>}
cache=${NIWOE_USBMUXD_CACHE:-$root/target/usbmuxd-cache}
file=$cache/usbmuxd-$version.tar.gz

intact() { echo "$sha256  $file" | sha256sum --check --status 2>/dev/null; }

mkdir -p "$cache" "$dest"
if ! intact; then
    curl -fsSL --retry 3 -o "$file.part" "$url"
    mv "$file.part" "$file"
    intact || { rm -f "$file"; echo "fetch.sh: $url has another SHA-256" >&2; exit 1; }
fi
cp "$file" "$dest/source.tar.gz"
