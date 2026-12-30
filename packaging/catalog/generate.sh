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
# Runs generate.py in a fresh container of the Arch image pinned in
# packaging/images.lock (arch=) or NIWOE_ARCH_IMAGE, with python, libjxl and
# archlinux-appstream-data from the official repositories; pacman checks
# their signatures. See docs/pakete.md, "Katalog".
set -eu

here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
engine=${NIWOE_CONTAINER:-podman}

die() { echo "generate.sh: $*" >&2; exit 1; }
image=${NIWOE_ARCH_IMAGE:-$(sed -n 's/^arch=//p' "$root/packaging/images.lock")}
printf '%s\n' "$image" | grep -Eq '^[a-z0-9./_-]+@sha256:[0-9a-f]{64}$' ||
    die "image '$image' is not pinned by digest (packaging/images.lock)"

katalog=$(realpath "${1:-$root/crates/niwoe-catalog/katalog.tsv}")
out=${2:-$root/target/catalog}
[ $# -gt 2 ] && shift 2 || set --
[ -f "$katalog" ] || die "no katalog: $katalog"
command -v "$engine" >/dev/null || die "$engine not found"
mkdir -p "$out"
out=$(realpath "$out")

only=
[ $# -gt 0 ] && only="--only $*"

"$engine" run --rm --security-opt label=disable \
    -v "$here":/gen:ro \
    -v "$katalog":/katalog.tsv:ro \
    -v "$out":/out \
    "$image" sh -c "
        set -e
        pacman -Syu --noconfirm --needed python libjxl archlinux-appstream-data >/dev/null
        exec python3 -I /gen/generate.py --katalog /katalog.tsv --out /out $only
    "
echo "Catalogue in $out/catalog"
