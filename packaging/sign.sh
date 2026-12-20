#!/bin/sh
# packaging/sign.sh: sign the repository built by packaging/build.sh.
#
#   packaging/sign.sh [repository dir]      default target/xbps/repo
#
# Signs the index (repodata) and every package (.sig2 next to each .xbps)
# with the private key, by default ~/.config/niwoe/niwoe-repo-signing.pem
# (NIWOE_REPO_KEY for another path). Refuses a key whose fingerprint has no
# public key in packaging/keys/, so a repository is never signed with a key
# the systems do not trust.
#
# The key only ever enters a throwaway container of the Void image pinned
# by digest (packaging/images.lock), bind-mounted read-only, never copied:
# no network, no capabilities, no new privileges, read-only root. The
# repository is the one thing it may write. That is checked afterwards on
# this machine, without trusting the container:
#   - no file disappeared, no new file except one .sig2 per package,
#     only regular files, no links;
#   - every package is byte for byte what it was;
#   - every new .sig2 is exactly one RSA-4096 signature (512 bytes) of its
#     package that verifies with the trusted public key (openssl);
#   - the index holds the same members as before (index.plist,
#     index-meta.plist, stage.plist), all unchanged but index-meta.plist,
#     which must be byte for byte what xbps-rindex writes for the trusted
#     public key and the signer.
# If anything fails, the new signatures are removed, the old index is put
# back, and nothing may be published.
#
# NIWOE_REPO_TRUSTED (tests only): another public key (.plist) to trust,
# for a test signature with a throwaway key.
set -eu

root=$(cd "$(dirname "$0")/.." && pwd)
repo=$(cd "${1:-$root/target/xbps/repo}" && pwd)
key=${NIWOE_REPO_KEY:-$HOME/.config/niwoe/niwoe-repo-signing.pem}
signer=${NIWOE_REPO_SIGNER:-NIWOE}
engine=${NIWOE_CONTAINER:-podman}
trusted=${NIWOE_REPO_TRUSTED:-$root/packaging/keys/niwoe-repo.plist}

die() { echo "sign.sh: $*" >&2; exit 1; }
# shellcheck source=packaging/image.sh
. "$root/packaging/image.sh"

