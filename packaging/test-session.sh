#!/bin/sh
# packaging/test-session.sh: niwoe-session's handling of the user's niri
# file, with replaced paths and programs. Runs anywhere, touches only a
# temporary directory.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
t=$(mktemp -d)
trap 'rm -rf "$t"' EXIT
mkdir -p "$t/etc" "$t/bin" "$t/home/.config/niri"
cp "$root/system/niri/config.kdl" "$t/etc/config.kdl"
printf '#!/bin/sh\nexit 0\n' >"$t/bin/dbus-run-session"
chmod +x "$t/bin/dbus-run-session"
sed -e "s#/etc/niwoe/niri/config.kdl#$t/etc/config.kdl#g" \
    -e "s#/usr/share/niwoe/niri-config.sums#$t/sums#g" \
    "$root/system/session/niwoe-session" >"$t/session"
user=$t/home/.config/niri/config.kdl
fails=0
run() { env -i PATH="$t/bin:$PATH" HOME="$t/home" sh "$t/session"; }
check() {
    d=$1
    shift
    if "$@"; then echo "PASS $d"; else echo "FAIL $d"; fails=$((fails + 1)); fi
}

cp "$root/system/niri/config.sums" "$t/sums"
check "the shipped file is listed (run after every change: sha256sum)" \
    grep -qxF "$(sha256sum <"$t/etc/config.kdl" | cut -d' ' -f1)" "$t/sums"
run
check "a new user gets the template" cmp -s "$user" "$t/etc/config.kdl"
echo "// old" >"$user"
{ sha256sum <"$user" | cut -d' ' -f1; cat "$t/sums"; } >"$t/sums.new"
mv "$t/sums.new" "$t/sums"
run
check "an unchanged older copy is renewed" cmp -s "$user" "$t/etc/config.kdl"
cp "$t/etc/config.kdl" "$t/newest"
echo "// old" >"$t/etc/config.kdl"
run
check "an older template never replaces a newer copy" cmp -s "$user" "$t/newest"
echo "// edited" >"$t/etc/config.kdl"
run
check "an edited template replaces nothing" cmp -s "$user" "$t/newest"
cp "$t/newest" "$t/etc/config.kdl"
echo "// mine" >"$user"
run
check "a changed file stays" grep -qx "// mine" "$user"
rm "$user"
echo "// old" >"$t/linked"
ln -s "$t/linked" "$user"
run
check "a link stays" [ -L "$user" ]
check "its file too" grep -qx "// old" "$t/linked"
check "nothing is left behind" [ -z "$(find "$t/home" -name '*.niwoe-new')" ]
[ "$fails" = 0 ]
