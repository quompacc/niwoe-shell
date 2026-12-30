#!/bin/sh
# packaging/arch/keygen.sh FOLDER: make the key NIWOE's Arch packages are
# signed with, once (docs/arch-pakete.md, "Der Schlüssel").
#
# FOLDER becomes a GnuPG home of its own (700); it must not exist. Two keys:
# the main one only vouches (certify), a second one below it signs and ends
# after two years. gpg asks for a password for them. In FOLDER/public lies
# what goes to packaging/arch/keys; FOLDER/revoke.asc withdraws the key.
#   NIWOE_KEY_TEST=1   a throwaway key without password, named as such
set -eu
home=${1:?usage: keygen.sh FOLDER}
[ ! -e "$home" ] || { echo "keygen.sh: $home exists; a key is never overwritten" >&2; exit 1; }
umask 077
mkdir -p "$home"
export GNUPGHOME="$home"
name="NIWOE packages"
quiet=
if [ "${NIWOE_KEY_TEST:-}" = 1 ]; then
    name="NIWOE TEST, trust nothing signed with this"
    quiet="--batch --passphrase= --pinentry-mode=loopback"
fi
# shellcheck disable=SC2086 # several options, or none
gpg $quiet --quick-generate-key "$name" ed25519 cert never
fpr=$(gpg --batch --with-colons --list-keys | awk -F: '$1 == "fpr" { print $10; exit }')
# shellcheck disable=SC2086
gpg $quiet --quick-add-key "$fpr" ed25519 sign 2y
cp "$home/openpgp-revocs.d/$fpr.rev" "$home/revoke.asc"
mkdir "$home/public"
gpg --batch --export-options export-minimal --export "$fpr" >"$home/public/niwoe.gpg"
echo "$fpr:4:" >"$home/public/niwoe-trusted"
: >"$home/public/niwoe-revoked"
gpgconf --kill gpg-agent
echo "Fingerprint: $fpr"
