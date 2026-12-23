#!/bin/bash
# packaging/cups/build-in-void.sh <source tree> <repository> <revision> <version>
#
# CUPS 2.4.20 in Void cannot print to a network printer that has no queue
# of its own: it loses the address ("Bad device URI "://"",
# OpenPrinting/cups issue 1751). Fixed upstream; the two commits lie here.
#
# The result is Void's own package with one file changed, the scheduler
# cupsd, built from the same source with the same options. So accounts,
# services, configuration and dependencies stay Void's. libcups is not
# touched.
#
# Its version is 2.4.20.<version of NIWOE>: above every 2.4.20 of Void,
# below 2.4.21. niwoe-desktop asks for at least that, so a newer CUPS from
# Void takes over by itself. This script then builds nothing, and the
# folder can go.
#
# Called by packaging/build-in-void.sh, as root in the Void container.
set -euo pipefail
src=$1 repo=$2 gitrev=$3 niwoe=$4
here=$src/packaging/cups
upstream=2.4.20
# The revision of Void's package that was compared with ours. A newer one can
# carry a security fix that ours would hide, since ours counts as newer: read
# what it changes, take it over, then raise this.
reviewed=2
work=/work/cups
die() { echo "cups: $*" >&2; exit 1; }

void=$(xbps-query -R -p pkgver cups)
case $void in
cups-"$upstream"_"$reviewed") ;;
cups-"$upstream"_*) die "Void has $void, only revision $reviewed was reviewed (see above)" ;;
*)
	echo "==> cups skipped: Void has $void; remove packaging/cups"
	exit 0
	;;
esac

# As in Void's srcpkgs/cups/template.
xbps-install -y gcc make patch tar zstd pkg-config gnutls-devel avahi-libs-devel \
	acl-devel libpaper-devel libusb-devel pam-devel zlib-devel libxcrypt-devel >/dev/null
rm -rf "$work"
mkdir -p "$work/source" "$work/pkg" "$work/void"
tar -xzf "$src/cups-source/source.tar.gz" -C "$work/source" --strip-components=1
cd "$work/source"
for fix in "$here"/*.patch; do
	# The changelog of the release is not part of the fix.
	patch -s -p1 --fuzz=0 <<<"$(sed '/^diff --git a\/CHANGES.md/,/^diff --git a\/scheduler/{/^diff --git a\/scheduler/!d}' "$fix")"
done
export CFLAGS="-mtune=generic -O2 -pipe -fstack-clash-protection -fstack-protector-strong -D_FORTIFY_SOURCE=2"
export CXXFLAGS=$CFLAGS LDFLAGS="-Wl,-z,relro -Wl,-z,now -Wl,--as-needed"
echo "==> cups: scheduler of $upstream with $(ls "$here"/*.patch | wc -l) fixes"
{
	./configure --prefix=/usr --sysconfdir=/etc --localstatedir=/var --mandir=/usr/share/man \
		--sbindir=/usr/bin --libdir=/usr/lib \
		--enable-acl --with-logdir=/var/log/cups \
		--docdir=/usr/share/cups/doc --with-rundir=/run/cups \
		--with-cups-user=cups --with-cups-group=lp \
		--with-system-groups="lpadmin sys root" --enable-relro \
		--enable-libpaper --with-menudir=/usr/share/applications \
		--with-xinetd=/etc/xinetd.d --with-optim="$CFLAGS" \
		--with-rcdir=no --with-tls=gnutls --with-dnssd=avahi --disable-gssapi
	make -j"$(nproc)" libs
	make -j"$(nproc)" -C scheduler cupsd
} >"$work/log" 2>&1 || { tail -40 "$work/log" >&2; die "build failed"; }

# Void's package, checked by xbps against Void's key.
xbps-install -yD cups >/dev/null
cp "/var/cache/xbps/$void.x86_64.xbps" "$work/void/"
xbps-rindex -a "$work/void"/*.xbps >/dev/null
[ "$(xbps-query -i --repository="$work/void" -p filename-sha256 cups)" = "$(xbps-query -R -p filename-sha256 cups)" ] ||
	die "$void is not the package in Void's index"
tar -xf "$work/void/$void.x86_64.xbps" -C "$work/pkg"
rm "$work/pkg/props.plist" "$work/pkg/files.plist"

needed() { readelf -d "$1" | sed -n 's/.*(NEEDED).*\[\(.*\)\]/\1/p' | sort; }
paths() { strings "$1" | grep -E '^/(etc|usr|var|run)/[a-zA-Z/._-]+$' | sort -u; }
old=$work/pkg/usr/bin/cupsd new=$work/source/scheduler/cupsd
strip --strip-unneeded "$new"
[ "$(needed "$old")" = "$(needed "$new")" ] || die "cupsd needs other libraries than Void's"
[ "$(paths "$old")" = "$(paths "$new")" ] || {
	diff <(paths "$old") <(paths "$new") >&2 || true
	die "cupsd uses other paths than Void's"
}
install -m "$(stat -c %a "$old")" "$new" "$old"
doc=$work/pkg/usr/share/doc/cups-patches
install -d "$doc"
install -m644 "$here"/*.patch "$doc/"
echo "Void's package $void; NIWOE built usr/bin/cupsd anew with the patches here." >"$doc/CHANGES"

get() { xbps-query -i --repository="$work/void" -p "$1" cups; }
list() { get "$1" | tr '\n' ' '; }
cd "$repo"
xbps-create --quiet --architecture x86_64 \
	--pkgver "cups-$upstream.${niwoe}_1" \
	--desc "$(get short_desc) (NIWOE: network printers fixed)" \
	--license "$(get license)" --homepage "$(get homepage)" \
	--maintainer "Eduard Hart <eduard.hart@etik.com>" \
	--dependencies "$(list run_depends)" \
	--config-files "$(list conf_files)" \
	--provides "$(get provides | sed "s/-${void#cups-}\$/-$upstream.${niwoe}_1/" | tr '\n' ' ')" \
	--shlib-requires "$(list shlib-requires)" \
	--source-revisions "cups:$gitrev" --built-with "niwoe packaging/cups" \
	"$work/pkg"
echo "==> cups-$upstream.${niwoe}_1 (from $void)"
