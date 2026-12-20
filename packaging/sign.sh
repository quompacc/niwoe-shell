#!/bin/sh
# packaging/sign.sh: sign the repository built by packaging/build.sh.
#
#   packaging/sign.sh [repository dir]      default target/xbps/repo
#
# Signs the index (repodata) and every package (.sig2 next to each .xbps)
# with the private key, by default ~/.config/niwoe/niwoe-repo-signing.pem
# (NIWOE_REPO_KEY for another path). The key is only bind-mounted read-only
# into a throwaway Void container for xbps-rindex; it is never copied.
# Refuses a key whose fingerprint has no public key in packaging/keys/, so
# a repository is never signed with a key the systems do not trust.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
repo=$(cd "${1:-$root/target/xbps/repo}" && pwd)
key=${NIWOE_REPO_KEY:-$HOME/.config/niwoe/niwoe-repo-signing.pem}
signer=${NIWOE_REPO_SIGNER:-NIWOE}
image=${NIWOE_BUILD_IMAGE:-ghcr.io/void-linux/void-glibc-full:latest}
engine=${NIWOE_CONTAINER:-podman}

die() { echo "sign.sh: $*" >&2; exit 1; }

[ -f "$key" ] || die "no signing key at $key.
The key is not in git. Restore it from KeePass to that path (directory 700,
file 600) or point NIWOE_REPO_KEY at it; see docs/pakete.md."
[ "$(stat -c %a "$key")" = 600 ] || die "$key must have mode 600"
ls "$repo"/*.xbps >/dev/null 2>&1 || die "no packages in $repo (packaging/build.sh)"
command -v openssl >/dev/null || die "openssl not found"
command -v ssh-keygen >/dev/null || die "ssh-keygen (OpenSSH) not found"

trusted=$root/packaging/keys/niwoe-repo.plist
fp=$(openssl rsa -in "$key" -pubout 2>/dev/null | sh "$root/packaging/fingerprint.sh")
[ -n "$fp" ] || die "cannot read the public part of $key"
[ "$fp" = "$(sh "$root/packaging/fingerprint.sh" "$trusted")" ] ||
    die "the key ($fp) is not the one in packaging/keys/niwoe-repo.plist"

"$engine" run --rm --network none --security-opt label=disable \
    -v "$repo":/repo \
    -v "$key":/run/niwoe-repo-key.pem:ro \
    "$image" sh -c '
        set -e
        xbps-rindex --sign --signedby "$1" --privkey /run/niwoe-repo-key.pem /repo
        xbps-rindex --sign-pkg --privkey /run/niwoe-repo-key.pem /repo/*.xbps
    ' sh "$signer"

echo "Signed $repo with $fp"
