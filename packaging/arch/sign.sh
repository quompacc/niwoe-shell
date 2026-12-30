#!/bin/sh
# packaging/arch/sign.sh GNUPGHOME [repository folder]: sign the packages
# build.sh made and the list of them. Default folder: target/arch/repo.
#   NIWOE_KEYS   the public key that must fit (default packaging/arch/keys)
#
# The private key stays with gpg on this machine; no container sees it. The
# list is made by Arch's repo-add in a container without network, and is
# signed only after this machine compared every hash in it with the files.
# Nothing is overwritten that was signed before: build.sh starts anew.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
GNUPGHOME=$(cd "${1:?usage: sign.sh GNUPGHOME [folder]}" && pwd)
export GNUPGHOME
repo=$(cd "${2:-$root/target/arch/repo}" && pwd)
keys=$(cd "${NIWOE_KEYS:-$here/keys}" && pwd)
die() { echo "sign.sh: $*" >&2; exit 1; }
. "$here/lock"
fpr=$(cut -d: -f1 "$keys/niwoe-trusted")
gpg --batch --list-secret-keys "$fpr" >/dev/null 2>&1 || die "no private key for $fpr in $GNUPGHOME"
# gpgv: only this key counts, whatever else gpg knows.
good() { gpgv -q --keyring "$keys/niwoe.gpg" "$1.sig" "$1" 2>/dev/null; }
sign() {
    gpg --batch --yes -q --local-user "$fpr" --detach-sign --no-armor "$1"
    good "$1" || die "the signature of ${1##*/} does not fit $keys/niwoe.gpg"
}

[ -z "$(find "$repo" -mindepth 1 ! -name 'niwoe-*.pkg.tar.zst')" ] || die "$repo holds more than new packages"
hashes=$(cd "$repo" && sha256sum -- *.pkg.tar.zst)
podman run --rm --network none --security-opt label=disable --cap-drop all \
    --userns keep-id -v "$repo":/repo "$image" \
    sh -c 'cd /repo && repo-add -q niwoe.db.tar.gz *.pkg.tar.zst' || die "repo-add failed"
[ "$hashes" = "$(cd "$repo" && sha256sum -- *.pkg.tar.zst)" ] || die "a package changed on the way"
listed=$(tar -xOzf "$repo/niwoe.db.tar.gz" --wildcards '*/desc' |
    awk '/^%FILENAME%$/ { getline f } /^%SHA256SUM%$/ { getline h; print h "  " f }' | LC_ALL=C sort -k2)
[ "$listed" = "$(printf '%s\n' "$hashes" | LC_ALL=C sort -k2)" ] || die "the list does not name exactly the packages"
# Plain files under the names pacman asks for; a release page has no links.
for list in db files; do
    rm -f "$repo/niwoe.$list"
    mv "$repo/niwoe.$list.tar.gz" "$repo/niwoe.$list"
done
for file in "$repo"/*.pkg.tar.zst "$repo/niwoe.db" "$repo/niwoe.files"; do sign "$file"; done
echo "Signed $(printf '%s\n' "$hashes" | wc -l) packages and their list in $repo with $fpr"