[ -f "$key" ] || die "no signing key at $key.
The key is not in git. Restore it from KeePass to that path (directory 700,
file 600) or point NIWOE_REPO_KEY at it; see docs/pakete.md."
[ "$(stat -c %a "$key")" = 600 ] || die "$key must have mode 600"
ls "$repo"/*.xbps >/dev/null 2>&1 || die "no packages in $repo (packaging/build.sh)"
for tool in openssl ssh-keygen sha256sum zstd tar base64; do
    command -v "$tool" >/dev/null || die "$tool not found"
done

fp=$(openssl rsa -in "$key" -pubout 2>/dev/null | sh "$root/packaging/fingerprint.sh")
[ -n "$fp" ] || die "cannot read the public part of $key"
[ "$fp" = "$(sh "$root/packaging/fingerprint.sh" "$trusted")" ] ||
    die "the key ($fp) is not the one in $trusted"

work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
# The trusted public key as PEM, and as xbps writes it into index-meta.
pubkey_b64=$(sed -n 's:.*<data>\(.*\)</data>.*:\1:p' "$trusted")
printf '%s' "$pubkey_b64" | base64 -d >"$work/pub.pem"

# --- before ---------------------------------------------------------------
# One line per directory entry: type, name, and the hash of files.
inventory() {
    find "$repo" -mindepth 1 -maxdepth 1 -printf '%y %f\n' | sort |
        while read -r type name; do
            if [ "$type" = f ]; then
                echo "f $name $(sha256sum <"$repo/$name" | cut -d' ' -f1)"
            else
                echo "$type $name -"
            fi
        done
}
# Only plain names, so the lists below cannot be fooled by spaces or
# newlines in a name.
odd_names() { find "$repo" -mindepth 1 -maxdepth 1 -name '*[!A-Za-z0-9._+-]*' | grep -q .; }
odd_names && die "$repo holds a file with an unusual name"
inventory >"$work/before"
grep -qv '^f ' "$work/before" && die "$repo holds something that is not a plain file"
index=$(find "$repo" -maxdepth 1 -name '*-repodata' -printf '%f\n')
[ "$(printf '%s\n' "$index" | wc -l)" = 1 ] && [ -n "$index" ] ||
    die "expected exactly one *-repodata in $repo"
cp "$repo/$index" "$work/index.before"
mkdir "$work/old"
zstd -dc "$work/index.before" | tar -x -C "$work/old" || die "cannot read $index"
members_before=$(zstd -dc "$work/index.before" | tar -t | sort | tr '\n' ' ')

# --- sign in the container -------------------------------------------------
"$engine" run --rm --network none --security-opt label=disable \
    --read-only --tmpfs /tmp --cap-drop all --security-opt no-new-privileges \
    -v "$repo":/repo \
    -v "$key":/run/niwoe-repo-key.pem:ro \
    "$image" sh -c '
        set -e
        xbps-rindex --sign --signedby "$1" --privkey /run/niwoe-repo-key.pem /repo
        xbps-rindex --sign-pkg --privkey /run/niwoe-repo-key.pem /repo/*.xbps
    ' sh "$signer" || failed=1

# --- after: check on this machine -------------------------------------------
undo() {
    find "$repo" -mindepth 1 -maxdepth 1 -name '*[!A-Za-z0-9._+-]*' -exec rm -rf {} +
    find "$repo" -mindepth 1 -maxdepth 1 -printf '%f\n' | while read -r name; do
        grep -qF " $name " "$work/before" || rm -rf "${repo:?}/$name"
    done
    cp "$work/index.before" "$repo/$index"
    die "$* – new files removed, old index restored; nothing may be published (a changed package needs build.sh again)"
}
[ -z "${failed:-}" ] || undo "signing in the container failed"
odd_names && undo "the container left a file with an unusual name"
inventory >"$work/after"
grep -qv '^f ' "$work/after" && undo "the container left something that is not a plain file"
while read -r type name hash; do
    line=$(grep -F " $name " "$work/after") || undo "$name disappeared"
    case $name in
    "$index") ;;
    *) [ "$line" = "$type $name $hash" ] || undo "$name was changed" ;;
    esac
done <"$work/before"
while read -r _ name _; do
    grep -qF " $name " "$work/before" && continue
    case $name in
    *.xbps.sig2) [ -f "$repo/${name%.sig2}" ] || undo "$name belongs to no package" ;;
    *) undo "unexpected new file $name" ;;
    esac
    [ "$(stat -c %s "$repo/$name")" = 512 ] || undo "$name is not one RSA-4096 signature"
    openssl dgst -sha256 -verify "$work/pub.pem" -signature "$repo/$name" \
        "$repo/${name%.sig2}" >/dev/null 2>&1 || undo "$name does not verify with $trusted"
done <"$work/after"
for pkg in "$repo"/*.xbps; do
    [ -f "$pkg.sig2" ] || undo "${pkg##*/} has no signature"
done

members=$(zstd -dc "$repo/$index" | tar -t | sort | tr '\n' ' ')
[ "$members" = "$members_before" ] || undo "unexpected content in $index: $members"
for member in index.plist index-meta.plist; do
    case " $members" in *" $member "*) ;; *) undo "$index lacks $member" ;; esac
done
mkdir "$work/new"
zstd -dc "$repo/$index" | tar -x -C "$work/new"
for member in $members; do
    [ "$member" = index-meta.plist ] && continue
    cmp -s "$work/old/$member" "$work/new/$member" || undo "$member in $index was changed"
done
# index-meta.plist is exactly what xbps-rindex writes for this key and
# signer, byte for byte: nothing else can hide in it.
printf '<?xml version="1.0" encoding="UTF-8"?>\n<!DOCTYPE plist PUBLIC "-//Apple Computer//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">\n<plist version="1.0">\n<dict>\n\t<key>public-key</key>\n\t<data>%s</data>\n\t<key>public-key-size</key>\n\t<integer>4096</integer>\n\t<key>signature-by</key>\n\t<string>%s</string>\n\t<key>signature-type</key>\n\t<string>rsa</string>\n</dict>\n</plist>\n' \
    "$pubkey_b64" "$signer" >"$work/meta.expected"
cmp -s "$work/meta.expected" "$work/new/index-meta.plist" ||
    undo "index-meta.plist is not exactly the expected one (key $fp, signer $signer)"

echo "Signed $repo with $fp (checked: packages unchanged, signatures verify, index clean)"
