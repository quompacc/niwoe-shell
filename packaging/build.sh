#!/bin/sh
# packaging/build.sh: build all NIWOE XBPS packages into a local repository.
#
#   packaging/build.sh            from the committed tree (HEAD)
#   NIWOE_ALLOW_DIRTY=1 packaging/build.sh
#                                 with uncommitted changes of tracked files
#                                 (for trying things out, never to publish)
#
# Output (outside git, under target/): target/xbps/repo/ with the .xbps
# files and the unsigned repository index; sign it with packaging/sign.sh.
#
# Builds in a fresh container of the official Void image (pinned by digest
# in packaging/images.lock) with Void's own Rust (no rustup), from
# `git archive` of the commit, so a package always matches one commit. The version is the workspace version of Cargo.toml;
# every template has to carry the same. Needs podman (or docker via
# NIWOE_CONTAINER=docker).
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
out=$root/target/xbps
engine=${NIWOE_CONTAINER:-podman}

die() { echo "build.sh: $*" >&2; exit 1; }
# shellcheck source=packaging/image.sh
. "$root/packaging/image.sh"

command -v "$engine" >/dev/null || die "$engine not found"
cd "$root"

rev=$(git rev-parse --short=12 HEAD)
commit=HEAD
if [ -n "$(git status --porcelain --untracked-files=no)" ]; then
    [ "${NIWOE_ALLOW_DIRTY:-}" = 1 ] ||
        die "uncommitted changes; commit them or set NIWOE_ALLOW_DIRTY=1"
    # A commit object of the working tree; touches neither index nor stash.
    commit=$(git stash create)
    rev=$rev-dirty
fi

mkdir -p "$out/cache/xbps" "$out/cache/cargo" "$out/cache/target"
rm -rf "$out/src" "$out/repo"
mkdir -p "$out/src" "$out/repo"
git archive --format=tar "$commit" | tar -x -C "$out/src"
# git archive gives every file the commit's time. Cargo decides by mtime
# whether a workspace crate is fresh, so a build of an older commit, or a
# clean build after a NIWOE_ALLOW_DIRTY one, would take the compiled code
# of the other tree. Every source is therefore newer than any earlier
# build; only the registry crates come from the cache.
find "$out/src" -type f -exec touch {} +
# The store's catalogue data (packaging/catalog/generate.sh) for the
# package niwoe-catalog: generated from the packages of the Void repos with
# the commit's generator and katalog.tsv, or taken from NIWOE_CATALOG_DIR
# (a catalog/ made by generate.sh before, to save the run).
if [ -n "${NIWOE_CATALOG_DIR:-}" ]; then
    [ -f "$NIWOE_CATALOG_DIR/details.tsv" ] || die "no details.tsv in $NIWOE_CATALOG_DIR"
    cp -R "$NIWOE_CATALOG_DIR" "$out/src/catalog"
else
    NIWOE_CATALOG_CACHE=${NIWOE_CATALOG_CACHE:-$root/target/catalog-cache} \
        sh "$out/src/packaging/catalog/generate.sh" \
        "$out/src/crates/niwoe-catalog/katalog.tsv" "$out/src"
fi
# The Breeze mouse pointers for the package niwoe-cursors.
NIWOE_CURSORS_CACHE=${NIWOE_CURSORS_CACHE:-$root/target/cursors-cache} \
    sh "$out/src/packaging/cursors/fetch.sh" "$out/src/cursors"
# The source of usbmuxd (packaging/usbmuxd/build-in-void.sh).
NIWOE_USBMUXD_CACHE=${NIWOE_USBMUXD_CACHE:-$root/target/usbmuxd-cache} \
    sh "$out/src/packaging/usbmuxd/fetch.sh" "$out/src/usbmuxd-source"
# Keep compiled crates between runs (same toolchain, same container image).
ln -s /cache/target "$out/src/target"

# Build dependencies: the templates' hostmakedepends and makedepends, plus
# Void's Rust with cargo-auditable (as xbps-src builds cargo packages).
deps=$(
    for t in packaging/srcpkgs/*/template; do
        [ -L "$(dirname "$t")" ] && continue
        # bash: templates name functions like niwoe-greeter_package.
        bash -c '. "$1"; echo $hostmakedepends $makedepends' bash "$t"
    done | tr ' ' '\n' | sort -u | tr '\n' ' '
)

"$engine" run --rm --security-opt label=disable \
    -v "$out/src":/src:ro \
    -v "$out/repo":/repo \
    -v "$out/cache/xbps":/var/cache/xbps \
    -v "$out/cache/cargo":/cargo \
    -v "$out/cache/target":/cache/target \
    -e CARGO_HOME=/cargo \
    "$image" sh -c "
        set -e
        xbps-install -Syu xbps >/dev/null
        xbps-install -yu >/dev/null
        xbps-install -y bash binutils rust cargo cargo-auditable $deps >/dev/null
        exec bash /src/packaging/build-in-void.sh /src /repo $rev
    "

echo "Packages in $out/repo (unsigned):"
ls -1 "$out/repo"
