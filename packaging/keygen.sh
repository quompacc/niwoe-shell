#!/bin/sh
# packaging/keygen.sh: create the signing key of the NIWOE repository.
#
# Once per key, on the machine that signs (docs/pakete.md,
# "Schlüsselverwaltung"). Writes the private key to
# ~/.config/niwoe/niwoe-repo-signing.pem (directory 700, file 600; another
# path with NIWOE_REPO_KEY) and never overwrites an existing key. Prints only
# the fingerprint. The key itself never goes into git, a container image, a
# VM or a log; keep a copy in KeePass.
#
# Afterwards the public key goes to packaging/keys/niwoe-repo.plist (in the
# form xbps keeps under /var/db/xbps/keys/), see docs/pakete.md.
set -eu

key=${NIWOE_REPO_KEY:-$HOME/.config/niwoe/niwoe-repo-signing.pem}
dir=$(dirname "$key")

die() { echo "keygen.sh: $*" >&2; exit 1; }

command -v openssl >/dev/null || die "openssl not found"
command -v ssh-keygen >/dev/null || die "ssh-keygen (OpenSSH) not found"
[ -e "$key" ] && die "$key exists; a key is never overwritten"

umask 077
mkdir -p "$dir"
chmod 700 "$dir"
# RSA 4096 in PEM, as xbps-rindex expects (xbps-rindex(1)). noclobber: no
# race with a key that appears meanwhile.
set -C
openssl genrsa 4096 2>/dev/null >"$key"
set +C
chmod 600 "$key"

echo "Key:         $key"
echo "Fingerprint: $(openssl rsa -in "$key" -pubout 2>/dev/null |
    sh "$(dirname "$0")/fingerprint.sh")"
