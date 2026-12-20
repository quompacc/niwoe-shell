#!/bin/sh
# packaging/verify.sh: install the signed NIWOE repository in a fresh Void
# container and check it, without touching a real system or the test VM.
#
#   packaging/verify.sh [repository dir]     default target/xbps/repo
#
# The repository is served over HTTP inside the container (xbps checks
# signatures only for remote repositories), the public key from
# packaging/keys/ is placed in /var/db/xbps/keys/ as an installer would.
# Checked: trust without a prompt, dry run, real install with signature
# checks, xbps-pkgdb, owners and modes, conf_files kept on reinstall,
# niri accepts both configurations, removal leaves nothing behind; and the
# other way round: a changed package, packages signed by another key, an
# unsigned index and an index of an unknown key are refused.
# Only what a container shows: no boot, no login, no services running.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
repo=$(cd "${1:-$root/target/xbps/repo}" && pwd)
image=${NIWOE_BUILD_IMAGE:-ghcr.io/void-linux/void-glibc-full:latest}
engine=${NIWOE_CONTAINER:-podman}

[ -f "$repo/x86_64-repodata" ] || { echo "verify.sh: no repository in $repo" >&2; exit 1; }
fp=$(sh "$root/packaging/fingerprint.sh" "$root/packaging/keys/niwoe-repo.plist")
mkdir -p "$root/target/xbps/cache/xbps"

"$engine" run --rm --security-opt label=disable \
    -v "$repo":/srv/niwoe:ro \
    -v "$root/packaging/keys/niwoe-repo.plist":/srv/niwoe-repo.plist:ro \
    -v "$root/packaging/verify-in-void.sh":/srv/verify-in-void.sh:ro \
    -v "$root/target/xbps/cache/xbps":/var/cache/xbps \
    "$image" sh /srv/verify-in-void.sh "$fp"
