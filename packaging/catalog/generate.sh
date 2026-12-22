#!/bin/sh
# packaging/catalog/generate.sh: build the store's catalogue data.
#
#   packaging/catalog/generate.sh [katalog.tsv] [output dir] [package...]
#
# Defaults: crates/niwoe-catalog/katalog.tsv, target/catalog. Writes
# <output dir>/catalog/ (details.tsv, icons/, QUELLEN.md), which the
# package niwoe-catalog installs to /usr/share/niwoe/catalog/. Package
# names after the output dir limit the run to these (for trying things).
#
# Runs generate.py in a fresh container of the Void image pinned in
# packaging/images.lock, with python3, ImageMagick and librsvg from the official
# repositories. The packages are downloaded to NIWOE_CATALOG_CACHE
# (default target/catalog-cache, outside git, reused between runs) and
# checked there against the repository index and their signatures before
# they are read; nothing is installed. See docs/pakete.md, "Katalog".
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
engine=${NIWOE_CONTAINER:-podman}

die() { echo "generate.sh: $*" >&2; exit 1; }
# shellcheck source=packaging/image.sh
. "$root/packaging/image.sh"

katalog=$(realpath "${1:-$root/crates/niwoe-catalog/katalog.tsv}")
out=${2:-$root/target/catalog}
[ $# -gt 2 ] && shift 2 || set --
cache=${NIWOE_CATALOG_CACHE:-$root/target/catalog-cache}
[ -f "$katalog" ] || die "no katalog: $katalog"
command -v "$engine" >/dev/null || die "$engine not found"
mkdir -p "$out" "$cache"
out=$(realpath "$out")
cache=$(realpath "$cache")

only=
[ $# -gt 0 ] && only="--only $*"

"$engine" run --rm --security-opt label=disable \
    -v "$here":/gen:ro \
    -v "$katalog":/katalog.tsv:ro \
    -v "$cache":/cache \
    -v "$out":/out \
    "$image" sh -c "
        set -e
        xbps-install -Syu xbps >/dev/null
        xbps-install -y python3 ImageMagick librsvg-utils openssl >/dev/null
        exec python3 -I /gen/generate.py --katalog /katalog.tsv \
            --cache /cache --out /out $only
    "
echo "Catalogue in $out/catalog"
