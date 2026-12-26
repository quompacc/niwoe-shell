#!/bin/bash
# packaging/usbmuxd/build-in-void.sh <source tree> <repository> <revision> <version>
#
# usbmuxd 1.1.1, the service an iPhone talks to, can wait for ever after
# the phone is unplugged: it then answers nobody, and no iPhone shows up
# until it is killed. Fixed upstream after 1.1.1 (commit 8237581), without a
# release since 2020; the commit lies here.
#
# The result is Void's own package with one file changed, usbmuxd, built
# from the same source with the same options. So the account, the udev rule
# and the dependencies stay Void's.
#
# Its version is 1.1.1.<version of NIWOE>: above every 1.1.1 of Void, below
# 1.1.2. niwoe-files asks for at least that, so a newer usbmuxd from Void
# takes over by itself. This script then builds nothing, and the folder can go.
#
# Called by packaging/build-in-void.sh, as root in the Void container.
set -euo pipefail
src=$1 repo=$2 gitrev=$3 niwoe=$4
here=$src/packaging/usbmuxd
upstream=1.1.1
# The revision of Void's package that was compared with ours. A newer one can
# carry a security fix that ours would hide: read what it changes, take it
# over, then raise this.
reviewed=1
work=/work/usbmuxd
die() { echo "usbmuxd: $*" >&2; exit 1; }

void=$(xbps-query -R -p pkgver usbmuxd)
case $void in
usbmuxd-"$upstream"_"$reviewed") ;;
usbmuxd-"$upstream"_*) die "Void has $void, only revision $reviewed was reviewed (see above)" ;;
*)
	echo "==> usbmuxd skipped: Void has $void; remove packaging/usbmuxd"
	exit 0
	;;
esac

# As in Void's srcpkgs/usbmuxd/template.
xbps-install -y gcc make patch tar zstd pkg-config automake libtool \
	libusb-devel libimobiledevice-devel >/dev/null
rm -rf "$work"
mkdir -p "$work/source" "$work/pkg" "$work/void"
tar -xzf "$src/usbmuxd-source/source.tar.gz" -C "$work/source" --strip-components=1
cd "$work/source"
for fix in "$here"/*.patch; do patch -s -p1 --fuzz=0 <"$fix"; done
export CFLAGS="-mtune=generic -O2 -pipe -fstack-clash-protection -fstack-protector-strong -D_FORTIFY_SOURCE=2"
export LDFLAGS="-Wl,-z,relro -Wl,-z,now -Wl,--as-needed"
echo "==> usbmuxd $upstream with $(ls "$here"/*.patch | wc -l) fix"
{
	autoreconf -fi
	./configure --prefix=/usr --sysconfdir=/etc --sbindir=/usr/bin --localstatedir=/var --without-systemd
	make -j"$(nproc)"
} >"$work/log" 2>&1 || { tail -40 "$work/log" >&2; die "build failed"; }

# Void's package, checked by xbps against Void's key.
xbps-install -yD usbmuxd >/dev/null
cp "/var/cache/xbps/$void.x86_64.xbps" "$work/void/"
xbps-rindex -a "$work/void"/*.xbps >/dev/null
[ "$(xbps-query -i --repository="$work/void" -p filename-sha256 usbmuxd)" = "$(xbps-query -R -p filename-sha256 usbmuxd)" ] ||
	die "$void is not the package in Void's index"
tar -xf "$work/void/$void.x86_64.xbps" -C "$work/pkg"
rm "$work/pkg/props.plist" "$work/pkg/files.plist"

# libpthread is part of glibc since 2.34; Void's build is older than that.
needed() { readelf -d "$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | grep -v '^libpthread' | sort; }
paths() { strings "$1" | grep -E '^/(etc|usr|var|run)/[a-zA-Z/._-]+$' | sort -u; }
old=$work/pkg/usr/bin/usbmuxd new=$work/source/src/usbmuxd
strip --strip-unneeded "$new"
diff <(needed "$old") <(needed "$new") >&2 || die "usbmuxd needs other libraries than Void's"
# The compiler may put the next text right behind a path, so a path of ours
# counts when it begins with one of Void's.
strange=$(paths "$new" | grep -vf <(paths "$old" | sed 's/[.]/[.]/g; s/^/^/') || :)
[ -z "$strange" ] || die "usbmuxd uses other paths than Void's: $strange"
for path in $(paths "$old"); do
	grep -qaF -- "$path" "$new" || die "usbmuxd misses the path $path"
done
install -m "$(stat -c %a "$old")" "$new" "$old"
doc=$work/pkg/usr/share/doc/usbmuxd-patches
install -d "$doc"
install -m644 "$here"/*.patch "$doc/"
echo "Void's package $void; NIWOE built usr/bin/usbmuxd anew with the patch here." >"$doc/CHANGES"

get() { xbps-query -i --repository="$work/void" -p "$1" usbmuxd; }
list() { get "$1" | tr '\n' ' '; }
cd "$repo"
xbps-create --quiet --architecture x86_64 \
	--pkgver "usbmuxd-$upstream.${niwoe}_1" \
	--desc "$(get short_desc) (NIWOE: survives unplugging)" \
	--license "$(get license)" --homepage "$(get homepage)" \
	--maintainer "Eduard Hart <eduard.hart@etik.com>" \
	--dependencies "$(list run_depends)" \
	--shlib-requires "$(list shlib-requires)" \
	--source-revisions "usbmuxd:$gitrev" --built-with "niwoe packaging/usbmuxd" \
	"$work/pkg"
echo "==> usbmuxd-$upstream.${niwoe}_1 (from $void)"
