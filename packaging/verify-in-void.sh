#!/bin/sh
# packaging/verify-in-void.sh <fingerprint>: the checks of
# packaging/verify.sh, run inside a fresh Void container (root there).
# /srv/niwoe is the signed repository, /srv/niwoe-repo.plist its public key.
set -u

fp=$1
fails=0
pass() { echo "PASS $*"; }
fail() { echo "FAIL $*"; fails=$((fails + 1)); }
check() { # check <description> <command...>
    d=$1
    shift
    if "$@" >/tmp/check.out 2>&1; then pass "$d"; else fail "$d"; sed 's/^/     /' /tmp/check.out; fi
}
mode_owner() { [ "$(stat -c '%a %U:%G' "$1")" = "$2" ]; }

# serve <dir> <port>: the repository at http://127.0.0.1:<port>, the only
# NIWOE repository the client knows; cached NIWOE packages are dropped.
serve() {
    darkhttpd "$1" --addr 127.0.0.1 --port "$2" --daemon >/dev/null 2>&1
    sleep 0.5
    echo "repository=http://127.0.0.1:$2" >/etc/xbps.d/90-niwoe.conf
    rm -f /var/cache/xbps/niwoe-*
    xbps-remove -Ry niwoe-desktop niwoe-boot niwoe-greeter niwoe-shell niwoe-pkgd niwoe-preview niwoe-player niwoe-music niwoe-files niwoe-passwords niwoe-mail niwoe-catalog niwoe-cursors niwoe-compositor niwoe-repo >/dev/null 2>&1
}

echo "== Setup (Void packages only, as on a fresh system)"
xbps-install -Syu xbps >/dev/null 2>&1
xbps-install -yu >/dev/null 2>&1
xbps-install -y darkhttpd openssl >/dev/null 2>&1 || { echo "setup failed"; exit 2; }
rm -f /var/cache/xbps/niwoe-*

# The installer puts the public key in place; no question on first sync.
# Masks the address niwoe-repo brings: only the repository here counts.
: >/etc/xbps.d/20-niwoe.conf
cp /srv/niwoe-repo.plist "/var/db/xbps/keys/$fp.plist"
serve /srv/niwoe 8080
xbps-install -S </dev/null >/tmp/sync.out 2>&1
if grep -q "import this public key" /tmp/sync.out; then
    fail "trusted key: xbps asked to import it"
else
    pass "trusted key: sync without a question"
fi

echo "== Dry run"
xbps-install -n niwoe-desktop >/tmp/dry.out 2>&1
check "dry run resolves niwoe-desktop" grep -q '^niwoe-desktop-' /tmp/dry.out
echo "     $(grep -c ' install ' /tmp/dry.out) packages would be installed"

echo "== Install"
xbps-install -y niwoe-desktop >/tmp/install.out 2>&1
check "xbps-install -y niwoe-desktop" grep -q "niwoe-desktop-.*: installed successfully" /tmp/install.out
for p in niwoe-shell niwoe-greeter niwoe-boot niwoe-pkgd niwoe-preview niwoe-player niwoe-music niwoe-files niwoe-passwords niwoe-catalog niwoe-cursors niwoe-repo; do
    check "$p installed" xbps-query "$p"
