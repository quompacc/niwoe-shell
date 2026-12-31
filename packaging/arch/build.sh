#!/bin/sh
# packaging/arch/build.sh: build all NIWOE packages for Arch, unsigned.
#
#   NIWOE_COMPOSITOR=../niwoe-compositor packaging/arch/build.sh [package...]
#
# From the committed trees of this repository and of the compositor beside
# it. Without package names all of packaging/arch. Output: target/arch/repo.
#   NIWOE_KEYS         folder with the public key (default packaging/arch/keys)
#   NIWOE_CATALOG_DIR  the store's data; without it there is no niwoe-catalog
#   NIWOE_PKGREL       a second build of the same version
#   NIWOE_OUT          instead of target/arch
#
# Runs without root on this machine in a container whose image and packages
# are fixed by `lock`. The network is there only while sources are fetched;
# each hash is in a Cargo.lock. The build has none.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
out=${NIWOE_OUT:-$root/target/arch}
keys=${NIWOE_KEYS:-$here/keys}
compositor=${NIWOE_COMPOSITOR:?the repository of niwoe-compositor}
die() { echo "build.sh: $*" >&2; exit 1; }
. "$here/lock"
printf '%s\n' "$image" | grep -Eq '^[a-z0-9./_-]+@sha256:[0-9a-f]{64}$' || die "the image in lock has no digest"

for repo in "$root" "$compositor"; do
    [ -z "$(git -C "$repo" status --porcelain --untracked-files=no)" ] || die "uncommitted changes in $repo"
done
mkdir -p "$out/cache/cargo" "$out/cache/target"
rm -rf "$out/src" "$out/repo"
mkdir -p "$out/src/niwoe-shell-leiste" "$out/src/niwoe-compositor" "$out/repo"
# The compositor names our crates by the path ../niwoe-shell-leiste.
src=$out/src/niwoe-shell-leiste
git -C "$root" archive HEAD | tar -x -C "$src"
git -C "$compositor" archive HEAD | tar -x -C "$out/src/niwoe-compositor"
echo "niwoe-compositor $(git -C "$compositor" rev-parse --short=12 HEAD)" >"$out/src/niwoe-compositor/source"
# Newer than any build before: Cargo decides by the time of a file.
find "$out/src" -type f -exec touch {} +
NIWOE_CURSORS_CACHE=${NIWOE_CURSORS_CACHE:-$root/target/cursors-cache} \
    sh "$src/packaging/cursors/fetch.sh" "$src/cursors" >/dev/null

packages=$*
[ -n "$packages" ] || for p in "$here"/*/PKGBUILD; do
    p=$(basename "$(dirname "$p")")
    case $p in
    niwoe-catalog) [ -n "${NIWOE_CATALOG_DIR:-}" ] || { echo "no niwoe-catalog: NIWOE_CATALOG_DIR is not set"; continue; } ;;
    niwoe-keyring) [ -f "$keys/niwoe.gpg" ] || { echo "no niwoe-keyring: no key in $keys"; continue; } ;;
    esac
    packages="$packages $p"
done
[ -z "${NIWOE_CATALOG_DIR:-}" ] || cp -R "$NIWOE_CATALOG_DIR" "$src/catalog"
mkdir -p "$out/src/keys"
[ ! -f "$keys/niwoe.gpg" ] || cp "$keys"/niwoe.gpg "$keys"/niwoe-trusted "$keys"/niwoe-revoked "$out/src/keys/"

tag=localhost/niwoe-arch-packages:$(cat "$here/lock" "$here/Containerfile" | sha256sum | cut -c1-12)
podman image exists "$tag" ||
    podman build -q --security-opt label=disable --build-arg IMAGE="$image" --build-arg DAY="$day" \
        -t "$tag" -f "$here/Containerfile" "$here" >/dev/null

run() {
    podman run --rm --security-opt label=disable --userns keep-id \
        -v "$out/src":/src:ro -v "$out/repo":/repo \
        -v "$out/cache/cargo":/cargo -v "$out/cache/target":/target \
        -e CARGO_HOME=/cargo -e CARGO_TARGET_DIR=/target -e CARGO_TERM_COLOR=never \
        -e NIWOE_SRC=/src/niwoe-shell-leiste -e NIWOE_COMPOSITOR=/src/niwoe-compositor \
        -e NIWOE_PACKAGING=/src/niwoe-shell-leiste/packaging/arch -e NIWOE_KEYS=/src/keys \
        -e NIWOE_PKGREL="${NIWOE_PKGREL:-1}" \
        -e SOURCE_DATE_EPOCH="$(git -C "$root" log -1 --format=%ct)" \
        -e PACKAGER="NIWOE $(git -C "$root" rev-parse --short=12 HEAD) <https://github.com/quompacc/niwoe-shell>" \
        "$@"
}
run "$tag" sh -c 'cd /src/niwoe-shell-leiste && cargo fetch --locked -q && cd ../niwoe-compositor && cargo fetch --locked -q'
# shellcheck disable=SC2086 # names of packages
run --network none "$tag" bash "/src/niwoe-shell-leiste/packaging/arch/build-in-arch.sh" $packages
ls "$out/repo"
