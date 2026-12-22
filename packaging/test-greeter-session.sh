#!/bin/sh
# packaging/test-greeter-session.sh: when niwoe-greeter-session starts niri
# and when the text login, with stand-ins for all three programs.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
mkdir "$tmp/bin" "$tmp/cache"
printf '#!/bin/sh\nexit 0\n' >"$tmp/bin/niwoe-greeter"
printf '#!/bin/sh\necho text\n' >"$tmp/bin/tuigreet"
# A configuration is valid when it says so; one with a broken look.kdl next
# to it is not.
cat >"$tmp/bin/niri" <<'N'
#!/bin/sh
if [ "$1" = validate ]; then
    grep -q valid "$3" && ! grep -qs broken "$NIWOE_GREETER_CACHE/look.kdl"; exit
fi
echo niri >"$NIWOE_GREETER_CACHE/started"
N
chmod +x "$tmp"/bin/*
export PATH="$tmp/bin:$PATH" NIWOE_GREETER_CACHE="$tmp/cache" XDG_RUNTIME_DIR="$tmp"
start() { # what the login came up as
    rm -f "$tmp/cache/started"
    out=$(NIWOE_GREETER_CONFIG="$tmp/$1" sh "$root/system/session/niwoe-greeter-session" 2>/dev/null)
    [ ! -e "$tmp/cache/started" ] || out=niri
    echo "$out"
}
expect() { [ "$2" = "$3" ] && echo "PASS $1" || { echo "FAIL $1: $2, not $3"; exit 1; }; }
echo valid >"$tmp/good"; echo nonsense >"$tmp/bad"

expect "a valid configuration starts niri" "$(start good)" niri
echo broken >"$tmp/cache/look.kdl"
expect "a broken look.kdl is dropped" "$(start good)" niri
expect "an invalid configuration starts the text login" "$(start bad)" text
start good >/dev/null; start good >/dev/null
expect "the third start in a minute is still niri" "$(start good)" niri
expect "the fourth is the text login" "$(start good)" text
expect "afterwards niri gets its chance again" "$(start good)" niri
old=$(($(date +%s) - 300)); printf '%s\n' $old $old $old >"$tmp/cache/starts"
expect "old starts do not count" "$(start good)" niri
later=$(($(date +%s) + 9999)); printf '%s\n' $later $later $later >"$tmp/cache/starts"
expect "nor do starts before the clock was set back" "$(start good)" niri