done
# Not in the meta package yet, so by name.
xbps-install -y niwoe-mail >>/tmp/install.out 2>&1
check "niwoe-mail installed" xbps-query niwoe-mail
# 2.4.20 loses the address of network printers and has known holes.
check "CUPS is Void's own, 2.4.21 or newer" sh -c 'v=$(xbps-query -p pkgver cups) &&
    [ "$(printf "%s\n" 2.4.21 "${v#cups-}" | sort -V | head -1)" = 2.4.21 ] &&
    xbps-query -p repository cups | grep -q voidlinux'
# Void's 1.1.1 can hang after an iPhone is unplugged (packaging/usbmuxd).
usbmuxd_now=$(xbps-query -p pkgver usbmuxd)
usbmuxd_ours=$(xbps-query -i --repository=http://127.0.0.1:8080 -p pkgver usbmuxd)
check "usbmuxd is the one of this release (${usbmuxd_ours:-none})" [ "${usbmuxd_ours:-$usbmuxd_now}" = "$usbmuxd_now" ]
check "usbmuxd keeps its udev rule and account" sh -c 'grep -q "/usr/bin/usbmuxd --user usbmux --udev" /usr/lib/udev/rules.d/39-usbmuxd.rules && getent passwd usbmux'
# In the repository only when built with it (packaging/build.sh).
ours=0
if ls /srv/niwoe/niwoe-compositor-*.xbps >/dev/null 2>&1; then
    ours=1
    xbps-install -y niwoe-compositor >/tmp/compositor.out 2>&1
    check "niwoe-compositor installed, same version as the shell" sh -c '
        [ "$(xbps-query -p pkgver niwoe-compositor | sed "s/.*-//")" = "$(xbps-query -p pkgver niwoe-shell | sed "s/.*-//")" ]'
    check "it says which commit it was built from" grep -Eq "^niwoe-compositor [0-9a-f]{12}$" /usr/share/doc/niwoe-compositor/source
    check "/usr/bin/niwoe-compositor 755 root" mode_owner /usr/bin/niwoe-compositor "755 root:root"
    check "its start script parses, 755" sh -c 'sh -n /usr/libexec/niwoe-compositor-start && test -x /usr/libexec/niwoe-compositor-start'
    check "portals for both sessions" test -f /etc/xdg-desktop-portal/niwoe-portals.conf -a -f /etc/xdg-desktop-portal/niri-portals.conf
    check "X11 programs have their helper" sh -c 'command -v xwayland-satellite'
    # No seat and no graphics card here: exactly the case niwoe-session has
    # to notice to go on with niri.
    check "without a graphics card it ends with 3" sh -c '
        XDG_RUNTIME_DIR=/tmp timeout 20 niwoe-compositor --session >/dev/null 2>&1; [ $? = 3 ]'
else
    echo "     no niwoe-compositor in this repository"
fi
check "RSA signatures verified" grep -q "verifying RSA signature" /tmp/install.out
grep -E "^(niwoe|WARNING|ERROR)" /tmp/install.out | grep -v "installed successfully" | sed 's/^/     /'
check "xbps-pkgdb -a" xbps-pkgdb -a
check "shared libraries of all binaries found" sh -c '! ldd /usr/bin/niwoe-* /usr/libexec/niwoe-pkgd 2>/dev/null | grep -q "not found"'

echo "== Owners and modes"
for f in niwoe-shell niwoe-ctl niwoe-lock niwoe-polkit-agent niwoe-screenshot niwoe-greeter niwoe-preview niwoe-player niwoe-music niwoe-files niwoe-passwords niwoe-mail niwoe-mail-page \
    niwoe-session niwoe-greeter-session; do
    check "/usr/bin/$f 755 root" mode_owner "/usr/bin/$f" "755 root:root"
done
check "/var/cache/niwoe-greeter 700 _greeter" mode_owner /var/cache/niwoe-greeter "700 _greeter:_greeter"
check "/var/lib/niwoe/appearance 1777 root" mode_owner /var/lib/niwoe/appearance "1777 root:root"
check "/etc/sv/niwoe-greetd/run 755" mode_owner /etc/sv/niwoe-greetd/run "755 root:root"
check "/etc/pam.d/niwoe-lock 644" mode_owner /etc/pam.d/niwoe-lock "644 root:root"
check "store catalogue 644" mode_owner /usr/share/niwoe/catalog/details.tsv "644 root:root"
check "store catalogue has icons" sh -c 'ls /usr/share/niwoe/catalog/icons/*.svg >/dev/null'
check "PipeWire starts WirePlumber (link resolves)" test -f /etc/pipewire/pipewire.conf.d/10-wireplumber.conf
check "PipeWire starts the Pulse server (link resolves)" test -f /etc/pipewire/pipewire.conf.d/20-pipewire-pulse.conf
check "greetd config untouched" sh -c 'xbps-pkgdb greetd'
# One list of all files with their packages: asking for the owner of each file
# took minutes.
xbps-query -l | cut -d" " -f2 | while read -r pkg; do
    xbps-query -f "$pkg" | sed "s/ -> .*//; s#^#$(xbps-uhelper getpkgname "$pkg") #"
done >/tmp/files.txt
check "every NIWOE file has exactly one owner" awk '
    { owners[$2] = owners[$2] " " $1; n[$2]++ }
    $1 ~ /^niwoe-/ { ours[$2]; count++ }
    END {
        for (f in ours) if (n[f] != 1) { print f ":" owners[f]; bad = 1 }
        exit bad || count < 100
    }' /tmp/files.txt
check "niri accepts config.kdl" niri validate -c /etc/niwoe/niri/config.kdl
check "niri accepts greeter.kdl" niri validate -c /etc/niwoe/niri/greeter.kdl
check "shell scripts parse" sh -n /usr/bin/niwoe-session /usr/bin/niwoe-greeter-session \
    /etc/sv/niwoe-greetd/run /etc/grub.d/05_niwoe /etc/grub.d/09_niwoe_linux \
    /etc/runit/shutdown.d/05-niwoe-splash.sh /etc/grub.d/01_niwoe_lock /usr/libexec/niwoe-emergency \
    /etc/runit/core-services/00-niwoe-emergency.sh /usr/lib/dracut/modules.d/90niwoe-boot/niwoe-emergency.sh
check "the shipped niri file is in the list of known ones" sh -c 'grep -qxF "$(sha256sum </etc/niwoe/niri/config.kdl | cut -d" " -f1)" /usr/share/niwoe/niri-config.sums'
check "Flathub is off, its key is ours" sh -c '! flatpak remotes --columns=name | grep -q flathub &&
    grep -q ^GPGKey= /usr/share/niwoe/flathub.flatpakrepo'
check "a failed start opens our menu, no shell" sh -c '. /etc/runit/functions; detect_container
    . /etc/runit/core-services/00-niwoe-emergency.sh; type emergency_shell | grep -q libexec/niwoe-emergency &&
    ! type emergency_shell | grep -q "sh -l"; test -x /usr/libexec/niwoe-emergency'
check "an empty resolv.conf is written anew, square field pictures are there" sh -c '
    test -x /usr/lib/NetworkManager/dispatcher.d/50-niwoe-resolv &&
    sh -n /usr/lib/NetworkManager/dispatcher.d/50-niwoe-resolv &&
    test -f /usr/share/plymouth/themes/niwoe/square/password@2x.png'
check "greetd accepts --config" sh -c 'greetd --help | grep -q -- --config'
check "INSTALL message of niwoe-greeter shown" grep -q "ln -s /etc/sv/niwoe-greetd /var/service/" /tmp/install.out
check "service not enabled by the package" test ! -e /var/service/niwoe-greetd

echo "== Full name: helper and policy"
check "/usr/libexec/niwoe-set-full-name 755 root, not in PATH" sh -c '[ "$(stat -c "%a %U:%G" /usr/libexec/niwoe-set-full-name)" = "755 root:root" ] &&
    ! command -v niwoe-set-full-name'
check "its policy 644 root" mode_owner /usr/share/polkit-1/actions/org.niwoe.account.policy "644 root:root"
check "it renames only the caller, keeps the rest and refuses what breaks passwd" sh -c '
    f=/usr/libexec/niwoe-set-full-name
    useradd -m -c "Alt,Raum 3" namecheck && uid=$(id -u namecheck) && cp /etc/passwd /tmp/passwd.0 &&
    ! $f Neu 2>/dev/null && ! PKEXEC_UID=0 $f Neu 2>/dev/null &&
    ! PKEXEC_UID=$uid $f "x:0:0" 2>/dev/null && ! PKEXEC_UID=$uid $f a b 2>/dev/null &&
    cmp -s /etc/passwd /tmp/passwd.0 && PKEXEC_UID=$uid $f "Ida Falk" &&
    [ "$(getent passwd namecheck | cut -d: -f5)" = "Ida Falk,Raum 3" ] &&
    [ "$(diff /tmp/passwd.0 /etc/passwd | grep -c "^>")" = 1 ]; ok=$?
    userdel -r namecheck >/dev/null 2>&1; exit $ok'

echo "== Clock: helper and policy"
check "/usr/libexec/niwoe-set-clock 755 root, not in PATH" sh -c '[ "$(stat -c "%a %U:%G" /usr/libexec/niwoe-set-clock)" = "755 root:root" ] &&
    ! command -v niwoe-set-clock'
check "its policy 644 root" mode_owner /usr/share/polkit-1/actions/org.niwoe.clock.policy "644 root:root"
check "it sets a real zone only, and nothing without root" sh -c '
    f=/usr/libexec/niwoe-set-clock; old=$(readlink /etc/localtime)
    $f zone Asia/Tokyo && [ "$(date -d @0 +%H)" = 09 ] &&
    [ "$(readlink /etc/localtime)" = /usr/share/zoneinfo/Asia/Tokyo ] &&
    ! $f zone ../../../etc/passwd 2>/dev/null && ! $f zone Europe 2>/dev/null &&
    ! $f time 0 2>/dev/null && ! $f network 2>/dev/null &&
    ! setpriv --reuid 65534 --clear-groups $f zone UTC 2>/dev/null &&
    [ "$(readlink /etc/localtime)" = /usr/share/zoneinfo/Asia/Tokyo ]; ok=$?
    if [ -n "$old" ]; then ln -sfn "$old" /etc/localtime; else rm -f /etc/localtime; fi; exit $ok'

echo "== Package service: files, D-Bus activation, polkit"
check "/usr/libexec/niwoe-pkgd 755 root" mode_owner /usr/libexec/niwoe-pkgd "755 root:root"
for f in /usr/share/dbus-1/system-services/org.niwoe.Packages1.service \
    /usr/share/dbus-1/system.d/org.niwoe.Packages1.conf \
    /usr/share/polkit-1/actions/org.niwoe.packages.policy; do
    check "$f 644 root" mode_owner "$f" "644 root:root"
done
check "/usr/bin/niwoe-rollback 755, parses, refuses without Btrfs" sh -c 'test -x /usr/bin/niwoe-rollback &&
    sh -n /usr/bin/niwoe-rollback && ! niwoe-rollback >/dev/null 2>&1'
check "boot menu entries for snapshots: grub.d file and kernel hooks, silent without Btrfs" sh -c '
    test -x /etc/grub.d/42_niwoe_snapshots && /etc/grub.d/42_niwoe_snapshots | grep -q niwoe-snapshots.cfg &&
    for d in post-install post-remove; do
        test -x /etc/kernel.d/$d/60-niwoe-rollback || exit 1
        [ -z "$(/etc/kernel.d/$d/60-niwoe-rollback 2>&1)" ] || exit 1
    done'
check "Breeze mouse pointers" sh -c 'for t in NIWOE_Breeze NIWOE_Breeze_Light; do test -s /usr/share/icons/$t/cursors/default || exit 1; done'
check "niwoe-repo owns the trusted key" sh -c "xbps-query -o '/var/db/xbps/keys/$fp.plist' | grep -q ^niwoe-repo- &&
    cmp /srv/niwoe-repo.plist '/var/db/xbps/keys/$fp.plist'"
check "niwoe-repo adds one https repository" sh -c 'test "$(grep -c ^repository=https:// /usr/share/xbps.d/20-niwoe.conf)" = 1'
check "licences of the built-in software" sh -c 'grep -q "Open Font License" /usr/share/licenses/niwoe-shell/THIRD-PARTY.txt &&
    test -s /usr/share/licenses/niwoe-pkgd/THIRD-PARTY.txt && test -s /usr/share/licenses/niwoe-portal/THIRD-PARTY.txt &&
    test -s /usr/share/licenses/niwoe-preview/THIRD-PARTY.txt &&
    test -s /usr/share/licenses/niwoe-player/THIRD-PARTY.txt &&
    test -s /usr/share/licenses/niwoe-music/THIRD-PARTY.txt &&
    test -s /usr/share/licenses/niwoe-files/THIRD-PARTY.txt &&
    test -s /usr/share/licenses/niwoe-passwords/THIRD-PARTY.txt'
check "the preview is the default for pictures and has its readers" sh -c 'command -v ffmpeg heif-dec >/dev/null &&
    grep -q "^image/jpeg=org.niwoe.Preview.desktop" /etc/xdg/niwoe-mimeapps.list &&
    desktop-file-validate /usr/share/applications/org.niwoe.Viewer.desktop'
check "the preview is the default for texts and PDF" sh -c 'command -v xdg-open bwrap pdfinfo pdftoppm pdftotext >/dev/null &&
    grep -q "^application/pdf=org.niwoe.Preview.desktop" /etc/xdg/niwoe-mimeapps.list &&
    grep -q "^model/stl=org.niwoe.Preview.desktop" /etc/xdg/niwoe-mimeapps.list &&
    grep -q "^text/plain=org.niwoe.Preview.desktop" /etc/xdg/niwoe-mimeapps.list &&
    grep -q "^text/markdown=org.niwoe.Preview.desktop" /etc/xdg/niwoe-mimeapps.list &&
    desktop-file-validate /usr/share/applications/org.niwoe.Preview.desktop'
check "the player is the default for films and music and mpv takes its options" sh -c 'grep -q "^video/mp4=org.niwoe.Player.desktop" /etc/xdg/niwoe-mimeapps.list &&
    grep -q "^audio/flac=org.niwoe.Player.desktop" /etc/xdg/niwoe-mimeapps.list && test -s /usr/share/niwoe/player/niwoe.lua &&
    desktop-file-validate /usr/share/applications/org.niwoe.Player.desktop &&
    ! timeout 5 niwoe-player /nothing.mkv 2>&1 | grep -iE "parsing|option not found|lua error|niwoe-player:"'
check "the music collection has what it plays and searches with" sh -c 'command -v mpv yt-dlp qjs curl >/dev/null &&
    desktop-file-validate /usr/share/applications/org.niwoe.Music.desktop'
check "the file manager is the default and has its tools" sh -c 'command -v xdg-open 7z heif-dec usbmuxd >/dev/null &&
    grep -q "^inode/directory=org.niwoe.Files.desktop" /etc/xdg/niwoe-mimeapps.list &&
    grep -q "^Name=org.freedesktop.FileManager1" /usr/share/dbus-1/services/org.niwoe.Files.FileManager1.service &&
    desktop-file-validate /usr/share/applications/org.niwoe.Files.desktop'
check "a KeePass database opens with our password manager" sh -c 'desktop-file-validate /usr/share/applications/org.niwoe.Passwords.desktop &&
    grep -q "^application/x-keepass2=org.niwoe.Passwords.desktop" /etc/xdg/niwoe-mimeapps.list &&
    grep -q "application/x-keepass2:\*.kdbx" /usr/share/mime/globs2 &&
    grep -q "Passwords" /etc/niwoe/niri/config.kdl'
check "the mail program has its tools and names its sources" sh -c 'command -v curl secret-tool gnome-keyring-daemon >/dev/null &&
    test -s /etc/ssl/certs/ca-certificates.crt && test -s /usr/share/licenses/niwoe-mail/THIRD-PARTY.txt &&
    grep -q "Mozilla Public" /usr/share/licenses/niwoe-mail/PROVIDERS.txt &&
    desktop-file-validate /usr/share/applications/org.niwoe.Mail.desktop'
check "the mail program does not bring WebKit along" sh -c '! xbps-query libwebkit2gtk41'
xbps-install -y libwebkit2gtk41 mesa-dri >>/tmp/install.out 2>&1
# The sandbox itself may not start in this container; the engine and all it is
# asked for has to be there.
check "the mail program finds WebKit" sh -c 'echo "<p>x</p>" | env -i HOME=/tmp XDG_RUNTIME_DIR=/tmp WAYLAND_DISPLAY=screen GDK_BACKEND=wayland WEBKIT_DISABLE_COMPOSITING_MODE=1 timeout 60 niwoe-mail-page 300 1 | head -n 1 | grep -q "^300 "'
check "the settings and the store can be started like programs" sh -c 'desktop-file-validate /usr/share/applications/org.niwoe.Settings.desktop &&
    desktop-file-validate /usr/share/applications/org.niwoe.Store.desktop'
check "niwoe-pkgd is not in PATH" sh -c '! command -v niwoe-pkgd'
# A system bus as on a booted system; the service and polkitd come by
# activation. A user without a login session calls, as from ssh.
dbus-uuidgen --ensure
mkdir -p /run/dbus
dbus-daemon --system --fork
useradd -m probe >/dev/null 2>&1
as_probe() { su -s /bin/sh probe -c "dbus-send --system --print-reply $*"; }
pkgd="--dest=org.niwoe.Packages1 /org/niwoe/Packages1 org.niwoe.Packages1"
check "GetState as a user starts the service (activation)" sh -c "$(command -v su) -s /bin/sh probe -c 'dbus-send --system --print-reply $pkgd.GetState' | grep -q idle"
check "the service runs as root" sh -c '
    for d in /proc/[0-9]*; do
        [ "$(cat $d/comm 2>/dev/null)" = niwoe-pkgd ] && [ "$(stat -c %U $d)" = root ] && exit 0
    done
    exit 1'
as_probe "$pkgd.CheckUpdates" >/tmp/cu.out 2>&1
check "CheckUpdates without an active session refused" grep -q AccessDenied /tmp/cu.out
as_probe "$pkgd.Remove array:string:sl" >/tmp/rm.out 2>&1
check "Remove without admin refused" grep -q AccessDenied /tmp/rm.out
as_probe "$pkgd.Install array:string:-y" >/tmp/inv.out 2>&1
check "an option as package name refused before polkit" grep -q InvalidArgs /tmp/inv.out
as_probe --dest=org.freedesktop.DBus /org/freedesktop/DBus org.freedesktop.DBus.RequestName \
    string:org.niwoe.Packages1 uint32:0 >/tmp/own.out 2>&1
check "a user cannot own the service's name" grep -q AccessDenied /tmp/own.out
check "nothing installed or changed by the refused calls" sh -c '! xbps-query sl && test ! -e /var/log/niwoe-pkgd'
for d in /proc/[0-9]*; do
    case "$(cat "$d/comm" 2>/dev/null)" in niwoe-pkgd | dbus-daemon | polkitd) kill "${d#/proc/}" ;; esac
done

echo "== conf_files survive a reinstall"
echo "// local change" >>/etc/niwoe/niri/config.kdl
xbps-install -yf niwoe-shell >/dev/null 2>&1
check "changed /etc/niwoe/niri/config.kdl kept" grep -q "local change" /etc/niwoe/niri/config.kdl
sed -i '/local change/d' /etc/niwoe/niri/config.kdl

echo "== Removal"
[ "$ours" = 0 ] || xbps-remove -y niwoe-compositor >/dev/null 2>&1
xbps-remove -Ry niwoe-mail >/dev/null 2>&1
xbps-remove -Ry niwoe-desktop >/tmp/remove.out 2>&1
check "xbps-remove -R niwoe-desktop" sh -c '! xbps-query niwoe-shell && ! xbps-query niwoe-greeter && ! xbps-query niwoe-boot && ! xbps-query niwoe-pkgd && ! xbps-query niwoe-catalog && ! xbps-query niwoe-cursors && ! xbps-query niwoe-repo'
find / -xdev \( -path /proc -o -path /sys -o -path /srv -o -path /var/cache/xbps -o -path /etc/xbps.d \
    -o -path /var/db/xbps \) -prune -o -name '*niwoe*' -print >/tmp/left.out
check "nothing named niwoe left" test ! -s /tmp/left.out
check "xbps-pkgdb -a after removal" xbps-pkgdb -a

echo "== Refused: a changed package"
mkdir -p /tmp/bad && cp -a /srv/niwoe/. /tmp/bad/
for f in /tmp/bad/niwoe-desktop-*.noarch.xbps; do printf 'x' >>"$f"; done
serve /tmp/bad 8081
xbps-install -S >/dev/null 2>&1
xbps-install -y niwoe-desktop >/tmp/bad.out 2>&1
check "changed package refused" sh -c '! xbps-query niwoe-desktop'
grep -iE "mismatch|signature|failed|error" /tmp/bad.out | grep -v "verifying RSA" | head -3 | sed 's/^/     /'

echo "== Refused: packages signed by another key"
openssl genrsa -out /tmp/other.pem 4096 2>/dev/null
mkdir -p /tmp/wrong && cp -a /srv/niwoe/. /tmp/wrong/
# xbps-rindex keeps an existing .sig2; drop them so the other key signs.
rm -f /tmp/wrong/*.sig2
xbps-rindex --sign-pkg --privkey /tmp/other.pem /tmp/wrong/*.xbps >/dev/null 2>&1
serve /tmp/wrong 8082
xbps-install -S >/dev/null 2>&1
xbps-install -y niwoe-desktop >/tmp/wrong.out 2>&1
check "package signatures of another key refused" sh -c '! xbps-query niwoe-desktop && ! xbps-query niwoe-shell'
grep -iE "signature|failed|error" /tmp/wrong.out | grep -v "verifying RSA" | head -3 | sed 's/^/     /'

echo "== Refused: unsigned index with a changed package"
# The old signatures lie next to it; the changed package does not match.
mkdir -p /tmp/unsigned && cp /srv/niwoe/*.xbps /srv/niwoe/*.sig2 /tmp/unsigned/
for f in /tmp/unsigned/niwoe-desktop-*.noarch.xbps; do printf 'x' >>"$f"; done
xbps-rindex -a /tmp/unsigned/*.xbps >/dev/null 2>&1
serve /tmp/unsigned 8083
xbps-install -S >/tmp/unsigned-sync.out 2>&1
xbps-install -y niwoe-desktop >/tmp/unsigned.out 2>&1
check "unsigned index with a changed package refused" sh -c '! xbps-query niwoe-desktop'
cat /tmp/unsigned-sync.out /tmp/unsigned.out | grep -iE "sign|not found|ignor" | head -3 | sed 's/^/     /'

echo "== Refused: index of an unknown key (import declined)"
mkdir -p /tmp/foreign && cp /srv/niwoe/*.xbps /tmp/foreign/
xbps-rindex -a /tmp/foreign/*.xbps >/dev/null 2>&1
xbps-rindex --sign --signedby Fremd --privkey /tmp/other.pem /tmp/foreign >/dev/null 2>&1
xbps-rindex --sign-pkg --privkey /tmp/other.pem /tmp/foreign/*.xbps >/dev/null 2>&1
serve /tmp/foreign 8084
echo n | xbps-install -S >/tmp/foreign-sync.out 2>&1
check "unknown key: xbps asks before trusting it" grep -q "import this public key" /tmp/foreign-sync.out
xbps-install -y niwoe-desktop >/tmp/foreign.out 2>&1
check "unknown key declined: nothing installed" sh -c '! xbps-query niwoe-desktop'
grep -iE "not found|sign|error" /tmp/foreign.out | head -3 | sed 's/^/     /'

echo
if [ "$fails" -eq 0 ]; then echo "All checks passed."; else echo "$fails check(s) failed."; fi
exit "$fails"
