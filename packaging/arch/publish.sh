#!/bin/sh
# packaging/arch/publish.sh: put the signed repository on GitHub.
#
#   packaging/arch/publish.sh --check [folder]   all checks, uploads nothing
#   packaging/arch/publish.sh [folder]           checks, then uploads
#
# The packages are the files of one GitHub release with the fixed tag "arch";
# /etc/pacman.d/niwoe (package niwoe-keyring) points there. Default folder:
# target/arch/repo. Refused unless
#   - the working tree is clean and HEAD is what GitHub has as main,
#   - every package was built from exactly this commit, the compositor from
#     one that is on GitHub as well,
#   - every package and both lists carry a valid signature of the key in
#     packaging/arch/keys, which is no test key,
#   - the list names exactly these packages with their hashes,
#   - no package of the same name and version with other content is online:
#     a published version never changes.
# Packages go up first, the list last, so no computer sees a list without its
# packages. Older packages stay (the way back). Needs gh (logged in), gpgv,
# tar, zstd.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
project=quompacc/niwoe-shell
compositor=quompacc/niwoe-compositor
tag=arch
keys=$here/keys
die() { echo "publish.sh: $*" >&2; exit 1; }
mode=upload
[ "${1:-}" != --check ] || { mode=check; shift; }
repo=$(cd "${1:-$root/target/arch/repo}" 2>/dev/null && pwd) || die "no repository (packaging/arch/build.sh)"
cd "$root"

[ -z "$(git status --porcelain)" ] || die "uncommitted changes"
head=$(git rev-parse HEAD)
short=$(git rev-parse --short=12 HEAD)
[ -s "$keys/niwoe.gpg" ] || die "no key in $keys (keygen.sh, docs/pakete.md)"
if gpg --batch --show-keys --with-colons "$keys/niwoe.gpg" 2>/dev/null | grep -q '^uid.*TEST'; then
    die "that is a test key; nothing signed with it goes online"
fi
[ "$(gh api "repos/$project/commits/main" --jq .sha)" = "$head" ] ||
    die "HEAD is not main on GitHub; push first"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
good() { gpgv -q --keyring "$keys/niwoe.gpg" "$1.sig" "$1" 2>/dev/null; }
cd "$repo"
for file in *.pkg.tar.zst niwoe.db niwoe.files; do
    [ -f "$file" ] || die "$file is missing"
    [ -f "$file.sig" ] || die "$file is not signed (sign.sh)"
    good "$file" || die "$file: bad signature"
done
for p in *.pkg.tar.zst; do
    tar --zstd -xOf "$p" .PKGINFO 2>/dev/null | grep -q "^packager = NIWOE $short " ||
        die "$p was not built from $head"
done
tar -xOzf niwoe.db --wildcards '*/desc' |
    awk '/^%FILENAME%$/ { getline f } /^%SHA256SUM%$/ { getline h; print h "  " f }' |
    LC_ALL=C sort -k2 >"$tmp/listed"
sha256sum -- *.pkg.tar.zst | LC_ALL=C sort -k2 | cmp -s - "$tmp/listed" ||
    die "the list does not name exactly these packages"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n 1)
made=$(ls niwoe-compositor-"$version"-*.pkg.tar.zst 2>/dev/null) || die "no niwoe-compositor-$version"
from=$(tar --zstd -xOf "$made" usr/share/doc/niwoe-compositor/source)
gh api "repos/$compositor/commits/${from##* }" --jq .sha >/dev/null 2>&1 ||
    die "the compositor's commit ${from##* } is not on GitHub; push it first"

: >"$tmp/online"
if gh release view "$tag" -R "$project" >/dev/null 2>&1; then
    gh api --paginate "repos/$project/releases/tags/$tag" \
        --jq '.assets[] | .name + " " + (.digest // "")' >"$tmp/online"
fi
set --
for file in *.pkg.tar.zst *.pkg.tar.zst.sig; do
    there=$(awk -v n="$file" '$1 == n { print $2 }' "$tmp/online")
    if [ -z "$there" ] && ! grep -qF "$file " "$tmp/online"; then
        set -- "$@" "$file"
    elif [ "$there" != "sha256:$(sha256sum "$file" | cut -d' ' -f1)" ]; then
        die "$file is online with other content; raise version or revision"
    fi
done
echo "Checked. New files: $#"
[ $# -gt 0 ] || { echo "Nothing new."; exit 0; }
printf '  %s\n' "$@"
[ "$mode" = upload ] || exit 0

gh release view "$tag" -R "$project" >/dev/null 2>&1 ||
    gh release create "$tag" -R "$project" --target "$head" --latest=false \
        --title "NIWOE-Pakete für Arch" --notes-file "$here/release-notes.md"
gh release upload "$tag" -R "$project" "$@"
# The signature just before what it signs: a computer that asks in between
# refuses the list and tries again later.
gh release upload "$tag" -R "$project" --clobber niwoe.files.sig niwoe.files niwoe.db.sig niwoe.db
echo "Published: https://github.com/$project/releases/tag/$tag"
