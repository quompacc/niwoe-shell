#!/bin/bash
# packaging/arch/refuse-in-arch.sh: called by verify.sh in a fresh Arch with
# the real public key. Every changed copy of the repository must be refused,
# for the reason meant; the unchanged one is taken before and after.
set -euo pipefail
. /arch/trust-in-arch.sh
pkg=niwoe-cursors
bad=0
file=$(basename "$(ls /srv/niwoe/$pkg-*.pkg.tar.zst)")
fresh() {
	rm -rf /srv/niwoe /var/cache/pacman/pkg/niwoe-* /var/lib/pacman/sync/niwoe.*
	cp -r /given /srv/niwoe; chmod -R a+rX /srv/niwoe
	pacman -Rdd --noconfirm $pkg >/dev/null 2>&1 || :
}
try() { LC_ALL=C pacman -Sy --noconfirm $pkg >/tmp/log 2>&1 && pacman -Q $pkg >/dev/null 2>&1; }
takes() {
	if try; then echo "PASS taken: $1"; else echo "FAIL not taken: $1"; tail -5 /tmp/log; bad=1; fi
}
# refuses WHAT REASON: not installed, and pacman says why.
refuses() {
	if try || pacman -Q $pkg >/dev/null 2>&1; then echo "FAIL taken: $1"; bad=1
	elif grep -qE "$2" /tmp/log; then echo "PASS refused: $1 ($(grep -m1 -E "$2" /tmp/log | cut -c1-110))"
	else echo "FAIL refused for another reason: $1"; tail -5 /tmp/log; bad=1; fi
}
export GNUPGHOME=/tmp/stranger
mkdir -m 700 $GNUPGHOME
gpg --batch --passphrase '' --quick-generate-key stranger ed25519 sign never >/dev/null 2>&1
stranger() { gpg --batch --yes -q --detach-sign --no-armor "/srv/niwoe/$1" 2>/dev/null; }
# repo-add takes the old signatures away with the list; an attacker keeps them.
relist() { (cd /srv/niwoe && rm niwoe.db niwoe.files && repo-add -q niwoe.db.tar.gz ./*.pkg.tar.zst && rm -f niwoe.db niwoe.files &&
	mv niwoe.db.tar.gz niwoe.db && mv niwoe.files.tar.gz niwoe.files && cp /given/niwoe.*.sig .) >/dev/null; }
# A real package with one more file: what an attacker would hand out.
poison() {
	mkdir -p /tmp/p; tar -xf "/srv/niwoe/$file" -C /tmp/p; echo evil >/tmp/p/usr/share/evil
	(cd /tmp/p && tar --zstd -cf "/srv/niwoe/$file" .PKGINFO .MTREE .BUILDINFO usr); rm -rf /tmp/p
}

fresh; takes "the repository as signed"
fresh; printf x >>"/srv/niwoe/$file"; refuses "a package with one more byte" 'invalid|corrupted|size'
fresh; printf X | dd of="/srv/niwoe/$file" bs=1 seek=5000 conv=notrunc 2>/dev/null
refuses "a package with one byte changed" 'invalid|corrupted'
fresh; poison; refuses "a changed package" 'invalid|corrupted|size'
fresh; poison; relist; refuses "a changed package and a list that fits it" 'niwoe.*signature.*invalid|invalid.*signature|corrupted'
fresh; poison; relist; rm /srv/niwoe/niwoe.db.sig; refuses "the same without a signature of the list" 'niwoe.db.sig|missing'
fresh; poison; relist; stranger niwoe.db; stranger "$file"; refuses "all of it signed by a stranger" 'unknown|key .*could not|required key'
fresh; rm "/srv/niwoe/$file.sig"; refuses "a package without signature" 'missing required signature|\.sig'
fresh; stranger "$file"; refuses "a real package signed by a stranger" 'unknown|key .*could not|required key|invalid'
fresh; rm /srv/niwoe/niwoe.db.sig; refuses "a list without signature" 'niwoe.db.sig|missing'
fresh; cp "$(ls /srv/niwoe/niwoe-player-*.sig)" "/srv/niwoe/$file.sig"; refuses "the signature of another package" 'invalid|corrupted'
fresh; takes "the repository as signed, again"
# The signature of the package itself, without the list: as with a file by hand.
fresh; printf X | dd of="/srv/niwoe/$file" bs=1 seek=5000 conv=notrunc 2>/dev/null
if pacman-key --verify "/srv/niwoe/$file.sig" "/srv/niwoe/$file" >/dev/null 2>&1; then echo "FAIL the signature fits a changed file"; bad=1; else echo "PASS the signature fits only the file"; fi
exit $bad
