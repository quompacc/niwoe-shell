#!/bin/bash
# packaging/arch/install-in-arch.sh: called by verify.sh in a fresh Arch.
# Installs the desktop from the signed repository and looks at the result.
set -euo pipefail
. /arch/trust-in-arch.sh
bad=0
check() { if "${@:2}" >/tmp/check 2>&1; then echo "PASS $1"; else echo "FAIL $1"; sed 's/^/     /' /tmp/check; bad=1; fi; }

pacman -Syu --noconfirm >/tmp/log 2>&1 || { tail -20 /tmp/log; exit 1; }
names=$(pacman -Slq niwoe)
# shellcheck disable=SC2046,SC2086 # lists of names
if pacman -S --noconfirm --overwrite /etc/pacman.d/niwoe $names dracut >/tmp/log 2>&1; then
	echo "PASS every package installs: $(echo $names)"
else
	tail -20 /tmp/log; exit 1
fi
grep -iE -B3 '^(error|warning)' /tmp/log | head -20 || :
changed() { pacman -Qkkq $names | grep -v ' /usr/share/doc$' || :; } # the image leaves /usr/share/doc out
check "files are as in the packages" test -z "$(changed)"
check "the key is known after the package" pacman-key --list-keys "$(cut -d: -f1 /keys/niwoe-trusted)"
missing() {
	local f
	for f in $(pacman -Qlq $names | grep -E '^/usr/(bin|libexec)/.'); do
		[ -d "$f" ] || { ldd "$f" 2>/dev/null | grep 'not found' && echo "$f"; }
	done
	true
}
check "no library is missing" test -z "$(missing)"
check "the units are valid" systemd-analyze verify --man=no \
	niwoe-greetd.service niwoe-boot-success.service
check "the user units are valid" env XDG_RUNTIME_DIR=/tmp systemd-analyze verify --man=no --user \
	/usr/lib/systemd/user/niwoe-session.target /usr/lib/systemd/user/xdg-desktop-portal-niwoe.service
systemctl preset-all >/dev/null 2>&1
on() { systemctl is-enabled "$1" | grep -qE '^(enabled|alias)$'; }
for unit in niwoe-greetd.service niwoe-boot-success.service NetworkManager.service systemd-resolved.service \
	systemd-timesyncd.service bluetooth.service cups.socket avahi-daemon.service paccache.timer \
	linux-modules-cleanup.service udisks2.service power-profiles-daemon.service fstrim.timer; do
	if systemctl cat "$unit" >/dev/null 2>&1; then check "$unit is on" on "$unit"; else echo "SKIP $unit is not installed"; fi
done
off() { ! on "$1"; }
for unit in greetd.service sshd.service systemd-networkd.service cups.service getty@tty1.service; do
	check "$unit is off" off "$unit"
done
check "the login is the display manager" test "$(readlink /etc/systemd/system/display-manager.service)" = /usr/lib/systemd/system/niwoe-greetd.service
systemd-tmpfiles --create niwoe-greeter.conf
check "the login's folder is only the login's" test "$(stat -c '%U %a' /var/cache/niwoe-greeter)" = "greeter 700"
check "each PAM file finds its parts" bash -c '
	for m in $(cat /etc/pam.d/niwoe-* | grep -oE "^[a-z].*pam_[a-z_]+\.so" | grep -oE "pam_[a-z_]+\.so"); do [ -e /usr/lib/security/$m ] || exit 1; done
	for i in $(sed -n "s/^[a-z]* *include *//p" /etc/pam.d/niwoe-*); do [ -e /etc/pam.d/$i ] || exit 1; done'
check "the desktop entries are valid" desktop-file-validate /usr/share/applications/org.niwoe.*.desktop
check "the Plymouth theme and the GRUB scripts are there" test -s /usr/share/plymouth/themes/niwoe/niwoe.script -a -x /etc/grub.d/05_niwoe
exit $bad
