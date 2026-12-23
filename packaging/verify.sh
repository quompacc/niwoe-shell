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
# niri accepts both configurations, the package service starts by D-Bus
# activation as root and refuses unauthorized calls, removal leaves
# nothing behind; and the
# other way round: a changed package, packages signed by another key, an
# unsigned index and an index of an unknown key are refused.
# Only what a container shows: no boot, no login, no services running.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
repo=$(cd "${1:-$root/target/xbps/repo}" && pwd)
engine=${NIWOE_CONTAINER:-podman}

die() { echo "verify.sh: $*" >&2; exit 1; }
# shellcheck source=packaging/image.sh
. "$root/packaging/image.sh"
# Only for a test signature with a throwaway key (sign.sh): its public key.
trusted=${NIWOE_REPO_TRUSTED:-$root/packaging/keys/niwoe-repo.plist}

[ -f "$repo/x86_64-repodata" ] || die "no repository in $repo"
fp=$(sh "$root/packaging/fingerprint.sh" "$trusted")
mkdir -p "$root/target/xbps/cache/xbps"

"$engine" run --rm --security-opt label=disable \
    -v "$repo":/srv/niwoe:ro \
    -v "$trusted":/srv/niwoe-repo.plist:ro \
    -v "$root/packaging/cups/local-printer.test":/srv/local-printer.test:ro \
    -v "$root/packaging/verify-in-void.sh":/srv/verify-in-void.sh:ro \
    -v "$root/target/xbps/cache/xbps":/var/cache/xbps \
    "$image" sh /srv/verify-in-void.sh "$fp"
