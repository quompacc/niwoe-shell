# packaging/arch/trust-in-arch.sh: sourced in a fresh container. Arch's
# packages from the day in `lock`, NIWOE's from /srv/niwoe, its key trusted
# as an installer does it (docs/arch-pakete.md).
# shellcheck shell=bash
echo "Server=https://archive.archlinux.org/repos/$DAY/\$repo/os/\$arch" >/etc/pacman.d/mirrorlist
cp -r /given /srv/niwoe
chmod -R a+rX /srv/niwoe
pacman-key --init >/dev/null 2>&1
pacman-key --populate archlinux >/dev/null 2>&1
pacman-key --add /keys/niwoe.gpg >/dev/null 2>&1
pacman-key --lsign-key "$(cut -d: -f1 /keys/niwoe-trusted)" >/dev/null 2>&1
sed 's|^Server = .*|Server = file:///srv/niwoe|' /system/pacman/niwoe.conf >/etc/pacman.d/niwoe
grep -q '^SigLevel = Required$' /etc/pacman.d/niwoe
echo 'Include = /etc/pacman.d/niwoe' >>/etc/pacman.conf
