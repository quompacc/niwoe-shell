#!/bin/bash
# packaging/arch/build-in-arch.sh PACKAGE...: makepkg for each, inside the
# container of build.sh, as an ordinary user and without network.
set -euo pipefail
export HOME=/tmp/home PKGDEST=/repo PKGEXT=.pkg.tar.zst BUILDDIR=/tmp/build
# Paths of the build machine are no part of a program.
export RUSTFLAGS="-Cforce-frame-pointers=yes --remap-path-prefix=/src=. --remap-path-prefix=/cargo=/cargo"
mkdir -p "$HOME" "$BUILDDIR"
for package; do
	mkdir -p "/tmp/pkgbuild/$package"
	cp "$NIWOE_PACKAGING/$package"/* "/tmp/pkgbuild/$package/"
	# -d: what a package needs to run is checked by verify.sh, which installs it.
	(cd "/tmp/pkgbuild/$package" && makepkg -df --noconfirm) || { echo "$package failed" >&2; exit 1; }
done
# fakeroot has lost an owner before; in a package everything is root's.
for file in /repo/*.pkg.tar.zst; do
	! bsdtar --numeric-owner -tvf "$file" | awk '$3 != 0 || $4 != 0' | grep . || { echo "$file: not root's" >&2; exit 1; }
done
