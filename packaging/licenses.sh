#!/bin/sh
# packaging/licenses.sh: licence texts of everything built into a program.
#
#   packaging/licenses.sh <output file> <workspace crate>...
#
# Called by the templates after `cargo build`. Writes the third-party crates
# of the given programs with version, licence and the licence files they
# ship (equal texts once), and the licence of the built-in font. MIT, BSD,
# Apache-2.0 and the OFL ask for their text to go with the program.
set -eu
out=$1
shift
registry=$(echo "${CARGO_HOME:-$HOME/.cargo}"/registry/src/*/)
# Crates from a git repository: "name vX (https://…/name.git?rev=…#commit)"
checkouts=${CARGO_HOME:-$HOME/.cargo}/git/checkouts
tmp=$(mktemp -d)
trap 'rm -rf "$tmp"' EXIT

args=
for crate in "$@"; do args="$args -p $crate"; done
# shellcheck disable=SC2086
cargo tree $args --locked --offline --prefix none -e normal \
    --target "${RUST_TARGET:-x86_64-unknown-linux-gnu}" --format '{p}|{l}' |
    grep -v -e '(/' -e '^$' | sed 's/ (proc-macro)//; s/ (\*)//' | sort -u >"$tmp/crates"
[ -s "$tmp/crates" ] || { echo "licenses.sh: no crates found" >&2; exit 1; }

mkdir "$tmp/texts"
{
    echo "Third-party software in this package"
    echo
    echo "Crates (from crates.io), with their licence and the texts below:"
    echo
    while IFS='|' read -r crate licence; do
        name=${crate% v*}
        version=${crate#* v}
        dir=
        case $version in
        *' ('*)
            commit=${version##*#}
            version=${version%% *}
            commit=$(echo "$commit" | cut -c1-7)
            for d in "$checkouts/$name"-*/"$commit"*; do [ -d "$d" ] && dir=$d; done
            crate="$name v$version ($commit)"
            ;;
        esac
        for d in $registry; do [ -d "$d$name-$version" ] && dir=$d$name-$version; done
        [ -n "$dir" ] || { echo "licenses.sh: $name-$version not in $registry" >&2; exit 1; }
        refs=
        for file in "$dir"/LICEN* "$dir"/COPYING* "$dir"/COPYRIGHT* "$dir"/NOTICE* "$dir"/UNLICENSE*; do
            [ -f "$file" ] || continue
            sum=$(sha256sum "$file" | cut -c1-12)
            cp "$file" "$tmp/texts/$sum"
            refs="$refs $sum"
        done
        echo "$name $version: $licence${refs:+ [$(echo $refs)]}"
    done <"$tmp/crates"
    echo
    echo "Font Adwaita Sans: SIL Open Font License 1.1 [font]"
} >"$tmp/out"
cp "$(dirname "$0")/../crates/niwoe-tokens/assets/fonts/LICENSE" "$tmp/texts/font"
for text in "$tmp"/texts/*; do
    printf '\n======== [%s] ========\n\n' "${text##*/}"
    cat "$text"
done >>"$tmp/out"
cp "$tmp/out" "$out"
