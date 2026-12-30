#!/bin/sh
# tools/cve/check.sh: the packages of a NIWOE installation against known CVEs
# (void_cve.py). Runs on Void, changes nothing on the system; daily in
# .github/workflows/security.yml. Ends with 1 when something is new.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
root=$(cd "$here/../.." && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
void=https://repo-default.voidlinux.org/current
niwoe=https://github.com/quompacc/niwoe-shell/releases/download/current
export XBPS_ARCH=x86_64

mkdir -p "$work/root/var/db/xbps/keys"
cp /var/db/xbps/keys/*.plist "$work/root/var/db/xbps/keys/"
find "$root/system" "$root/packaging" -name '*.plist' -exec cp {} "$work/root/var/db/xbps/keys/" \;
set -- -r "$work/root" --repository="$niwoe" --repository="$void" --repository="$void/nonfree"

# The package lists are fetched once, everything after reads them from disk.
yes | xbps-install "$@" -S >/dev/null
# shellcheck disable=SC2046 # one word per package
xbps-install "$@" -n $(grep -v '^#' "$here/packages.txt") >"$work/plan"
cut -d' ' -f1 "$work/plan" | xargs -P 4 -I '{}' sh -c '
    pkgver=$1; shift
    source=$(xbps-query "$@" -R -p source-revisions "$pkgver" | head -n 1)
    source=${source%%:*}
    echo "$pkgver ${source:-${pkgver%-*}}"
' _ '{}' "$@" >"$work/packages"

curl -fsS --compressed --retry 3 -o "$work/debian.json" \
    https://security-tracker.debian.org/tracker/data/json

# Kept on a branch upstream still repairs: is Void on its newest version?
# No answer from upstream is a failure, not "up to date".
: >"$work/behind"
while read -r source url tags; do
    have=$(sed -n "s/^.*-\([0-9][^ ]*\)_[0-9]* $source\$/\1/p" "$work/packages" | head -n 1)
    [ -n "$have" ] || continue
    newest=$(cd "$work" && git ls-remote --tags --refs "$url" "*$tags*" | sed 's|.*/||; s/^[^0-9]*//' |
        grep -E '^[0-9.]+$' | sort -V | tail -n 1)
    [ -n "$newest" ] || { echo "check.sh: no versions from $url" >&2; exit 1; }
    [ "$have" = "$newest" ] || echo "$source $have $newest" >>"$work/behind"
done <<LIST
linux6.18 https://github.com/gregkh/linux v6.18.
openssl https://github.com/openssl/openssl openssl-3.5.
ffmpeg6 https://github.com/FFmpeg/FFmpeg n6.1
libxml2 https://gitlab.gnome.org/GNOME/libxml2.git v2.13.
libwebkit2gtk41 https://github.com/WebKit/WebKit webkitgtk-2.[0-9][02468].
eudev https://github.com/eudev-project/eudev v3.
elogind https://github.com/elogind/elogind v2
LIST
python3 -B "$here/void_cve.py" --debian "$work/debian.json" --behind "$work/behind" <"$work/packages"
