#!/bin/sh
# tools/cve/check.sh: the packages of a NIWOE installation against known CVEs
# (arch_cve.py). Runs on Arch, changes nothing on the system; daily in
# .github/workflows/security.yml. Ends with 1 when there is something to do.
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT

# An empty system with a fresh index: what would an installation bring?
# pacman wants to be root; fakeroot is enough, as nothing is installed.
mkdir -p "$work/db/local"
chmod 755 "$work" "$work/db"
sudo=
[ "$(id -u)" = 0 ] || sudo=fakeroot
$sudo pacman -Sy --dbpath "$work/db" --logfile /dev/null --disable-sandbox >/dev/null
# shellcheck disable=SC2046 # one word per package
$sudo pacman -Sp --dbpath "$work/db" --print-format '%n' \
    $(grep -v '^#' "$here/packages.txt") >"$work/names"
# The source of each package (%BASE%) is in the index only.
mkdir "$work/index"
for db in core extra; do bsdtar -xf "$work/db/sync/$db.db" -C "$work/index"; done
find "$work/index" -name desc -exec awk -v RS= '
    FNR == 1 { name = base = version = "" }
    { split($0, line, "\n") }
    line[1] == "%NAME%" { name = line[2] }
    line[1] == "%BASE%" { base = line[2] }
    line[1] == "%VERSION%" { print name, base, line[2] }
' {} + >"$work/all"
awk 'NR == FNR { want[$1]; next } $1 in want { print $2, $3 }' "$work/names" "$work/all" |
    sort -u >"$work/packages"

curl -fsS --compressed --retry 3 -o "$work/debian.json" \
    https://security-tracker.debian.org/tracker/data/json

# Another branch than Debian's: is Arch on the newest version of its own?
# No answer from upstream is a failure, not "up to date".
: >"$work/behind"
while read -r source url tag; do
    have=$(sed -n "s/^$source \(.*:\)\{0,1\}\([0-9.]*[0-9]\).*/\2/p" "$work/packages")
    [ -n "$have" ] || { echo "check.sh: $source is not installed any more" >&2; exit 1; }
    newest=$(cd "$work" && git ls-remote --tags --refs "$url" "$tag$(echo "$have" | cut -d. -f1,2).*" |
        sed "s|.*/$tag||" | grep -E '^[0-9.]+$' | sort -V | tail -n 1)
    [ -n "$newest" ] || { echo "check.sh: no versions from $url" >&2; exit 1; }
    [ "$have" = "$newest" ] || echo "$source $have $newest" >>"$work/behind"
done <<LIST
linux https://github.com/gregkh/linux v
openssl https://github.com/openssl/openssl openssl-
openssl-3 https://github.com/openssl/openssl openssl-
LIST
python3 -B "$here/arch_cve.py" --debian "$work/debian.json" --behind "$work/behind" <"$work/packages"
