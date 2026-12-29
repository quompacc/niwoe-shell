#!/bin/sh
# packaging/publish.sh: put the signed repository on GitHub.
#
#   packaging/publish.sh --check     all checks, uploads nothing
#   packaging/publish.sh             checks, then uploads
#
# The packages are the files of one GitHub release with the fixed tag
# "current"; /usr/share/xbps.d/20-niwoe.conf (package niwoe-repo) points
# there. Refused unless
#   - the working tree is clean and HEAD is what GitHub has as main,
#   - every package was built from exactly this commit,
#   - NIWOE's own compositor is among them, in the same version and built
#     from a commit that is on GitHub as well (NIWOE_WITHOUT_COMPOSITOR=1
#     publishes without it, on purpose),
#   - the index and every package carry a valid signature of the key in
#     packaging/keys/ (index: checked by xbps in a container, see verify.sh),
#   - niwoe-repo installs that key under its fingerprint,
#   - no package of the same name and version with other content is online:
#     a published version never changes.
# Packages and signatures go up first, the index last, so no computer sees
# an index without its packages. Older packages stay (the way back).
# Needs gh (logged in), openssl, tar, zstd.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
cd "$root"
repo=target/xbps/repo
project=quompacc/niwoe-shell
compositor=quompacc/niwoe-compositor
tag=current
key=packaging/keys/niwoe-repo.plist
die() { echo "publish.sh: $*" >&2; exit 1; }
case ${1:-} in
--check) mode=check ;;
'') mode=upload ;;
*) die "unknown argument $1" ;;
esac

[ -z "$(git status --porcelain)" ] || die "uncommitted changes"
head=$(git rev-parse HEAD)
[ "$(gh api "repos/$project/commits/main" --jq .sha)" = "$head" ] ||
    die "HEAD is not main on GitHub; push first"
[ -f "$repo/x86_64-repodata" ] || die "no repository (packaging/build.sh)"

tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT
sed -n 's:.*<data>\(.*\)</data>.*:\1:p' "$key" | base64 -d >"$tmp/pub.pem"
fp=$(sh packaging/fingerprint.sh "$key")

for p in "$repo"/*.xbps; do
    name=${p##*/}
    tar -xOf "$p" ./props.plist >"$tmp/props" 2>/dev/null || die "$name: unreadable"
    grep -q ":$(git rev-parse --short=12 HEAD)<" "$tmp/props" ||
        die "$name was not built from $head"
    [ -f "$p.sig2" ] || die "$name is not signed (packaging/sign.sh)"
    openssl dgst -sha256 -verify "$tmp/pub.pem" -signature "$p.sig2" "$p" >/dev/null ||
        die "$name: bad signature"
done
# A release without it would leave the computers that use it behind.
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -1)
made=$(ls "$repo"/niwoe-compositor-"$version"_*.xbps 2>/dev/null || true)
if [ "${NIWOE_WITHOUT_COMPOSITOR:-}" != 1 ]; then
    [ -n "$made" ] ||
        die "no niwoe-compositor-$version; build with NIWOE_COMPOSITOR (packaging/build.sh)"
    from=$(tar -xOf "$made" ./usr/share/doc/niwoe-compositor/source 2>/dev/null) ||
        die "${made##*/} does not say what it was built from"
    gh api "repos/$compositor/commits/${from##* }" --jq .sha >/dev/null 2>&1 ||
        die "the compositor's commit ${from##* } is not on GitHub; push it first"
fi
tar -xOf "$repo"/niwoe-repo-*.xbps "./var/db/xbps/keys/$fp.plist" 2>/dev/null |
    cmp -s - "$key" || die "niwoe-repo does not install $key as $fp.plist"
zstd -dc "$repo/x86_64-repodata" | tar -xO index-meta.plist 2>/dev/null |
    grep -q "<key>public-key</key>" || die "the index is not signed (packaging/sign.sh)"

: >"$tmp/online"
if gh release view "$tag" -R "$project" >/dev/null 2>&1; then
    gh api --paginate "repos/$project/releases/tags/$tag" \
        --jq '.assets[] | .name + " " + (.digest // "")' >"$tmp/online"
fi
set --
for f in "$repo"/*.xbps "$repo"/*.sig2; do
    name=${f##*/}
    there=$(awk -v n="$name" '$1 == n { print $2 }' "$tmp/online")
    if ! grep -q "^$name " "$tmp/online"; then
        set -- "$@" "$f"
    elif [ "$there" != "sha256:$(sha256sum "$f" | cut -d' ' -f1)" ]; then
        die "$name is online with other content; raise version or revision"
    fi
done
echo "Checked. New files: $#"
[ "${1:-}" ] || { echo "Nothing new."; exit 0; }
for f in "$@"; do echo "  ${f##*/}"; done
[ "$mode" = upload ] || exit 0

if ! [ -s "$tmp/online" ]; then
    gh release view "$tag" -R "$project" >/dev/null 2>&1 ||
        gh release create "$tag" -R "$project" --target "$head" --latest=false \
            --title "NIWOE-Pakete" --notes-file packaging/release-notes.md
fi
gh release upload "$tag" -R "$project" "$@"
gh release upload "$tag" -R "$project" --clobber "$repo/x86_64-repodata"
echo "Published: https://github.com/$project/releases/tag/$tag"
