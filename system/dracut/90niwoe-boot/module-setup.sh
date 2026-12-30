#!/bin/bash
# NIWOE: no root shell in the initramfs. When the system disk cannot be
# opened, dracut would start one without a password; rd.shell=0 stops that,
# and the hook says what happened before the computer restarts.

check() {
    return 0
}

depends() {
    return 0
}

install() {
    # With systemd in the initramfs dracut runs the second one when there is
    # to be no shell, then switches off.
    inst_hook emergency 90 "$moddir/niwoe-emergency.sh"
    inst_hook shutdown-emergency 90 "$moddir/niwoe-emergency.sh"
    inst_multiple -o stty
    echo "rd.shell=0" >"$initdir/etc/cmdline.d/90-niwoe.conf"
    # The language of the message; the initramfs has no locale.conf of its own.
    if grep -qs '^LANG=["'\'']*de' "${dracutsysrootdir-}/etc/locale.conf"; then
        : >"$initdir/etc/niwoe-emergency-de"
    fi
    square_field
}

# The field for the disk's password has square corners when the layout of the
# last user has them. That user's shell leaves the word for the login, in a
# folder everybody can write to: only a plain file of that user counts. Any
# doubt keeps the round field; the theme itself is in place already (dracut
# runs plymouth's module, 45, before this one).
square_field() {
    local root="${dracutsysrootdir-}" theme=/usr/share/plymouth/themes/niwoe
    local name uid file picture
    [ -d "$initdir$theme" ] && [ -d "$root$theme/square" ] || return 0
    name=$(head -c 64 "$root/var/cache/niwoe-greeter/last-user" 2>/dev/null) || return 0
    uid=$(awk -F: -v name="$name" '$1 == name { print $3; exit }' "$root/etc/passwd")
    [ -n "$uid" ] || return 0
    file="$root/var/lib/niwoe/appearance/$uid/corners"
    [ -f "$file" ] && [ ! -L "$file" ] && [ "$(stat -c %u "$file")" = "$uid" ] || return 0
    [ "$(head -c 8 "$file" | tr -d '\0')" = square ] || return 0
    for picture in "$root$theme"/square/*.png; do
        cp "$picture" "$initdir$theme/${picture##*/}" || return 0
    done
}
