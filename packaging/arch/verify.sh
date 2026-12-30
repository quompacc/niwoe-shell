#!/bin/sh
# packaging/arch/verify.sh [signed repository folder]: does a fresh Arch take
# the packages, and nothing else? Default folder: target/arch/repo.
#   NIWOE_KEYS   the public key (default packaging/arch/keys)
#
# Two containers side by side, only the public key in them: one installs the
# whole desktop, the other tries what must be refused (refuse-in-arch.sh).
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
repo=$(cd "${1:-$root/target/arch/repo}" && pwd)
keys=$(cd "${NIWOE_KEYS:-$here/keys}" && pwd)
. "$here/lock"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
for part in install refuse; do
    podman run --rm --security-opt label=disable -e DAY="$day" \
        -v "$repo":/given:ro -v "$keys":/keys:ro -v "$here":/arch:ro -v "$root/system":/system:ro \
        "$image" bash "/arch/$part-in-arch.sh" >"$work/$part" 2>&1 &
    eval "$part=\$!"
done
bad=0
wait "$refuse" || bad=1
wait "$install" || bad=1
cat "$work/refuse" "$work/install"
[ $bad = 0 ] && echo "verify.sh: all good" || { echo "verify.sh: FAILED" >&2; exit 1; }
