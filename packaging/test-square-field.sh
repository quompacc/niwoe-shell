#!/bin/sh
# packaging/test-square-field.sh: the start image takes the square field for
# the disk's password only for a last user whose own file says so.
set -eu
root=$(cd "$(dirname "$0")/.." && pwd)
tmp=$(mktemp -d); trap 'rm -rf "$tmp"' EXIT
theme=usr/share/plymouth/themes/niwoe
sys=$tmp/sys; me=$(id -u); store=$sys/var/lib/niwoe/appearance/$me
mkdir -p "$sys/$theme" "$sys/etc" "$sys/var/cache/niwoe-greeter" "$store"
cp -r "$root/system/plymouth/niwoe/." "$sys/$theme"
printf 'root:x:0:0::/:/bin/sh\nmara:x:%s:100::/home/mara:/bin/sh\n' "$me" >"$sys/etc/passwd"
# try WANT WHAT: the picture in a new start image
try() {
    rm -rf "$tmp/init"; mkdir -p "$tmp/init/$theme"
    cp "$sys/$theme"/*.png "$tmp/init/$theme"
    initdir=$tmp/init dracutsysrootdir=$sys bash -euc '. "$0"; square_field' \
        "$root/system/dracut/90niwoe-boot/module-setup.sh"
    for name in password.png password@2x.png; do
        case $1 in square) from=$sys/$theme/square/$name ;; *) from=$sys/$theme/$name ;; esac
        cmp -s "$from" "$tmp/init/$theme/$name" || { echo "FAIL  $2"; exit 1; }
    done
    echo "PASS  $2"
}
try round "no last user"
printf 'mara\n' >"$sys/var/cache/niwoe-greeter/last-user"
try round "a user without a file"
echo round >"$store/corners"; try round "a round layout"
echo square >"$store/corners"; try square "a square layout"
echo squares >"$store/corners"; try round "another word"
mv "$store/corners" "$tmp/x"; echo square >"$tmp/x"; ln -s "$tmp/x" "$store/corners"
try round "a link"
rm "$store/corners"; echo square >"$store/corners"
printf 'nobody-here\n' >"$sys/var/cache/niwoe-greeter/last-user"; try round "an unknown user"
printf '.*' >"$sys/var/cache/niwoe-greeter/last-user"; try round "a name that is a pattern"
