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
}
