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
printf '#!/bin/sh\nexec "$@"\n' >"$t/bin/dbus-run-session"
printf '#!/bin/sh\necho "$*" >"%s/niri-ran"\n' "$t" >"$t/bin/niri"
# A keyring that hangs for a while: the desktop must not wait for it.
printf '#!/bin/sh\necho "$*" >"%s/keyring-ran"\nexec sleep 3\n' "$t" \
    >"$t/bin/gnome-keyring-daemon"
printf '#!/bin/sh\npwd >"%s/user-dirs-ran"\nexit 1\n' "$t" >"$t/bin/xdg-user-dirs-update"
chmod +x "$t/bin/"*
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
before=$(date +%s)
run
check "niri starts without waiting for the keyring" \
    [ "$(cat "$t/niri-ran")" = --session -a $(($(date +%s) - before)) -lt 3 ]
check "the user's folders are made from /usr, where their translations are found" \
    [ "$(cat "$t/user-dirs-ran")" = /usr ]
for _ in 1 2 3 4 5 6 7 8 9 10; do
    [ -e "$t/keyring-ran" ] && break
    sleep 0.1
done
check "the session claims the keyring the login opened" \
    grep -qx -- "--start --components=secrets" "$t/keyring-ran"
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

# The own compositor and what follows when it ends: $1 its exit code, $2 what
# it does before.
own() {
    printf '#!/bin/sh\n%s\nexit %s\n' "$2" "$1" >"$t/bin/niwoe-compositor"
    chmod +x "$t/bin/niwoe-compositor"
    rm -f "$t/niri-ran"
    sed -i "s#/usr/bin/niwoe-compositor#$t/bin/niwoe-compositor#g" "$t/session"
    env -i PATH="$t/bin:$PATH" HOME="$t/home" XDG_RUNTIME_DIR="$t/run" \
        sh "$t/session" niwoe || :
}
lock="mkdir -p \"\$XDG_RUNTIME_DIR/niwoe/screen-lock\"; : >\"\$XDG_RUNTIME_DIR/niwoe/screen-lock/locked\""
own 3 :
check "no desktop: niri takes over" [ -e "$t/niri-ran" ]
own 1 :
check "a desktop that breaks at once: niri takes over" [ -e "$t/niri-ran" ]
own 0 :
check "logging out ends the session" [ ! -e "$t/niri-ran" ]
own 1 "$lock"
check "broken while locked: the login comes back, never niri" [ ! -e "$t/niri-ran" ]
own 3 "$lock"
check "the same whatever it says" [ ! -e "$t/niri-ran" ]
own 1 :
check "a lock of the session before does not count" [ -e "$t/niri-ran" ]
own 1 "sleep 11"
check "broken later: the login comes back" [ ! -e "$t/niri-ran" ]
[ "$fails" = 0 ]
